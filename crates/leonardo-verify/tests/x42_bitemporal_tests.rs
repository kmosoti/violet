//! Adversarial verification suite for Study X-42 two-clock `(I_V x I_T)` support & KV engines.
#![forbid(unsafe_code)]

use std::fs;

use leonardo_verify::VerifyError;
use leonardo_verify::bitemporal::benchmark::{CohortSplit, default_authority_policy};
use leonardo_verify::bitemporal::benchmark_dag::verify_12_barrier_and_foundation_parity;
use leonardo_verify::bitemporal::engine::TwoClockStore;
use leonardo_verify::bitemporal::eval::evaluate_split;
use leonardo_verify::bitemporal::kv_journal::BitemporalKvJournal;
use leonardo_verify::bitemporal::types::{
    AdmissionOutcome, DEFAULT_ENCODER_HASH, EpistemicStatus, EventKind, MAX_DURABLE_STATE_BYTES,
    MAX_VISIBLE_READ_BYTES, MemoryEvent, MemoryQuery, QueryKind,
};

#[allow(clippy::too_many_arguments)]
fn ev_fact(id: &str, aid: &str, rel: &str, subj: &str, val: &str, vf: i64, tx: i64, st: EpistemicStatus, auth: &str, enc: &str) -> MemoryEvent {
    MemoryEvent {
        event_id: id.into(),
        tx_time: tx,
        kind: EventKind::AssertFact {
            assertion_id: aid.into(), relation: rel.into(), subject: subj.into(), value: val.into(),
            valid_from: vf, valid_to: None, status: st, authority_key: auth.into(),
            evidence_ref: id.into(), encoder_hash: enc.into(),
        },
    }
}

fn ev_grp(eid: &str, vid: &str, gid: &str, tid: &str, prems: Vec<&str>, vf: i64, tx: i64) -> MemoryEvent {
    MemoryEvent {
        event_id: eid.into(),
        tx_time: tx,
        kind: EventKind::AddSupportGroup {
            version_id: vid.into(), group_id: gid.into(), target_id: tid.into(), rationale: "test".into(),
            premises: prems.into_iter().map(str::to_string).collect(), valid_from: vf, valid_to: None,
            status: EpistemicStatus::Observed, authority_key: "policy_engine".into(),
        },
    }
}

#[test]
fn test_12_and_20_barrier_sql_rust_temporal_parity_and_empty_foundations() {
    let (b12_ok, fnd_ok) = verify_12_barrier_and_foundation_parity().expect("12-barrier parity");
    assert!(b12_ok);
    assert!(fnd_ok);

    let policy = default_authority_policy();
    let mut store = TwoClockStore::open_in_memory().expect("open");
    for root in ["seed20", "lbranch", "rbranch"] {
        store.apply_event(&ev_grp(&format!("e-{root}"), &format!("v-{root}"), &format!("g-{root}"), root, vec![], 1, 1), &policy).unwrap();
    }
    for d in 1..=20usize {
        let prev = if d == 1 { "seed20".into() } else { format!("b20_{}", d - 1) };
        let node = format!("b20_{d}");
        store.apply_event(&ev_grp(&format!("e20l-{d}"), &format!("v20l-{d}"), &format!("g20l-{d}"), &node, vec![&prev, "lbranch"], 1, 1), &policy).unwrap();
        store.apply_event(&ev_grp(&format!("e20r-{d}"), &format!("v20r-{d}"), &format!("g20r-{d}"), &node, vec![&prev, "rbranch"], 1, 1), &policy).unwrap();
    }
    store.apply_event(&MemoryEvent {
        event_id: "w-seed20".into(), tx_time: 10,
        kind: EventKind::WithdrawNode {
            version_id: "vw-seed20".into(), node_id: "seed20".into(), reason: "revoked".into(),
            valid_from: 5, valid_to: None, authority_key: "auditor".into(),
        },
    }, &policy).unwrap();

    for (v, t, expected) in [(3, 5, true), (7, 8, true), (7, 12, false)] {
        let rust = store.live_ids_as_of(v, t).expect("rust closure");
        let sql = store.sql_live_ids_as_of(v, t).expect("sql closure");
        assert_eq!(rust, sql);
        assert_eq!(rust.contains("b20_20"), expected);
    }
}

#[test]
fn test_support_cycle_rejected_explicitly() {
    let policy = default_authority_policy();
    let mut store = TwoClockStore::open_in_memory().unwrap();
    store.apply_event(&ev_grp("e1", "v1", "g1", "cyc_a", vec!["cyc_b"], 1, 1), &policy).unwrap();
    store.apply_event(&ev_grp("e2", "v2", "g2", "cyc_b", vec!["cyc_a"], 1, 1), &policy).unwrap();
    let err = store.live_ids_as_of(2, 2).expect_err("must reject cyclic support");
    assert!(matches!(err, VerifyError::Violation(_)));
}

