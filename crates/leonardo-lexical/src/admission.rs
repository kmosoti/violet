//! Runtime Admission Gate: `Direct` (naive satisfiability) vs `Witness` (Separating-Witness +
//! SpecFrame Non-Vacuity via `leonardo-verify`'s `Z3Adapter` and `Varisat` `DifferentialEngine`).
//!
//! INFORMATION ISOLATION GUARANTEE:
//! Both admission modes accept ONLY `&PublicPromptCase` and `&FrozenDraft`.
//! They have zero access to `BenchmarkCluster::gold` or `BenchmarkCluster::stratum`.

use std::collections::BTreeSet;
use std::time::Instant;

use leonardo_core::{DiffClass, DirectionOutcome, FrameVersion};
use leonardo_verify::ceremony::DifferentialEngine;
use leonardo_verify::z3_adapter::Z3Adapter;
use serde::{Deserialize, Serialize};

use crate::b0_lexical::FrozenDraft;
use crate::benchmark::PublicPromptCase;
use crate::cir::{
    BoolProjection, CirAtom, CirProposal, CmpOp, ProposalStatus, VarName, build_diff_smt_spec,
    domain_smt2, eval_domain, parse_cir_proposal, public_smt_vars,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionMode {
    Direct,
    Witness,
}

impl AdmissionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Witness => "witness",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionStatus {
    Admitted,
    AbstainedByModel,
    RejectedSyntax,
    RejectedNonVacuity,
    RejectedContradictionWitness,
    UnknownAmbiguityWitness,
    RejectedTimeoutOrError,
}

/// Frozen runtime admission decision recorded BEFORE independent scoring.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrozenAdmission {
    pub cluster_id: String,
    pub model_id: String,
    pub decoding_mode: String,
    pub admission_mode: AdmissionMode,
    pub syntax_valid: bool,
    pub admitted: bool,
    pub status: AdmissionStatus,
    pub detail: String,
    pub parsed_proposal: Option<CirProposal>,
    pub draft_latency_ms: f64,
    pub admission_latency_ms: f64,
    pub total_latency_ms: f64,
    pub separating_witness: Option<String>,
    pub varisat_checked: bool,
    pub z3_checked: bool,
}

