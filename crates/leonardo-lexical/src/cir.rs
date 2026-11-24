//! Typed Constraint Intermediate Representation (CIR), JSON Schema, exact evaluator,
//! Z3 SMT-LIB2 lowering, and Varisat definitional BoolCircuit lowering.

use std::collections::BTreeMap;
use std::fmt;

use leonardo_core::{
    ContentDigest,
    canonical::{CANONICAL_ENCODING_VERSION, CanonicalHasher},
};
use leonardo_verify::circuit::{BoolCircuit, GateOp};
use leonardo_verify::z3_adapter::{SmtSort, SmtSpec, SmtVal, SmtVar};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Frozen public observable variables across all X-35 operational/access/resource rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarName {
    RoleLevel,
    RiskScore,
    LoadPct,
    QuotaUsed,
    Mfa,
    Verified,
    Emergency,
    Sandboxed,
}

impl VarName {
    pub const ALL: [VarName; 8] = [
        VarName::RoleLevel,
        VarName::RiskScore,
        VarName::LoadPct,
        VarName::QuotaUsed,
        VarName::Mfa,
        VarName::Verified,
        VarName::Emergency,
        VarName::Sandboxed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RoleLevel => "role_level",
            Self::RiskScore => "risk_score",
            Self::LoadPct => "load_pct",
            Self::QuotaUsed => "quota_used",
            Self::Mfa => "mfa",
            Self::Verified => "verified",
            Self::Emergency => "emergency",
            Self::Sandboxed => "sandboxed",
        }
    }

    pub fn is_bool(self) -> bool {
        matches!(
            self,
            Self::Mfa | Self::Verified | Self::Emergency | Self::Sandboxed
        )
    }

    pub fn domain_bounds(self) -> (i64, i64) {
        match self {
            Self::RoleLevel => (0, 5),
            Self::RiskScore => (0, 100),
            Self::LoadPct => (0, 100),
            Self::QuotaUsed => (0, 100),
            Self::Mfa | Self::Verified | Self::Emergency | Self::Sandboxed => (0, 1),
        }
    }

    pub fn smt_sort(self) -> SmtSort {
        if self.is_bool() {
            SmtSort::Bool
        } else {
            SmtSort::Int
        }
    }
}

impl fmt::Display for VarName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Comparison operators in CIR atoms.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum CmpOp {
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = ">")]
    Gt,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = "==")]
    Eq,
    #[serde(rename = "!=")]
    Ne,
}

impl CmpOp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Eq => "==",
            Self::Ne => "!=",
        }
    }

    pub fn negate(self) -> Self {
        match self {
            Self::Lt => Self::Ge,
            Self::Le => Self::Gt,
            Self::Gt => Self::Le,
            Self::Ge => Self::Lt,
            Self::Eq => Self::Ne,
            Self::Ne => Self::Eq,
        }
    }
}

/// Single typed comparison over a public observable.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CirAtom {
    pub var: VarName,
    pub op: CmpOp,
    pub val: i64,
}

impl CirAtom {
    pub fn new(var: VarName, op: CmpOp, val: i64) -> Self {
        Self { var, op, val }
    }

    pub fn bool_is(var: VarName, b: bool) -> Self {
        Self {
            var,
            op: CmpOp::Eq,
            val: if b { 1 } else { 0 },
        }
    }

    pub fn negate(self) -> Self {
        if self.var.is_bool() {
            let cur = match self.op {
                CmpOp::Eq => self.val == 1,
                CmpOp::Ne => self.val == 0,
                _ => self.val == 1,
            };
            Self::bool_is(self.var, !cur)
        } else {
            Self {
                var: self.var,
                op: self.op.negate(),
                val: self.val,
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let (lo, hi) = self.var.domain_bounds();
        if self.val < lo || self.val > hi {
            return Err(format!(
                "value {} out of frozen domain [{lo}, {hi}] for '{}'",
                self.val, self.var
            ));
        }
        if self.var.is_bool() && !matches!(self.op, CmpOp::Eq | CmpOp::Ne) {
            return Err(format!(
                "boolean observable '{}' does not permit ordering operator '{}'",
                self.var,
                self.op.as_str()
            ));
        }
        Ok(())
    }

    pub fn eval(&self, obs: &BTreeMap<String, SmtVal>) -> bool {
        let Some(v) = obs.get(self.var.as_str()) else {
            return false;
        };
        match v {
            SmtVal::Bool(b) => {
                let target = self.val != 0;
                match self.op {
                    CmpOp::Eq => *b == target,
                    CmpOp::Ne => *b != target,
                    _ => false,
                }
            }
            SmtVal::Int(n) => match self.op {
                CmpOp::Lt => *n < self.val,
                CmpOp::Le => *n <= self.val,
                CmpOp::Gt => *n > self.val,
                CmpOp::Ge => *n >= self.val,
                CmpOp::Eq => *n == self.val,
                CmpOp::Ne => *n != self.val,
            },
        }
    }

    pub fn to_smt2(&self) -> String {
        let name = self.var.as_str();
        if self.var.is_bool() {
            let want_true = match self.op {
                CmpOp::Eq => self.val == 1,
                CmpOp::Ne => self.val == 0,
                _ => false,
            };
            if want_true {
                name.to_string()
            } else {
                format!("(not {name})")
            }
        } else {
            let val_s = if self.val < 0 {
                format!("(- {})", -self.val)
            } else {
                self.val.to_string()
            };
            match self.op {
                CmpOp::Lt => format!("(< {name} {val_s})"),
                CmpOp::Le => format!("(<= {name} {val_s})"),
                CmpOp::Gt => format!("(> {name} {val_s})"),
                CmpOp::Ge => format!("(>= {name} {val_s})"),
                CmpOp::Eq => format!("(= {name} {val_s})"),
                CmpOp::Ne => format!("(not (= {name} {val_s}))"),
            }
        }
    }
}

/// Proposal status emitted by a candidate translator.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Ground,
    AbstainContradiction,
    AbstainAmbiguous,
}

/// Complete typed CIR proposal: `precondition(u) => rule_dnf(u)`.
///
/// - `precondition`: conjunction (AND) of atoms; empty means unconditional `true`.
/// - `rule_dnf`: disjunction (OR) of conjunction clauses (AND of atoms); empty means `false`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CirProposal {
    pub status: ProposalStatus,
    pub precondition: Vec<CirAtom>,
    pub rule_dnf: Vec<Vec<CirAtom>>,
}

