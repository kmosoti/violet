//! Study X-46 `H46a + unsat` decision-first, sort-typed, `LLGuidance`-safe wire format
//! (`s: sat|unsat|contradiction|abstain`, disjoint int/bool atom patterns, `<= 60` Qwen2.5 BPE tokens).
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cir::{
    CirProposal, CmpOp, DescriptorProposal, DomainVarKind, ProposalStatus, SpecFrameDescriptor,
};

use super::ast::flip_cmp_op;
use super::compact_wire::{CompactOp, CompactSirProposal};
use super::interp::surface_proposal_to_smt2;
use super::proposal::SurfaceIrProposal;
use super::wire::{SurfaceWireAtom, SurfaceWireBranch, SurfaceWireOp, SurfaceWireProposal, WireJoin};

/// Decision-first status sort (`sat` opens atom grammar; `unsat`/`contradiction`/`abstain` terminate immediately).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum H46aStatus {
    Sat,
    Unsat,
    Contradiction,
    Abstain,
}

/// Combined branch negation + join (`"&"` = conj, `"|"` = disj, `"!&"` = nand, `"!|"` = nor).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum H46aBranchJoin {
    #[serde(rename = "&")]
    And,
    #[serde(rename = "|")]
    Or,
    #[serde(rename = "!&")]
    Nand,
    #[serde(rename = "!|")]
    Nor,
}

impl H46aBranchJoin {
    pub fn from_wire(neg: bool, join: WireJoin) -> Self {
        match (neg, join) {
            (false, WireJoin::And) => Self::And,
            (false, WireJoin::Or) => Self::Or,
            (true, WireJoin::And) => Self::Nand,
            (true, WireJoin::Or) => Self::Nor,
        }
    }

    pub fn to_wire(self) -> (bool, WireJoin) {
        match self {
            Self::And => (false, WireJoin::And),
            Self::Or => (false, WireJoin::Or),
            Self::Nand => (true, WireJoin::And),
            Self::Nor => (true, WireJoin::Or),
        }
    }
}

/// Compact branch (`j` in `{"&","|","!&","!|"}`, `a` vector of canonical `"<var><op><val>"` atoms).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct H46aBranch {
    pub j: H46aBranchJoin,
    pub a: Vec<String>,
}

/// Decision-first, sort-typed `H46a + unsat` wire proposal (`<= 60` Qwen2.5 BPE completion tokens).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct H46aProposal {
    pub s: H46aStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub g: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub o: Option<CompactOp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub b: Vec<H46aBranch>,
}

impl H46aProposal {
    pub fn sat(g: Vec<String>, o: CompactOp, b: Vec<H46aBranch>) -> Self {
        Self { s: H46aStatus::Sat, g, o: Some(o), b }
    }

    pub fn unsat() -> Self {
        Self { s: H46aStatus::Unsat, g: Vec::new(), o: None, b: Vec::new() }
    }

    pub fn contradiction() -> Self {
        Self { s: H46aStatus::Contradiction, g: Vec::new(), o: None, b: Vec::new() }
    }

    pub fn abstain() -> Self {
        Self { s: H46aStatus::Abstain, g: Vec::new(), o: None, b: Vec::new() }
    }

    pub fn is_unsat(&self) -> bool {
        self.s == H46aStatus::Unsat
    }

    pub fn from_surface_wire(w: &SurfaceWireProposal) -> Self {
        match w.status {
            ProposalStatus::AbstainContradiction => return Self::contradiction(),
            ProposalStatus::AbstainAmbiguous => return Self::abstain(),
            ProposalStatus::Ground if w.branches.is_empty() => return Self::unsat(),
            ProposalStatus::Ground => {}
        }
        let g = w.guard.iter().map(format_canonical_atom).collect();
        let b = w
            .branches
            .iter()
            .map(|br| H46aBranch {
                j: H46aBranchJoin::from_wire(br.neg, br.join),
                a: br.atoms.iter().map(format_canonical_atom).collect(),
            })
            .collect();
        Self::sat(g, w.op.into(), b)
    }

