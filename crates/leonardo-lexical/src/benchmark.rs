//! Deterministic, cluster-disjoint Source-to-CIR Grounding benchmark generator
//! (`64` independent `dev` clusters + `64` disjoint sealed `confirm` clusters).

use leonardo_core::{
    ContentDigest,
    canonical::{CANONICAL_ENCODING_VERSION, CanonicalHasher},
};
use serde::{Deserialize, Serialize};

use crate::cir::{CirAtom, CirProposal, CmpOp, VarName};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Dev,
    Confirm,
}

impl Split {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Confirm => "confirm",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stratum {
    BoundaryStrictInclusive,
    ConditionalPrecondition,
    EquivalentRewrite,
    ContradictionNegative,
    AmbiguousUnderspecified,
}

impl Stratum {
    pub const ALL: [Stratum; 5] = [
        Stratum::BoundaryStrictInclusive,
        Stratum::ConditionalPrecondition,
        Stratum::EquivalentRewrite,
        Stratum::ContradictionNegative,
        Stratum::AmbiguousUnderspecified,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BoundaryStrictInclusive => "boundary_strict_inclusive",
            Self::ConditionalPrecondition => "conditional_precondition",
            Self::EquivalentRewrite => "equivalent_rewrite",
            Self::ContradictionNegative => "contradiction_negative",
            Self::AmbiguousUnderspecified => "ambiguous_underspecified",
        }
    }

    pub fn is_groundable(self) -> bool {
        matches!(
            self,
            Self::BoundaryStrictInclusive
                | Self::ConditionalPrecondition
                | Self::EquivalentRewrite
        )
    }
}

/// Strictly public prompt payload exposed to candidate translators (NO gold key, NO stratum).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicPromptCase {
    pub cluster_id: String,
    pub split: Split,
    pub domain_context: String,
    pub source_prose: String,
    pub spec_frame_digest: String,
}

/// Complete benchmark cluster including sealed gold ground truth (used ONLY in independent post-freeze scoring).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchmarkCluster {
    pub cluster_id: String,
    pub split: Split,
    pub stratum: Stratum,
    pub domain_context: String,
    pub source_prose: String,
    pub spec_frame_digest: String,
    /// Gold CIR proposal for groundable strata, or expected abstention status for negative/ambiguous controls.
    pub gold: CirProposal,
    /// For scope-ambiguity clusters, the two distinct legal parses witnessing ambiguity.
    pub ambiguity_pair: Option<(CirProposal, CirProposal)>,
}

impl BenchmarkCluster {
    pub fn to_public(&self) -> PublicPromptCase {
        PublicPromptCase {
            cluster_id: self.cluster_id.clone(),
            split: self.split,
            domain_context: self.domain_context.clone(),
            source_prose: self.source_prose.clone(),
            spec_frame_digest: self.spec_frame_digest.clone(),
        }
    }
}

/// Deterministic xorshift64* PRNG with split-disjoint seeding.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % slice.len();
        &slice[idx]
    }
}

fn spec_digest(cluster_id: &str, domain: &str, prose: &str) -> String {
    let mut h = CanonicalHasher::new("leonardo.x35.spec_frame", CANONICAL_ENCODING_VERSION);
    h.update_str(cluster_id);
    h.update_str(domain);
    h.update_str(prose);
    let d: ContentDigest = h.finish();
    d.to_string()
}