impl CirProposal {
    pub fn ground(precondition: Vec<CirAtom>, rule_dnf: Vec<Vec<CirAtom>>) -> Self {
        Self {
            status: ProposalStatus::Ground,
            precondition,
            rule_dnf,
        }
    }

    pub fn abstain_contradiction() -> Self {
        Self {
            status: ProposalStatus::AbstainContradiction,
            precondition: Vec::new(),
            rule_dnf: Vec::new(),
        }
    }

    pub fn abstain_ambiguous() -> Self {
        Self {
            status: ProposalStatus::AbstainAmbiguous,
            precondition: Vec::new(),
            rule_dnf: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.precondition.len() > 8 {
            return Err("precondition exceeds max 8 atoms".into());
        }
        if self.rule_dnf.len() > 8 {
            return Err("rule_dnf exceeds max 8 clauses".into());
        }
        for a in &self.precondition {
            a.validate()?;
        }
        for c in &self.rule_dnf {
            if c.len() > 8 {
                return Err("rule_dnf clause exceeds max 8 atoms".into());
            }
            for a in c {
                a.validate()?;
            }
        }
        Ok(())
    }

    pub fn eval_precondition(&self, obs: &BTreeMap<String, SmtVal>) -> bool {
        self.precondition.iter().all(|a| a.eval(obs))
    }

    pub fn eval_rule(&self, obs: &BTreeMap<String, SmtVal>) -> bool {
        if self.rule_dnf.is_empty() {
            return false;
        }
        self.rule_dnf
            .iter()
            .any(|clause| clause.iter().all(|a| a.eval(obs)))
    }

    /// Overall specification semantics: `precondition(u) => rule_dnf(u)`.
    pub fn eval_spec(&self, obs: &BTreeMap<String, SmtVal>) -> bool {
        !self.eval_precondition(obs) || self.eval_rule(obs)
    }

    pub fn precondition_smt2(&self) -> String {
        conj_smt2(&self.precondition)
    }

    pub fn rule_smt2(&self) -> String {
        dnf_smt2(&self.rule_dnf)
    }

    pub fn spec_smt2(&self) -> String {
        let p = self.precondition_smt2();
        let r = self.rule_smt2();
        if self.precondition.is_empty() {
            r
        } else {
            format!("(=> {p} {r})")
        }
    }

    pub fn content_digest(&self) -> ContentDigest {
        let mut h = CanonicalHasher::new("leonardo.cir_proposal", CANONICAL_ENCODING_VERSION);
        let s = serde_json::to_string(self).unwrap_or_default();
        h.update_str(&s);
        h.finish()
    }
}

pub fn conj_smt2(atoms: &[CirAtom]) -> String {
    match atoms.len() {
        0 => "true".to_string(),
        1 => atoms[0].to_smt2(),
        _ => {
            let parts: Vec<String> = atoms.iter().map(CirAtom::to_smt2).collect();
            format!("(and {})", parts.join(" "))
        }
    }
}

pub fn dnf_smt2(clauses: &[Vec<CirAtom>]) -> String {
    match clauses.len() {
        0 => "false".to_string(),
        1 => conj_smt2(&clauses[0]),
        _ => {
            let parts: Vec<String> = clauses.iter().map(|c| conj_smt2(c)).collect();
            format!("(or {})", parts.join(" "))
        }
    }
}

/// Frozen public SMT variables for Z3 verification.
pub fn public_smt_vars() -> Vec<SmtVar> {
    VarName::ALL
        .iter()
        .map(|&v| SmtVar {
            name: v.as_str().to_string(),
            sort: v.smt_sort(),
        })
        .collect()
}

/// Frozen reachable domain `D(u)` in SMT-LIB2.
pub fn domain_smt2() -> String {
    "(and (>= role_level 0) (<= role_level 5) \
     (>= risk_score 0) (<= risk_score 100) \
     (>= load_pct 0) (<= load_pct 100) \
     (>= quota_used 0) (<= quota_used 100))"
        .to_string()
}

/// Independent Rust evaluator for the frozen reachable domain `D(u)`.
pub fn eval_domain(obs: &BTreeMap<String, SmtVal>) -> bool {
    for v in VarName::ALL {
        let Some(val) = obs.get(v.as_str()) else {
            return false;
        };
        let (lo, hi) = v.domain_bounds();
        match (v.is_bool(), val) {
            (true, SmtVal::Bool(_)) => {}
            (false, SmtVal::Int(n)) if *n >= lo && *n <= hi => {}
            _ => return false,
        }
    }
    true
}

/// Build an `SmtSpec` comparing two CIR proposals (`old` vs `new`) on the frozen domain `D(u)`.
pub fn build_diff_smt_spec(old: &CirProposal, new: &CirProposal) -> SmtSpec {
    SmtSpec {
        public_vars: public_smt_vars(),
        aux_decls: String::new(),
        domain_expr: domain_smt2(),
        old_expr: old.spec_smt2(),
        new_expr: new.spec_smt2(),
    }
}

/// Strict, recursion-free JSON Schema for `CirProposal` used identically across:
/// - `llguidance 1.9.1` (Rust parity & validation)
/// - `mistral.rs 0.9.5` (`response_format: json_schema` via `llguidance 1.4.0`)
/// - `llama.cpp b12110` (`json_schema` -> GBNF)
pub fn cir_json_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "status": {
                "type": "string",
                "enum": ["ground", "abstain_contradiction", "abstain_ambiguous"]
            },
            "precondition": {
                "type": "array",
                "maxItems": 4,
                "items": {
                    "type": "object",
                    "properties": {
                        "var": {
                            "type": "string",
                            "enum": [
                                "role_level",
                                "risk_score",
                                "load_pct",
                                "quota_used",
                                "mfa",
                                "verified",
                                "emergency",
                                "sandboxed"
                            ]
                        },
                        "op": {
                            "type": "string",
                            "enum": ["<", "<=", ">", ">=", "==", "!="]
                        },
                        "val": {
                            "type": "integer",
                            "minimum": 0,
                            "maximum": 100
                        }
                    },
                    "required": ["var", "op", "val"],
                    "additionalProperties": false
                }
            },
            "rule_dnf": {
                "type": "array",
                "maxItems": 4,
                "items": {
                    "type": "array",
                    "maxItems": 4,
                    "items": {
                        "type": "object",
                        "properties": {
                            "var": {
                                "type": "string",
                                "enum": [
                                    "role_level",
                                    "risk_score",
                                    "load_pct",
                                    "quota_used",
                                    "mfa",
                                    "verified",
                                    "emergency",
                                    "sandboxed"
                                ]
                            },
                            "op": {
                                "type": "string",
                                "enum": ["<", "<=", ">", ">=", "==", "!="]
                            },
                            "val": {
                                "type": "integer",
                                "minimum": 0,
                                "maximum": 100
                            }
                        },
                        "required": ["var", "op", "val"],
                        "additionalProperties": false
                    }
                }
            }
        },
        "required": ["status", "precondition", "rule_dnf"],
        "additionalProperties": false
    })
}