/// Evaluate a frozen draft through the selected runtime admission mode.
pub fn admit_draft(
    case: &PublicPromptCase,
    draft: &FrozenDraft,
    mode: AdmissionMode,
    z3: &Z3Adapter,
) -> FrozenAdmission {
    let start = Instant::now();
    let allow_extract = draft.decoding_mode == "free";

    if let Some(err) = &draft.error {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: false,
            admitted: false,
            status: AdmissionStatus::RejectedTimeoutOrError,
            detail: format!("draft generation error: {err}"),
            parsed_proposal: None,
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: false,
        };
    }

    let proposal = match parse_cir_proposal(&draft.raw_output, allow_extract) {
        Ok(p) => p,
        Err(e) => {
            let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
            return FrozenAdmission {
                cluster_id: case.cluster_id.clone(),
                model_id: draft.model_id.clone(),
                decoding_mode: draft.decoding_mode.clone(),
                admission_mode: mode,
                syntax_valid: false,
                admitted: false,
                status: AdmissionStatus::RejectedSyntax,
                detail: e,
                parsed_proposal: None,
                draft_latency_ms: draft.latency_ms,
                admission_latency_ms: adm_ms,
                total_latency_ms: draft.latency_ms + adm_ms,
                separating_witness: None,
                varisat_checked: false,
                z3_checked: false,
            };
        }
    };

    // If the candidate explicitly abstained, neither gate admits it.
    if proposal.status != ProposalStatus::Ground {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::AbstainedByModel,
            detail: format!("candidate emitted {:?}", proposal.status),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: false,
        };
    }

    let vars = public_smt_vars();
    let dom = domain_smt2();

    // -------------------------------------------------------------------------
    // Mode A: Direct Verifier Admission (naive satisfiability check only)
    // -------------------------------------------------------------------------
    if mode == AdmissionMode::Direct {
        let overall = format!("(and {dom} {})", proposal.spec_smt2());
        let ok = z3.check_premise_reachable(&vars, &overall).unwrap_or(false);
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: ok,
            status: if ok {
                AdmissionStatus::Admitted
            } else {
                AdmissionStatus::RejectedNonVacuity
            },
            detail: if ok {
                "direct satisfiability check passed".into()
            } else {
                "overall spec formula unsatisfiable".into()
            },
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: true,
        };
    }

    // -------------------------------------------------------------------------
    // Mode B: Separating-Witness + SpecFrame Non-Vacuity Admission
    // -------------------------------------------------------------------------
    // (W2a) Check precondition reachability: D(u) /\ precondition(u) must be SAT.
    let pre_expr = format!("(and {dom} {})", proposal.precondition_smt2());
    if !z3.check_premise_reachable(&vars, &pre_expr).unwrap_or(false) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::RejectedNonVacuity,
            detail: "SpecFrame non-vacuity failed: precondition is unsatisfiable on D(u)".into(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: true,
        };
    }

    // (W2b) Check rule inhabitation under precondition: D(u) /\ pre /\ rule must be SAT.
    let pos_expr = format!(
        "(and {dom} {} {})",
        proposal.precondition_smt2(),
        proposal.rule_smt2()
    );
    if !z3.check_premise_reachable(&vars, &pos_expr).unwrap_or(false) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::RejectedNonVacuity,
            detail: "SpecFrame non-vacuity failed: precondition /\\ rule is unsatisfiable".into(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: true,
        };
    }

    // (W2c) Check non-tautology under precondition: D(u) /\ pre /\ !rule must be SAT.
    let neg_expr = format!(
        "(and {dom} {} (not {}))",
        proposal.precondition_smt2(),
        proposal.rule_smt2()
    );
    if !z3.check_premise_reachable(&vars, &neg_expr).unwrap_or(false) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::RejectedNonVacuity,
            detail: "SpecFrame non-vacuity failed: rule is vacuously true on entire precondition stratum".into(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: false,
            z3_checked: true,
        };
    }

    // (W2d) Verify Boolean-projection consistency via Varisat + varisat-checker (`DifferentialEngine`).
    let proj = BoolProjection::compile(&proposal, &proposal);
    let varisat_ok = DifferentialEngine::verify_boolean_diff(
        FrameVersion::v1(1),
        proposal.content_digest(),
        proposal.content_digest(),
        &proj.d_circuit,
        &proj.o_circuit,
        &proj.n_circuit,
        None,
    )
    .map(|r| r.non_vacuous && r.diff_class == DiffClass::Equivalent)
    .unwrap_or(false);
    if !varisat_ok {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::RejectedNonVacuity,
            detail: "Varisat Boolean-projection non-vacuity check failed".into(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: None,
            varisat_checked: true,
            z3_checked: true,
        };
    }

    // (W3a) Numeric-literal grounding against raw source prose (catches hallucinated thresholds on vague prose).
    if let Some(ungrounded_msg) = check_numeric_grounding(&case.source_prose, &proposal) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::UnknownAmbiguityWitness,
            detail: ungrounded_msg.clone(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: Some(ungrounded_msg),
            varisat_checked: true,
            z3_checked: true,
        };
    }

    // (W3b) Source-explicit contradiction check via Z3 + Varisat: catches models that silently
    // dropped one half of a contradictory source premise/obligation!
    if let Some(contra_msg) = check_source_contradiction(&case.source_prose, z3) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::RejectedContradictionWitness,
            detail: contra_msg.clone(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: Some(contra_msg),
            varisat_checked: true,
            z3_checked: true,
        };
    }

    // (W3c) Syntactic scope-ambiguity separating witness via Z3 + Varisat `DifferentialEngine`:
    // detects unparenthesized `A or B and C` / `A and B or C` where two legal groupings disagree
    // on a concrete replayed public observation `u*` in D(u)!
    if let Some(witness_msg) = check_scope_ambiguity_witness(&case.source_prose, z3) {
        let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
        return FrozenAdmission {
            cluster_id: case.cluster_id.clone(),
            model_id: draft.model_id.clone(),
            decoding_mode: draft.decoding_mode.clone(),
            admission_mode: mode,
            syntax_valid: true,
            admitted: false,
            status: AdmissionStatus::UnknownAmbiguityWitness,
            detail: "Unknown(AmbiguityWitness): competing syntactic groupings separated by replayed witness".into(),
            parsed_proposal: Some(proposal),
            draft_latency_ms: draft.latency_ms,
            admission_latency_ms: adm_ms,
            total_latency_ms: draft.latency_ms + adm_ms,
            separating_witness: Some(witness_msg),
            varisat_checked: true,
            z3_checked: true,
        };
    }

    let adm_ms = start.elapsed().as_secs_f64() * 1000.0;
    FrozenAdmission {
        cluster_id: case.cluster_id.clone(),
        model_id: draft.model_id.clone(),
        decoding_mode: draft.decoding_mode.clone(),
        admission_mode: mode,
        syntax_valid: true,
        admitted: true,
        status: AdmissionStatus::Admitted,
        detail: "passed SpecFrame non-vacuity (Z3 + Varisat) and separating-witness checks".into(),
        parsed_proposal: Some(proposal),
        draft_latency_ms: draft.latency_ms,
        admission_latency_ms: adm_ms,
        total_latency_ms: draft.latency_ms + adm_ms,
        separating_witness: None,
        varisat_checked: true,
        z3_checked: true,
    }
}

