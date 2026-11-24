//! Definitional Boolean-circuit projection for Varisat + varisat-checker differential queries.

use leonardo_verify::circuit::{BoolCircuit, GateOp};

use super::{CirAtom, CirProposal, CmpOp, VarName};

/// Boolean circuits `(D, O, N)` for `leonardo_verify::ceremony::DifferentialEngine` (Varisat + varisat-checker).
///
/// Each unique Boolean/threshold atom becomes a public wire, and `D` encodes exact mutual-implication
/// consistency axioms between threshold atoms over the same integer variable (e.g., `x < 30 => x <= 40`
/// and `!(x > 85 && x <= 70)`), ensuring Varisat's proof-checked `Q+` and `Q-` faithfully reflect
/// integer ordering semantics!
pub struct BoolProjection {
    pub atoms: Vec<CirAtom>,
    pub d_circuit: BoolCircuit,
    pub o_circuit: BoolCircuit,
    pub n_circuit: BoolCircuit,
}

impl BoolProjection {
    pub fn compile(old: &CirProposal, new: &CirProposal) -> Self {
        let mut atoms: Vec<CirAtom> = Vec::new();
        let mut push_atom = |a: CirAtom| {
            let norm = normalize_atom_for_bool(a);
            if !atoms.contains(&norm) {
                atoms.push(norm);
            }
        };
        for a in &old.precondition {
            push_atom(*a);
        }
        for c in &old.rule_dnf {
            for a in c {
                push_atom(*a);
            }
        }
        for a in &new.precondition {
            push_atom(*a);
        }
        for c in &new.rule_dnf {
            for a in c {
                push_atom(*a);
            }
        }
        if atoms.is_empty() {
            atoms.push(CirAtom::bool_is(VarName::Mfa, true));
        }
        let num_public = atoms.len();

        // Build domain consistency circuit D encoding exact pairwise integer/bool interval relations.
        let mut d_gates: Vec<GateOp> = Vec::new();
        let mut conj_wire = push_gate(&mut d_gates, GateOp::Const(true));
        for (i, &ai) in atoms.iter().enumerate() {
            let (lo, hi) = ai.var.domain_bounds();
            let sat_i = (lo..=hi).any(|v| eval_scalar(ai, v));
            let fals_i = (lo..=hi).any(|v| !eval_scalar(ai, v));
            if !sat_i {
                let wi = push_gate(&mut d_gates, GateOp::Input { public_idx: i });
                let nwi = push_gate(&mut d_gates, GateOp::Not(wi));
                conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, nwi));
            }
            if !fals_i {
                let wi = push_gate(&mut d_gates, GateOp::Input { public_idx: i });
                conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, wi));
            }
            for (j, &aj) in atoms.iter().enumerate().skip(i + 1) {
                if ai.var != aj.var {
                    continue;
                }
                let mut tt = false;
                let mut tf = false;
                let mut ft = false;
                let mut ff = false;
                for v in lo..=hi {
                    match (eval_scalar(ai, v), eval_scalar(aj, v)) {
                        (true, true) => tt = true,
                        (true, false) => tf = true,
                        (false, true) => ft = true,
                        (false, false) => ff = true,
                    }
                }
                let wi = push_gate(&mut d_gates, GateOp::Input { public_idx: i });
                let wj = push_gate(&mut d_gates, GateOp::Input { public_idx: j });
                if !tt {
                    let both = push_gate(&mut d_gates, GateOp::And(wi, wj));
                    let ok = push_gate(&mut d_gates, GateOp::Not(both));
                    conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, ok));
                }
                if !tf {
                    let ok = push_gate(&mut d_gates, GateOp::Implies(wi, wj));
                    conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, ok));
                }
                if !ft {
                    let ok = push_gate(&mut d_gates, GateOp::Implies(wj, wi));
                    conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, ok));
                }
                if !ff {
                    let ok = push_gate(&mut d_gates, GateOp::Or(wi, wj));
                    conj_wire = push_gate(&mut d_gates, GateOp::And(conj_wire, ok));
                }
            }
        }
        let d_circuit = BoolCircuit {
            num_public,
            gates: d_gates,
            output_gate: conj_wire,
        };
        let o_circuit = compile_proposal_circuit(old, &atoms);
        let n_circuit = compile_proposal_circuit(new, &atoms);
        Self {
            atoms,
            d_circuit,
            o_circuit,
            n_circuit,
        }
    }
}

fn normalize_atom_for_bool(a: CirAtom) -> CirAtom {
    if a.var.is_bool() {
        CirAtom::bool_is(a.var, true)
    } else {
        a
    }
}

fn eval_scalar(a: CirAtom, v: i64) -> bool {
    match a.op {
        CmpOp::Lt => v < a.val,
        CmpOp::Le => v <= a.val,
        CmpOp::Gt => v > a.val,
        CmpOp::Ge => v >= a.val,
        CmpOp::Eq => v == a.val,
        CmpOp::Ne => v != a.val,
    }
}

fn push_gate(gates: &mut Vec<GateOp>, op: GateOp) -> usize {
    let idx = gates.len();
    gates.push(op);
    idx
}

fn compile_atom_gate(gates: &mut Vec<GateOp>, a: CirAtom, atoms: &[CirAtom]) -> usize {
    let norm = normalize_atom_for_bool(a);
    let idx = atoms.iter().position(|x| *x == norm).expect("atom registered");
    let w = push_gate(gates, GateOp::Input { public_idx: idx });
    if a.var.is_bool() {
        let want_true = match a.op {
            CmpOp::Eq => a.val == 1,
            CmpOp::Ne => a.val == 0,
            _ => false,
        };
        if want_true {
            w
        } else {
            push_gate(gates, GateOp::Not(w))
        }
    } else {
        w
    }
}

fn compile_conj_gates(gates: &mut Vec<GateOp>, list: &[CirAtom], atoms: &[CirAtom]) -> usize {
    if list.is_empty() {
        return push_gate(gates, GateOp::Const(true));
    }
    let mut acc = compile_atom_gate(gates, list[0], atoms);
    for &a in &list[1..] {
        let w = compile_atom_gate(gates, a, atoms);
        acc = push_gate(gates, GateOp::And(acc, w));
    }
    acc
}

fn compile_proposal_circuit(p: &CirProposal, atoms: &[CirAtom]) -> BoolCircuit {
    let mut gates = Vec::new();
    let pre = compile_conj_gates(&mut gates, &p.precondition, atoms);
    let rule = if p.rule_dnf.is_empty() {
        push_gate(&mut gates, GateOp::Const(false))
    } else {
        let mut acc = compile_conj_gates(&mut gates, &p.rule_dnf[0], atoms);
        for clause in &p.rule_dnf[1..] {
            let cw = compile_conj_gates(&mut gates, clause, atoms);
            acc = push_gate(&mut gates, GateOp::Or(acc, cw));
        }
        acc
    };
    let out = push_gate(&mut gates, GateOp::Implies(pre, rule));
    BoolCircuit {
        num_public: atoms.len(),
        gates,
        output_gate: out,
    }
}