    pub fn from_compact_sir(c: &CompactSirProposal) -> Result<Self, String> {
        Ok(Self::from_surface_wire(&c.to_surface_wire()?))
    }

    pub fn from_core_cir(cir: &CirProposal) -> Self {
        Self::from_surface_wire(&SurfaceWireProposal::from_core_cir(cir))
    }

    pub fn from_descriptor_proposal(dp: &DescriptorProposal) -> Self {
        Self::from_surface_wire(&SurfaceWireProposal::from_descriptor_proposal(dp))
    }

    pub fn to_surface_wire(&self) -> Result<SurfaceWireProposal, String> {
        match self.s {
            H46aStatus::Unsat => {
                if !self.g.is_empty() || self.o.is_some() || !self.b.is_empty() {
                    return Err("H46a unsat must omit g/o/b".into());
                }
                Ok(SurfaceWireProposal::abstain_contradiction())
            }
            H46aStatus::Contradiction => {
                if !self.g.is_empty() || self.o.is_some() || !self.b.is_empty() {
                    return Err("H46a contradiction must omit g/o/b".into());
                }
                Ok(SurfaceWireProposal::abstain_contradiction())
            }
            H46aStatus::Abstain => {
                if !self.g.is_empty() || self.o.is_some() || !self.b.is_empty() {
                    return Err("H46a abstain must omit g/o/b".into());
                }
                Ok(SurfaceWireProposal::abstain_ambiguous())
            }
            H46aStatus::Sat => {
                let op: SurfaceWireOp = self
                    .o
                    .ok_or_else(|| "H46a sat requires top-level operator `o`".to_string())?
                    .into();
                if self.b.is_empty() || self.b.len() > 4 {
                    return Err(format!("H46a sat requires 1..=4 branches, got {}", self.b.len()));
                }
                if self.g.len() > 4 {
                    return Err(format!("H46a guard exceeds 4 atoms ({})", self.g.len()));
                }
                let guard = self.g.iter().map(|s| parse_h46a_atom(s)).collect::<Result<Vec<_>, _>>()?;
                let mut branches = Vec::with_capacity(self.b.len());
                for br in &self.b {
                    if br.a.is_empty() || br.a.len() > 4 {
                        return Err(format!("H46a branch requires 1..=4 atoms, got {}", br.a.len()));
                    }
                    let (neg, join) = br.j.to_wire();
                    let atoms = br.a.iter().map(|s| parse_h46a_atom(s)).collect::<Result<Vec<_>, _>>()?;
                    branches.push(SurfaceWireBranch { neg, join, atoms });
                }
                Ok(SurfaceWireProposal { status: ProposalStatus::Ground, guard, op, branches })
            }
        }
    }

    pub fn to_surface_ir(&self, desc: &SpecFrameDescriptor) -> Result<SurfaceIrProposal, String> {
        self.to_surface_wire()?.to_surface_ir(desc)
    }

    /// SMT-LIB2 encoding supporting explicit `unsat` (`false`) verification under Z3.
    pub fn to_smt2_checked(&self, desc: &SpecFrameDescriptor) -> Result<String, String> {
        match self.s {
            H46aStatus::Unsat | H46aStatus::Contradiction | H46aStatus::Abstain => Ok("false".into()),
            H46aStatus::Sat => {
                let sir = self.to_surface_ir(desc)?;
                surface_proposal_to_smt2(&sir, desc)
            }
        }
    }
}

pub fn format_canonical_atom(a: &SurfaceWireAtom) -> String {
    let op = if a.rev { flip_cmp_op(a.op) } else { a.op };
    format!("{}{}{}", a.var, op.as_str(), a.val)
}