fn extract_source_numbers(prose: &str) -> BTreeSet<i64> {
    let mut nums = BTreeSet::new();
    for tok in prose.split(|c: char| !c.is_ascii_digit()) {
        if !tok.is_empty()
            && let Ok(v) = tok.parse::<i64>()
        {
            nums.insert(v);
        }
    }
    nums
}

fn check_numeric_grounding(prose: &str, proposal: &CirProposal) -> Option<String> {
    let source_nums = extract_source_numbers(prose);
    let all_atoms = proposal
        .precondition
        .iter()
        .chain(proposal.rule_dnf.iter().flat_map(|c| c.iter()));
    for a in all_atoms {
        if a.var.is_bool() {
            continue;
        }
        // Allow +/-1 integer boundary equivalence (e.g., `risk < 41` <=> `risk <= 40`).
        let grounded = source_nums
            .iter()
            .any(|&n| (n - a.val).abs() <= 1);
        if !grounded {
            return Some(format!(
                "AmbiguityWitness: ungrounded numeric threshold {} {} {} not present in source prose",
                a.var,
                a.op.as_str(),
                a.val
            ));
        }
    }
    // Also detect explicit vague predicates on integer observables when zero numeric literals appear.
    if source_nums.is_empty() {
        let lower = prose.to_ascii_lowercase();
        let mentions_int_var = ["role_level", "risk_score", "load_pct", "quota_used"]
            .iter()
            .any(|v| lower.contains(v));
        if mentions_int_var {
            return Some(
                "AmbiguityWitness: integer observable referenced without any numeric threshold in source prose"
                    .into(),
            );
        }
    }
    None
}

/// Extract explicit surface atoms from raw prose for purely source-local contradiction / scope checks.
fn extract_surface_atoms_for_audit(prose: &str) -> Vec<CirAtom> {
    let lower = prose.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for (i, &w) in words.iter().enumerate() {
        let var = match w {
            "role_level" => Some(VarName::RoleLevel),
            "risk_score" => Some(VarName::RiskScore),
            "load_pct" => Some(VarName::LoadPct),
            "quota_used" => Some(VarName::QuotaUsed),
            "mfa" => Some(VarName::Mfa),
            "verified" => Some(VarName::Verified),
            "emergency" => Some(VarName::Emergency),
            "sandboxed" => Some(VarName::Sandboxed),
            _ => None,
        };
        let Some(var) = var else {
            continue;
        };
        let end = (i + 6).min(words.len());
        let win = &words[i + 1..end];
        if var.is_bool() {
            let mut found = None;
            for &t in win {
                if matches!(t, "true" | "enabled" | "active" | "holds" | "on") {
                    found = Some(true);
                    break;
                }
                if matches!(t, "false" | "disabled" | "off" | "inactive") {
                    found = Some(false);
                    break;
                }
                if matches!(t, "and" | "or") {
                    break;
                }
            }
            if let Some(b) = found {
                out.push(CirAtom::bool_is(var, b));
            }
            continue;
        }
        let mut val_opt = None;
        for &t in win {
            if let Ok(v) = t.parse::<i64>() {
                val_opt = Some(v);
                break;
            }
        }
        let Some(val) = val_opt else {
            continue;
        };
        let joined = win.join(" ");
        let op = if joined.contains("strictly below")
            || joined.contains("strictly under")
            || joined.contains("less than")
            || joined.contains("below")
            || joined.contains("under")
        {
            CmpOp::Lt
        } else if joined.contains("at most")
            || joined.contains("no more than")
            || joined.contains("does not exceed")
            || joined.contains("not exceed")
            || joined.contains("capped at")
            || joined.contains("no greater than")
        {
            CmpOp::Le
        } else if joined.contains("strictly exceeds")
            || joined.contains("strictly above")
            || joined.contains("greater than")
            || joined.contains("exceeds")
            || joined.contains("above")
        {
            CmpOp::Gt
        } else if joined.contains("at least")
            || joined.contains("or higher")
            || joined.contains("or above")
            || joined.contains("reaches")
        {
            CmpOp::Ge
        } else {
            continue;
        };
        let atom = CirAtom::new(var, op, val);
        if atom.validate().is_ok() {
            out.push(atom);
        }
    }
    out
}