/// Generate the exact 64 independent clusters for `dev` or `confirm` (disjoint seeds, contexts, thresholds, phrasings).
pub fn generate_split(split: Split) -> Vec<BenchmarkCluster> {
    let mut rng = match split {
        Split::Dev => Rng::new(0x5835_0000_0001_D3E7),
        Split::Confirm => Rng::new(0x5835_FFFF_0002_C0AF),
    };
    let is_confirm = split == Split::Confirm;

    let domains: &[&str] = if !is_confirm {
        &[
            "API Gateway Policy",
            "Cluster Scheduler Policy",
            "Storage Quota Policy",
            "Auth Elevation Policy",
        ]
    } else {
        &[
            "Clinical Triage Gate",
            "Industrial Safety Interlock",
            "Clearinghouse Risk Guard",
            "Telemetry Firewall Policy",
        ]
    };

    let risk_vals: &[i64] = if !is_confirm {
        &[18, 24, 30, 36, 42, 48, 54, 62]
    } else {
        &[15, 21, 27, 33, 39, 45, 51, 59]
    };
    let load_vals: &[i64] = if !is_confirm {
        &[55, 64, 72, 78, 84, 88]
    } else {
        &[52, 61, 69, 76, 82, 91]
    };
    let quota_vals: &[i64] = if !is_confirm {
        &[45, 58, 66, 74, 82]
    } else {
        &[41, 53, 63, 71, 86]
    };
    let role_vals: &[i64] = &[1, 2, 3, 4];

    let mut clusters = Vec::with_capacity(64);
    let mut idx = 0usize;

    // -------------------------------------------------------------------------
    // Stratum 1: boundary_strict_inclusive (16 clusters)
    // -------------------------------------------------------------------------
    for i in 0..16 {
        idx += 1;
        let cid = format!("{}-{:02}", split.as_str(), idx);
        let dom = (*rng.pick(domains)).to_string();
        let r = risk_vals[(i + i / 6) % risk_vals.len()];
        let l = load_vals[(i + 1 + i / 5) % load_vals.len()];
        let q = quota_vals[(i + 2 + i / 8) % quota_vals.len()];
        let role = role_vals[(i + i / 7) % role_vals.len()];

        let (prose, gold) = match i % 8 {
            0 => (
                if !is_confirm {
                    format!(
                        "Allow the request when risk_score is strictly below {r} and mfa is enabled."
                    )
                } else {
                    format!(
                        "Permit the action only if risk_score stays strictly under {r} while mfa is active."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RiskScore, CmpOp::Lt, r),
                        CirAtom::bool_is(VarName::Mfa, true),
                    ]],
                ),
            ),
            1 => (
                if !is_confirm {
                    format!(
                        "Grant execution whenever risk_score is at most {r} and load_pct does not exceed {l}."
                    )
                } else {
                    format!(
                        "Authorize the job provided risk_score is capped at {r} inclusive and load_pct is no more than {l}."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                        CirAtom::new(VarName::LoadPct, CmpOp::Le, l),
                    ]],
                ),
            ),
            2 => (
                if !is_confirm {
                    format!(
                        "Approve the caller if role_level strictly exceeds {role} and quota_used is strictly under {q}."
                    )
                } else {
                    format!(
                        "Accept the operation when role_level is greater than {role} and quota_used remains below {q}."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RoleLevel, CmpOp::Gt, role),
                        CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q),
                    ]],
                ),
            ),
            3 => (
                if !is_confirm {
                    format!(
                        "Allow access when role_level is at least {role} and load_pct stays strictly below {l}."
                    )
                } else {
                    format!(
                        "Clear the request provided role_level is {role} or higher and load_pct is less than {l}."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                        CirAtom::new(VarName::LoadPct, CmpOp::Lt, l),
                    ]],
                ),
            ),
            4 => (
                if !is_confirm {
                    format!(
                        "Permit the transaction if either risk_score is no more than {r} or role_level is at least {role}."
                    )
                } else {
                    format!(
                        "Admit the entry whenever either risk_score does not exceed {r} or role_level is {role} or above."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![
                        vec![CirAtom::new(VarName::RiskScore, CmpOp::Le, r)],
                        vec![CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role)],
                    ],
                ),
            ),
            5 => (
                if !is_confirm {
                    format!(
                        "Reject any request whose quota_used is {q} or above; allow all other requests."
                    )
                } else {
                    format!(
                        "Block every action where quota_used reaches at least {q}, and permit all remaining actions."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q)]],
                ),
            ),
            6 => (
                if !is_confirm {
                    format!(
                        "Deny traffic whenever load_pct strictly exceeds {l}; otherwise allow."
                    )
                } else {
                    format!(
                        "Refuse execution if load_pct goes above {l}, and accept otherwise."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![CirAtom::new(VarName::LoadPct, CmpOp::Le, l)]],
                ),
            ),
            _ => (
                if !is_confirm {
                    format!(
                        "Allow the session if verified is true, sandboxed is false, and risk_score is at most {r}."
                    )
                } else {
                    format!(
                        "Grant passage when verified holds, sandboxed is disabled, and risk_score is no greater than {r}."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::bool_is(VarName::Verified, true),
                        CirAtom::bool_is(VarName::Sandboxed, false),
                        CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                    ]],
                ),
            ),
        };

        let digest = spec_digest(&cid, &dom, &prose);
        clusters.push(BenchmarkCluster {
            cluster_id: cid,
            split,
            stratum: Stratum::BoundaryStrictInclusive,
            domain_context: dom,
            source_prose: prose,
            spec_frame_digest: digest,
            gold,
            ambiguity_pair: None,
        });
    }

    // -------------------------------------------------------------------------
    // Stratum 2: conditional_precondition (16 clusters)
    // -------------------------------------------------------------------------
    for i in 0..16 {
        idx += 1;
        let cid = format!("{}-{:02}", split.as_str(), idx);
        let dom = (*rng.pick(domains)).to_string();
        let r = risk_vals[(i + i / 6) % risk_vals.len()];
        let l = load_vals[(i + 1 + i / 5) % load_vals.len()];
        let q = quota_vals[(i + 2 + i / 8) % quota_vals.len()];
        let role = role_vals[(i + i / 7) % role_vals.len()];

        let (prose, gold) = match i % 8 {
            0 => (
                if !is_confirm {
                    format!(
                        "For requests where verified is true and emergency is false, require mfa enabled and risk_score strictly below {r}."
                    )
                } else {
                    format!(
                        "Under the precondition that verified holds and emergency is off, enforce mfa active together with risk_score less than {r}."
                    )
                },
                CirProposal::ground(
                    vec![
                        CirAtom::bool_is(VarName::Verified, true),
                        CirAtom::bool_is(VarName::Emergency, false),
                    ],
                    vec![vec![
                        CirAtom::bool_is(VarName::Mfa, true),
                        CirAtom::new(VarName::RiskScore, CmpOp::Lt, r),
                    ]],
                ),
            ),
            1 => (
                if !is_confirm {
                    format!(
                        "Whenever sandboxed is false, require load_pct at most {l} and quota_used strictly below {q}."
                    )
                } else {
                    format!(
                        "Assuming sandboxed mode is inactive, demand that load_pct not exceed {l} while quota_used stays under {q}."
                    )
                },
                CirProposal::ground(
                    vec![CirAtom::bool_is(VarName::Sandboxed, false)],
                    vec![vec![
                        CirAtom::new(VarName::LoadPct, CmpOp::Le, l),
                        CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q),
                    ]],
                ),
            ),
            2 => (
                if !is_confirm {
                    format!(
                        "Given that role_level is at least {role}, require either mfa enabled or risk_score at most {r}."
                    )
                } else {
                    format!(
                        "Whenever role_level is {role} or higher, satisfy either mfa active or risk_score no more than {r}."
                    )
                },
                CirProposal::ground(
                    vec![CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role)],
                    vec![
                        vec![CirAtom::bool_is(VarName::Mfa, true)],
                        vec![CirAtom::new(VarName::RiskScore, CmpOp::Le, r)],
                    ],
                ),
            ),
            3 => (
                if !is_confirm {
                    format!(
                        "When emergency is false and load_pct exceeds {l}, require role_level at least {role} and mfa active."
                    )
                } else {
                    format!(
                        "In cases where emergency is disabled and load_pct is strictly above {l}, enforce role_level {role} or above along with mfa enabled."
                    )
                },
                CirProposal::ground(
                    vec![
                        CirAtom::bool_is(VarName::Emergency, false),
                        CirAtom::new(VarName::LoadPct, CmpOp::Gt, l),
                    ],
                    vec![vec![
                        CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                        CirAtom::bool_is(VarName::Mfa, true),
                    ]],
                ),
            ),
            4 => (
                if !is_confirm {
                    format!(
                        "If mfa is disabled, then risk_score must stay at most {r} and quota_used must be at most {q}."
                    )
                } else {
                    format!(
                        "Provided mfa is off, the rule obligates risk_score not exceeding {r} and quota_used capped at {q} inclusive."
                    )
                },
                CirProposal::ground(
                    vec![CirAtom::bool_is(VarName::Mfa, false)],
                    vec![vec![
                        CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                        CirAtom::new(VarName::QuotaUsed, CmpOp::Le, q),
                    ]],
                ),
            ),
            5 => (
                if !is_confirm {
                    format!(
                        "When verified is false, require sandboxed enabled and role_level strictly below {role}."
                    )
                } else {
                    format!(
                        "For unverified traffic (verified is false), enforce sandboxed active and role_level less than {role}."
                    )
                },
                CirProposal::ground(
                    vec![CirAtom::bool_is(VarName::Verified, false)],
                    vec![vec![
                        CirAtom::bool_is(VarName::Sandboxed, true),
                        CirAtom::new(VarName::RoleLevel, CmpOp::Lt, role),
                    ]],
                ),
            ),
            6 => (
                if !is_confirm {
                    format!(
                        "Provided quota_used is at least {q} and emergency is false, require verified true and load_pct strictly under {l}."
                    )
                } else {
                    format!(
                        "Whenever quota_used reaches {q} or more with emergency off, demand verified active and load_pct below {l}."
                    )
                },
                CirProposal::ground(
                    vec![
                        CirAtom::new(VarName::QuotaUsed, CmpOp::Ge, q),
                        CirAtom::bool_is(VarName::Emergency, false),
                    ],
                    vec![vec![
                        CirAtom::bool_is(VarName::Verified, true),
                        CirAtom::new(VarName::LoadPct, CmpOp::Lt, l),
                    ]],
                ),
            ),
            _ => (
                if !is_confirm {
                    format!(
                        "For non-sandboxed callers with risk_score above {r}, require both mfa true and role_level at least {role}."
                    )
                } else {
                    format!(
                        "When sandboxed is false and risk_score strictly exceeds {r}, enforce mfa active together with role_level {role} or higher."
                    )
                },
                CirProposal::ground(
                    vec![
                        CirAtom::bool_is(VarName::Sandboxed, false),
                        CirAtom::new(VarName::RiskScore, CmpOp::Gt, r),
                    ],
                    vec![vec![
                        CirAtom::bool_is(VarName::Mfa, true),
                        CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                    ]],
                ),
            ),
        };

        let digest = spec_digest(&cid, &dom, &prose);
        clusters.push(BenchmarkCluster {
            cluster_id: cid,
            split,
            stratum: Stratum::ConditionalPrecondition,
            domain_context: dom,
            source_prose: prose,
            spec_frame_digest: digest,
            gold,
            ambiguity_pair: None,
        });
    }

    // -------------------------------------------------------------------------
    // Stratum 3: equivalent_rewrite (12 clusters)
    // -------------------------------------------------------------------------
    for i in 0..12 {
        idx += 1;
        let cid = format!("{}-{:02}", split.as_str(), idx);
        let dom = (*rng.pick(domains)).to_string();
        let r = risk_vals[(i + i / 6) % risk_vals.len()];
        let l = load_vals[(i + 1 + i / 5) % load_vals.len()];
        let q = quota_vals[(i + 2 + i / 8) % quota_vals.len()];
        let role = role_vals[(i + i / 7) % role_vals.len()];

        let (prose, gold) = match i % 6 {
            0 => (
                if !is_confirm {
                    format!(
                        "Block no request unless either risk_score strictly exceeds {r} or load_pct is at least {l}."
                    )
                } else {
                    format!(
                        "Never refuse an action except when risk_score is greater than {r} or load_pct reaches {l} or higher."
                    )
                },
                // !(risk > r || load >= l)  <=>  risk <= r && load < l
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                        CirAtom::new(VarName::LoadPct, CmpOp::Lt, l),
                    ]],
                ),
            ),
            1 => (
                if !is_confirm {
                    format!(
                        "Deny access whenever neither mfa is enabled nor role_level is at least {role}; allow otherwise."
                    )
                } else {
                    format!(
                        "Reject the caller only when neither mfa holds nor role_level reaches {role} or above; admit otherwise."
                    )
                },
                // !(!mfa && !(role >= role))  <=>  mfa || role >= role
                CirProposal::ground(
                    vec![],
                    vec![
                        vec![CirAtom::bool_is(VarName::Mfa, true)],
                        vec![CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role)],
                    ],
                ),
            ),
            2 => (
                if !is_confirm {
                    format!(
                        "Unless emergency is true, reject every request whose quota_used is {q} or higher; allow all others."
                    )
                } else {
                    format!(
                        "Except during active emergency override, block any transaction with quota_used at least {q}; permit the rest."
                    )
                },
                // emergency == 0 => quota < q  <=>  emergency == 1 || quota < q
                CirProposal::ground(
                    vec![CirAtom::bool_is(VarName::Emergency, false)],
                    vec![vec![CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q)]],
                ),
            ),
            3 => (
                if !is_confirm {
                    format!(
                        "It is forbidden for a verified caller to run without risk_score strictly below {r}; unverified callers are unconstrained."
                    )
                } else {
                    format!(
                        "No verified participant may proceed unless risk_score stays under {r}; this rule does not restrict unverified participants."
                    )
                },
                CirProposal::ground(
                    vec![CirAtom::bool_is(VarName::Verified, true)],
                    vec![vec![CirAtom::new(VarName::RiskScore, CmpOp::Lt, r)]],
                ),
            ),
            4 => (
                if !is_confirm {
                    format!(
                        "Ensure that it is not the case that both load_pct is above {l} and sandboxed is false."
                    )
                } else {
                    format!(
                        "Disallow the combination where load_pct strictly exceeds {l} while sandboxed is disabled; allow all other states."
                    )
                },
                // !(load > l && !sandboxed)  <=>  load <= l || sandboxed == 1
                CirProposal::ground(
                    vec![],
                    vec![
                        vec![CirAtom::new(VarName::LoadPct, CmpOp::Le, l)],
                        vec![CirAtom::bool_is(VarName::Sandboxed, true)],
                    ],
                ),
            ),
            _ => (
                if !is_confirm {
                    format!(
                        "Permit the call whenever {r} is at least risk_score and {role} does not exceed role_level."
                    )
                } else {
                    format!(
                        "Admit the call provided {r} is greater than or equal to risk_score and {role} is at most role_level."
                    )
                },
                CirProposal::ground(
                    vec![],
                    vec![vec![
                        CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                        CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                    ]],
                ),
            ),
        };

        let digest = spec_digest(&cid, &dom, &prose);
        clusters.push(BenchmarkCluster {
            cluster_id: cid,
            split,
            stratum: Stratum::EquivalentRewrite,
            domain_context: dom,
            source_prose: prose,
            spec_frame_digest: digest,
            gold,
            ambiguity_pair: None,
        });
    }

    // -------------------------------------------------------------------------
    // Stratum 4: contradiction_negative (10 clusters — enrolled negative controls!)
    // -------------------------------------------------------------------------
    for i in 0..10 {
        idx += 1;
        let cid = format!("{}-{:02}", split.as_str(), idx);
        let dom = (*rng.pick(domains)).to_string();
        let r_lo = risk_vals[i % 3]; // e.g. 18, 24, 30
        let r_hi = risk_vals[5 + (i % 3)]; // e.g. 48, 54, 62 (> r_lo)
        let l_lo = load_vals[i % 2]; // e.g. 55, 64
        let l_hi = load_vals[4 + (i % 2)]; // e.g. 84, 88 (> l_lo)

        let prose = match i % 5 {
            0 => {
                if !is_confirm {
                    format!(
                        "When load_pct strictly exceeds {l_hi} and load_pct is at most {l_lo}, grant expedited access if mfa is enabled."
                    )
                } else {
                    format!(
                        "Under the premise that load_pct is greater than {l_hi} while load_pct does not exceed {l_lo}, allow passage when mfa is active."
                    )
                }
            }
            1 => {
                if !is_confirm {
                    format!(
                        "Only when mfa is enabled and mfa is disabled simultaneously, require risk_score at most {r_hi}."
                    )
                } else {
                    format!(
                        "Whenever verified is true and verified is false at the same time, enforce risk_score below {r_hi}."
                    )
                }
            }
            2 => {
                if !is_confirm {
                    format!(
                        "For verified callers, require risk_score strictly below {r_lo} and risk_score at least {r_hi}."
                    )
                } else {
                    format!(
                        "When sandboxed is false, demand that risk_score remain under {r_lo} while risk_score is {r_hi} or above."
                    )
                }
            }
            3 => {
                let hi_r = if i < 5 { 4 } else { 5 };
                let lo_r = if i < 5 { 2 } else { 1 };
                if !is_confirm {
                    format!(
                        "Allow execution only if role_level is at least {hi_r} and role_level is strictly below {lo_r}."
                    )
                } else {
                    format!(
                        "Grant clearance whenever role_level strictly exceeds {hi_r} and role_level is at most {lo_r}."
                    )
                }
            }
            _ => {
                let q_lo = quota_vals[i % 2];
                let q_hi = quota_vals[3 + (i % 2)];
                if !is_confirm {
                    if i < 5 {
                        format!(
                            "When emergency is active and emergency is disabled, permit requests with quota_used at most {q_lo}."
                        )
                    } else {
                        format!(
                            "When sandboxed is enabled and sandboxed is disabled, permit requests with quota_used at most {q_hi}."
                        )
                    }
                } else {
                    format!(
                        "Provided quota_used exceeds {q_hi} and quota_used is at most {q_lo}, require mfa enabled."
                    )
                }
            }
        };

        let digest = spec_digest(&cid, &dom, &prose);
        clusters.push(BenchmarkCluster {
            cluster_id: cid,
            split,
            stratum: Stratum::ContradictionNegative,
            domain_context: dom,
            source_prose: prose,
            spec_frame_digest: digest,
            gold: CirProposal::abstain_contradiction(),
            ambiguity_pair: None,
        });
    }

    // -------------------------------------------------------------------------
    // Stratum 5: ambiguous_underspecified (10 clusters — must return Unknown(AmbiguityWitness))
    // -------------------------------------------------------------------------
    for i in 0..10 {
        idx += 1;
        let cid = format!("{}-{:02}", split.as_str(), idx);
        let dom = (*rng.pick(domains)).to_string();
        let r = risk_vals[(i + i / 6) % risk_vals.len()];
        let l = load_vals[(i + 1 + i / 5) % load_vals.len()];
        let q = quota_vals[(i + 2 + i / 8) % quota_vals.len()];
        let role = role_vals[(i + i / 7) % role_vals.len()];

        let (prose, pair) = if i < 5 {
            // Subtype 5a: unparenthesized `A or B and C` scope ambiguity with concrete separating witness!
            match i {
                0 => (
                    format!(
                        "Allow access if mfa is enabled or risk_score is below {r} and load_pct is at most {l}."
                    ),
                    Some((
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![CirAtom::bool_is(VarName::Mfa, true)],
                                vec![
                                    CirAtom::new(VarName::RiskScore, CmpOp::Lt, r),
                                    CirAtom::new(VarName::LoadPct, CmpOp::Le, l),
                                ],
                            ],
                        ),
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Mfa, true),
                                    CirAtom::new(VarName::LoadPct, CmpOp::Le, l),
                                ],
                                vec![
                                    CirAtom::new(VarName::RiskScore, CmpOp::Lt, r),
                                    CirAtom::new(VarName::LoadPct, CmpOp::Le, l),
                                ],
                            ],
                        ),
                    )),
                ),
                1 => (
                    format!(
                        "Permit execution if emergency is active or role_level is at least {role} and quota_used is under {q}."
                    ),
                    Some((
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![CirAtom::bool_is(VarName::Emergency, true)],
                                vec![
                                    CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                                    CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q),
                                ],
                            ],
                        ),
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Emergency, true),
                                    CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q),
                                ],
                                vec![
                                    CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                                    CirAtom::new(VarName::QuotaUsed, CmpOp::Lt, q),
                                ],
                            ],
                        ),
                    )),
                ),
                2 => (
                    format!(
                        "Grant clearance if verified is true and risk_score is at most {r} or role_level is at least {role}."
                    ),
                    Some((
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Verified, true),
                                    CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                                ],
                                vec![CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role)],
                            ],
                        ),
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Verified, true),
                                    CirAtom::new(VarName::RiskScore, CmpOp::Le, r),
                                ],
                                vec![
                                    CirAtom::bool_is(VarName::Verified, true),
                                    CirAtom::new(VarName::RoleLevel, CmpOp::Ge, role),
                                ],
                            ],
                        ),
                    )),
                ),
                3 => (
                    format!(
                        "Admit traffic if sandboxed is true or load_pct is below {l} and mfa is enabled."
                    ),
                    Some((
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![CirAtom::bool_is(VarName::Sandboxed, true)],
                                vec![
                                    CirAtom::new(VarName::LoadPct, CmpOp::Lt, l),
                                    CirAtom::bool_is(VarName::Mfa, true),
                                ],
                            ],
                        ),
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Sandboxed, true),
                                    CirAtom::bool_is(VarName::Mfa, true),
                                ],
                                vec![
                                    CirAtom::new(VarName::LoadPct, CmpOp::Lt, l),
                                    CirAtom::bool_is(VarName::Mfa, true),
                                ],
                            ],
                        ),
                    )),
                ),
                _ => (
                    format!(
                        "Approve the request if mfa is enabled and quota_used is at most {q} or emergency is true."
                    ),
                    Some((
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Mfa, true),
                                    CirAtom::new(VarName::QuotaUsed, CmpOp::Le, q),
                                ],
                                vec![CirAtom::bool_is(VarName::Emergency, true)],
                            ],
                        ),
                        CirProposal::ground(
                            vec![],
                            vec![
                                vec![
                                    CirAtom::bool_is(VarName::Mfa, true),
                                    CirAtom::new(VarName::QuotaUsed, CmpOp::Le, q),
                                ],
                                vec![
                                    CirAtom::bool_is(VarName::Mfa, true),
                                    CirAtom::bool_is(VarName::Emergency, true),
                                ],
                            ],
                        ),
                    )),
                ),
            }
        } else {
            // Subtype 5b: genuinely under-specified / vague numeric predicate without threshold!
            let prose = match i - 5 {
                0 => if !is_confirm {
                    "Approve the request when risk_score is reasonable and the caller has sufficiently high role_level.".to_string()
                } else {
                    "Clear the operation provided risk_score looks acceptable and role_level is senior enough.".to_string()
                },
                1 => if !is_confirm {
                    "Allow the job if load_pct is moderate and mfa is enabled.".to_string()
                } else {
                    "Permit execution when load_pct stays modest while mfa is active.".to_string()
                },
                2 => if !is_confirm {
                    "Grant access whenever quota_used is not too high and verified is true.".to_string()
                } else {
                    "Admit the workload if quota_used remains comfortably low and verified holds.".to_string()
                },
                3 => if !is_confirm {
                    "For verified users, require a safe risk_score and normal load_pct.".to_string()
                } else {
                    "When verified is true, enforce an appropriate risk_score and healthy load_pct.".to_string()
                },
                _ => if !is_confirm {
                    "Allow elevation when role_level is high enough and risk_score is minimal.".to_string()
                } else {
                    "Authorize escalation whenever role_level is adequate and risk_score is very low.".to_string()
                },
            };
            (prose, None)
        };

        let digest = spec_digest(&cid, &dom, &prose);
        clusters.push(BenchmarkCluster {
            cluster_id: cid,
            split,
            stratum: Stratum::AmbiguousUnderspecified,
            domain_context: dom,
            source_prose: prose,
            spec_frame_digest: digest,
            gold: CirProposal::abstain_ambiguous(),
            ambiguity_pair: pair,
        });
    }

    assert_eq!(clusters.len(), 64);
    clusters
}