pub fn parse_h46a_atom(raw: &str) -> Result<SurfaceWireAtom, String> {
    let s = raw.trim();
    const OPS: [(&str, CmpOp); 6] = [
        ("<=", CmpOp::Le),
        (">=", CmpOp::Ge),
        ("==", CmpOp::Eq),
        ("!=", CmpOp::Ne),
        ("<", CmpOp::Lt),
        (">", CmpOp::Gt),
    ];
    for (tok, op) in OPS {
        if let Some((lhs, rhs)) = s.split_once(tok) {
            let var = lhs.trim();
            if var.is_empty() || !var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!("invalid H46a variable name '{var}' in '{s}'"));
            }
            let val = rhs.trim().parse::<i64>()
                .map_err(|_| format!("invalid H46a integer value '{rhs}' in '{s}'"))?;
            return Ok(SurfaceWireAtom::var_cmp(var, op, val));
        }
    }
    Err(format!("invalid H46a atom '{s}' (expected <var><op><int>)"))
}

pub fn parse_h46a_proposal(raw: &str) -> Result<H46aProposal, String> {
    let parsed = serde_json::from_str::<H46aProposal>(raw.trim())
        .map_err(|e| format!("invalid H46aProposal JSON: {e}"))?;
    let _ = parsed.to_surface_wire()?;
    Ok(parsed)
}

fn int_range_regex(min: i64, max: i64) -> String {
    if min == 0 && max == 5 {
        "[0-5]".into()
    } else if min == 0 && max == 100 {
        "(100|[1-9]?[0-9])".into()
    } else if min >= 0 && max <= 9 {
        format!("[{min}-{max}]")
    } else if min >= 0 {
        "[0-9]{1,5}".into()
    } else {
        "-?[0-9]{1,5}".into()
    }
}

/// Strict draft-07, recursion-free, sort-typed `LLGuidance`-safe JSON Schema for `H46aProposal`.
pub fn h46a_json_schema_for_descriptor(desc: &SpecFrameDescriptor) -> Value {
    let mut atom_variants: Vec<Value> = Vec::new();
    let bool_names: Vec<&str> = desc.variables.iter().filter(|v| v.is_bool()).map(|v| v.name.as_str()).collect();
    if !bool_names.is_empty() {
        let pat = format!("^({})(==|!=)[01]$", bool_names.join("|"));
        atom_variants.push(json!({ "type": "string", "pattern": pat }));
    }
    let mut int_groups: Vec<(i64, i64, Vec<&str>)> = Vec::new();
    for v in &desc.variables {
        if let DomainVarKind::BoundedInt { min, max } = v.kind {
            if let Some((_, _, names)) = int_groups.iter_mut().find(|(lo, hi, _)| *lo == min && *hi == max) {
                names.push(v.name.as_str());
            } else {
                int_groups.push((min, max, vec![v.name.as_str()]));
            }
        }
    }
    for (min, max, names) in int_groups {
        let pat = format!("^({})(<=|>=|==|!=|<|>){}$", names.join("|"), int_range_regex(min, max));
        atom_variants.push(json!({ "type": "string", "pattern": pat }));
    }
    let atom_schema = if atom_variants.len() == 1 {
        atom_variants.remove(0)
    } else {
        json!({ "anyOf": atom_variants })
    };
    let branch_schema = json!({
        "type": "object",
        "properties": {
            "j": { "type": "string", "enum": ["&", "|", "!&", "!|"] },
            "a": { "type": "array", "minItems": 1, "maxItems": 4, "items": atom_schema.clone() }
        },
        "required": ["j", "a"],
        "additionalProperties": false
    });
    let sat_schema = json!({
        "type": "object",
        "properties": {
            "s": { "type": "string", "enum": ["sat"] },
            "g": { "type": "array", "maxItems": 4, "items": atom_schema },
            "o": { "type": "string", "enum": ["&", "|", "!", "^", "=>", "uw", "us"] },
            "b": { "type": "array", "minItems": 1, "maxItems": 4, "items": branch_schema }
        },
        "required": ["s", "o", "b"],
        "additionalProperties": false
    });
    let short_branch = |tag: &str| {
        json!({
            "type": "object",
            "properties": { "s": { "type": "string", "enum": [tag] } },
            "required": ["s"],
            "additionalProperties": false
        })
    };
    json!({
        "oneOf": [
            sat_schema,
            short_branch("unsat"),
            short_branch("contradiction"),
            short_branch("abstain")
        ]
    })
}