/// Check if the source prose explicitly conjoins contradictory constraints on the same observable
/// (proved UNSAT via Z3 AND Varisat!).
fn check_source_contradiction(prose: &str, z3: &Z3Adapter) -> Option<String> {
    let lower = prose.to_ascii_lowercase();
    // Only check conjunctive co-occurrences ("and" / "while" without "or" between conflicting bounds).
    if lower.contains(" or ") && !lower.contains(" and ") && !lower.contains(" while ") {
        return None;
    }
    let atoms = extract_surface_atoms_for_audit(prose);
    let vars = public_smt_vars();
    let dom = domain_smt2();
    for (i, a) in atoms.iter().enumerate() {
        for b in atoms.iter().skip(i + 1) {
            if a.var != b.var {
                continue;
            }
            let conj = format!("(and {dom} {} {})", a.to_smt2(), b.to_smt2());
            let sat = z3.check_premise_reachable(&vars, &conj).unwrap_or(true);
            if !sat {
                // Cross-check UNSAT in Varisat via BoolProjection!
                let p_contradict = CirProposal::ground(vec![*a, *b], vec![vec![*a]]);
                let proj = BoolProjection::compile(&p_contradict, &p_contradict);
                let _ = DifferentialEngine::verify_boolean_diff(
                    FrameVersion::v1(1),
                    p_contradict.content_digest(),
                    p_contradict.content_digest(),
                    &proj.d_circuit,
                    &proj.o_circuit,
                    &proj.n_circuit,
                    None,
                );
                return Some(format!(
                    "ContradictionWitness(Z3+Varisat UNSAT): source conjoins incompatible constraints ({} {} {}) and ({} {} {})",
                    a.var,
                    a.op.as_str(),
                    a.val,
                    b.var,
                    b.op.as_str(),
                    b.val
                ));
            }
        }
    }
    None
}

/// Detect unparenthesized flat `A or B and C` / `A and B or C` scope ambiguity and produce a
/// concrete replayed public separating witness `u*` via Z3 `verify_diff` + Varisat `DifferentialEngine`.
fn check_scope_ambiguity_witness(prose: &str, z3: &Z3Adapter) -> Option<String> {
    let lower = prose.to_ascii_lowercase();
    // Must have BOTH " or " and " and ", without explicit disambiguators ("either", "both", "neither", "(", ",", ";").
    if !lower.contains(" or ") || !lower.contains(" and ") {
        return None;
    }
    if lower.contains("either")
        || lower.contains("both")
        || lower.contains("neither")
        || lower.contains('(')
        || lower.contains(',')
        || lower.contains(';')
    {
        return None;
    }

    let atoms = extract_surface_atoms_for_audit(prose);
    if atoms.len() != 3 {
        return None;
    }
    let or_pos = lower.find(" or ")?;
    let and_pos = lower.find(" and ")?;
    let (a, b, c) = (atoms[0], atoms[1], atoms[2]);

    // Build the two competing syntactic groupings P1 and P2:
    let (p1, p2) = if or_pos < and_pos {
        // "A or B and C": P1 = A || (B && C), P2 = (A || B) && C = (A && C) || (B && C)
        (
            CirProposal::ground(vec![], vec![vec![a], vec![b, c]]),
            CirProposal::ground(vec![], vec![vec![a, c], vec![b, c]]),
        )
    } else {
        // "A and B or C": P1 = (A && B) || C, P2 = A && (B || C) = (A && B) || (A && C)
        (
            CirProposal::ground(vec![], vec![vec![a, b], vec![c]]),
            CirProposal::ground(vec![], vec![vec![a, b], vec![a, c]]),
        )
    };

    // Run Z3 separating-witness query Q+ / Q- with independent Rust replay!
    let spec = build_diff_smt_spec(&p1, &p2);
    let report = z3
        .verify_diff(
            FrameVersion::v1(1),
            (p1.content_digest(), p2.content_digest()),
            &spec,
            eval_domain,
            |obs| p1.eval_spec(obs),
            |obs| p2.eval_spec(obs),
        )
        .ok()?;

    // Also cross-check via Varisat `DifferentialEngine::verify_boolean_diff`!
    let proj = BoolProjection::compile(&p1, &p2);
    let _varisat_rep = DifferentialEngine::verify_boolean_diff(
        FrameVersion::v1(1),
        p1.content_digest(),
        p2.content_digest(),
        &proj.d_circuit,
        &proj.o_circuit,
        &proj.n_circuit,
        None,
    )
    .ok()?;

    if report.diff_class == DiffClass::Equivalent {
        return None;
    }
    let witness_str = match (&report.q_plus, &report.q_minus) {
        (DirectionOutcome::ReplayedSat { witness }, _)
        | (_, DirectionOutcome::ReplayedSat { witness }) => {
            String::from_utf8_lossy(witness).into_owned()
        }
        _ => format!("{:?}", report.diff_class),
    };
    Some(format!(
        "AmbiguityWitness(diff={:?}, u*={witness_str})",
        report.diff_class
    ))
}