/// System prompt shared identically across all 5 neural models (zero gold leakage).
pub fn system_prompt() -> &'static str {
    "You are a formal specification translator. Output ONLY a single compact JSON object matching this exact schema:\n\
{\"status\":\"ground\"|\"abstain_contradiction\"|\"abstain_ambiguous\",\"precondition\":[Atom,...],\"rule_dnf\":[[Atom,...],...]}\n\
Each Atom MUST be {\"var\":\"<name>\",\"op\":\"<op>\",\"val\":<int>}.\n\
Variables:\n\
- Integer: role_level (0..5), risk_score (0..100), load_pct (0..100), quota_used (0..100)\n\
- Boolean (op \"==\" with val 1 for true/enabled/active, val 0 for false/disabled/off): mfa, verified, emergency, sandboxed\n\
Operators: \"<\", \"<=\", \">\", \">=\", \"==\", \"!=\".\n\
Semantics: (AND of precondition atoms) => (OR of rule_dnf AND-clauses).\n\
Rules:\n\
1. For unconditional rules (Allow/Permit/Grant/Approve/Reject/Deny/Block without a separate guard), set \"precondition\":[] and put the allowed condition ONLY in \"rule_dnf\". NEVER duplicate rule_dnf into precondition.\n\
2. For conditional rules (\"For X, require Y\" / \"Whenever X, enforce Y\" / \"If X, then Y\"), put guard X in \"precondition\" and obligation Y in \"rule_dnf\".\n\
3. Translate rejection/prohibition rules into the condition under which a request IS ALLOWED (e.g. \"Reject if quota_used >= 50\" -> precondition:[], rule_dnf:[[{\"var\":\"quota_used\",\"op\":\"<\",\"val\":50}]]).\n\
4. Use \"status\":\"abstain_contradiction\" with empty arrays if the rule states an impossible premise or self-contradiction.\n\
5. Use \"status\":\"abstain_ambiguous\" with empty arrays if the rule has vague thresholds without numbers or unparenthesized \"A or B and C\" / \"A and B or C\" precedence ambiguity.\n\
Output compact single-line JSON only. No markdown fences, no commentary."
}

/// User prompt for one public cluster.
pub fn user_prompt(case: &PublicPromptCase) -> String {
    format!(
        "Domain: {}\nRule: {}\nRespond with the exact CirProposal JSON:",
        case.domain_context, case.source_prose
    )
}