/// Extract and parse a `CirProposal` from raw model output.
///
/// - When `allow_markdown_extract` is `false` (constrained mode), the entire trimmed output must be valid JSON.
/// - When `allow_markdown_extract` is `true` (free decoding), we first try exact JSON, then strip a single
///   fenced JSON block or first balanced `{...}` object so free decoding is judged fairly on JSON structure
///   without silently fabricating missing fields.
pub fn parse_cir_proposal(raw: &str, allow_markdown_extract: bool) -> Result<CirProposal, String> {
    let trimmed = raw.trim();
    if let Ok(p) = serde_json::from_str::<CirProposal>(trimmed) {
        p.validate()?;
        return Ok(p);
    }
    if !allow_markdown_extract {
        return Err("raw output is not strict CirProposal JSON".into());
    }
    // Strip <think>...</think> blocks if emitted by reasoning models in free mode.
    let without_think = if let Some(end_idx) = trimmed.rfind("</think>") {
        trimmed[end_idx + "</think>".len()..].trim()
    } else {
        trimmed
    };
    if let Ok(p) = serde_json::from_str::<CirProposal>(without_think) {
        p.validate()?;
        return Ok(p);
    }
    // Extract first balanced JSON object `{ ... }`.
    if let Some(obj_str) = extract_first_json_object(without_think) {
        let p: CirProposal =
            serde_json::from_str(obj_str).map_err(|e| format!("invalid CirProposal JSON: {e}"))?;
        p.validate()?;
        return Ok(p);
    }
    Err("no valid CirProposal JSON object found in free output".into())
}

fn extract_first_json_object(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let start = s.find('{')?;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, &b) in bytes[start..].iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[start..=start + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Compile a pair of CIR proposals over a shared set of atomic predicates into definitional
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