#[test]
fn test_backdated_no_future_leak_restart_duplicate_recompute_and_drift() {
    let policy = default_authority_policy();
    let db_path = std::env::temp_dir().join("x42_test_restart_parity.sqlite3");
    let _ = fs::remove_file(&db_path);

    let events = vec![
        ev_fact("e1", "a1", "door_state", "vault", "locked", 1, 2, EpistemicStatus::Observed, "badge_reader", DEFAULT_ENCODER_HASH),
        ev_grp("e1g", "vg1", "ga1", "a1", vec![], 1, 2),
        ev_fact("e_img", "a_img", "door_state", "vault", "unlocked_hyp", 1, 4, EpistemicStatus::Imagined, "badge_reader", DEFAULT_ENCODER_HASH),
        ev_fact("e_rum", "a_rum", "door_state", "vault", "compromised", 1, 5, EpistemicStatus::Observed, "untrusted_peer", DEFAULT_ENCODER_HASH),
        MemoryEvent {
            event_id: "e_corr".into(), tx_time: 10,
            kind: EventKind::CorrectFact {
                target_assertion_id: "a1".into(), new_version_id: "a1_v2".into(),
                relation: "door_state".into(), subject: "vault".into(), value: "maintenance".into(),
                valid_from: 1, valid_to: Some(8), status: EpistemicStatus::Observed,
                authority_key: "auditor".into(), evidence_ref: "c10".into(), encoder_hash: "enc-rotated-v9".into(),
            },
        },
    ];

    let mut store = TwoClockStore::open(&db_path).unwrap();
    let mut kv = BitemporalKvJournal::new();
    for ev in &events {
        store.apply_event(ev, &policy).unwrap();
        kv.apply_event(ev, &policy).unwrap();
    }
    assert_eq!(store.quarantine_count().unwrap(), 2);
    assert_eq!(kv.quarantine_count(), 2);
    assert_eq!(store.apply_event(&events[0], &policy).unwrap(), AdmissionOutcome::DuplicateIgnored);

    let snap = store.snapshot().unwrap();
    assert_eq!(TwoClockStore::recompute_from_log(&events, &policy).unwrap().snapshot().unwrap(), snap);
    drop(store);
    let reopened = TwoClockStore::open(&db_path).unwrap();
    assert_eq!(reopened.snapshot().unwrap(), snap);

    let q_before = MemoryQuery { kind: QueryKind::AsOfValue, relation: "door_state".into(), subject: "vault".into(), target_id: None, as_of_v: 3, as_of_t: 8, include_imagined: false, question_date: Some(8) };
    let q_after = MemoryQuery { as_of_t: 12, question_date: Some(12), ..q_before.clone() };
    assert_eq!(reopened.query(&q_before).unwrap().value.as_deref(), Some("locked"));
    assert_eq!(kv.query(&q_before).unwrap().value.as_deref(), Some("locked"));
    assert_eq!(reopened.query(&q_after).unwrap().value.as_deref(), Some("maintenance"));
    assert_eq!(kv.query(&q_after).unwrap().value.as_deref(), Some("maintenance"));

    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_file(db_path.with_extension("sqlite3-wal"));
    let _ = fs::remove_file(db_path.with_extension("sqlite3-shm"));
}

#[test]
fn test_budget_cap_abstains_cleanly_and_dev_cohort_passes() {
    let policy = default_authority_policy();
    let huge = "X".repeat(MAX_VISIBLE_READ_BYTES + 256);
    let mut store = TwoClockStore::open_in_memory().unwrap();
    store.apply_event(&ev_fact("eh", "ah", "blob", "k", &huge, 1, 1, EpistemicStatus::Observed, "auditor", DEFAULT_ENCODER_HASH), &policy).unwrap();
    store.apply_event(&ev_grp("ehg", "vhg", "ghg", "ah", vec![], 1, 1), &policy).unwrap();
    let ans = store.query(&MemoryQuery { kind: QueryKind::CurrentValue, relation: "blob".into(), subject: "k".into(), target_id: None, as_of_v: 2, as_of_t: 2, include_imagined: false, question_date: Some(2) }).unwrap();
    assert!(ans.abstained);
    assert!(ans.value.is_none());
    assert!(ans.visible_read_bytes > MAX_VISIBLE_READ_BYTES);

    let tmp_dir = std::env::temp_dir().join("x42_dev_unit_eval");
    let report = evaluate_split(CohortSplit::Dev, &tmp_dir).expect("dev eval");
    let _ = fs::remove_dir_all(&tmp_dir);
    assert!(report.barrier12_sql_parity_ok);
    assert!(report.empty_vs_zero_group_parity_ok);
    for ep in &report.endpoints {
        assert_eq!(ep.parity_failures, 0);
        assert_eq!(ep.budget_violations, 0);
        assert!(ep.graph_max_read_bytes <= MAX_VISIBLE_READ_BYTES);
        assert!(ep.graph_max_durable_bytes <= MAX_DURABLE_STATE_BYTES);
        assert_eq!(ep.graph_control_correct, ep.control_n);
    }
}
