use super::*;

#[test]
fn phase_zero_requires_one_passed_independent_receipt_per_gate() {
    let root = std::env::temp_dir().join(format!("x50-admission-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mk_pin = |name: &str, value: serde_json::Value| {
        let path = root.join(name);
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        Pin {
            path,
            sha256: sha256_bytes(&bytes),
        }
    };
    let mut phase = PhaseZero {
        schema: "violet-x50-phase0-launch-v1".into(),
        gates: BTreeMap::new(),
        train_shard_sha256: "a".repeat(64),
        custody_receipt_sha256: "b".repeat(64),
        probe_sha256: "c".repeat(64),
    };
    assert!(validate_phase0(&phase).is_err());
    let evidence = mk_pin(
        "sample.json",
        serde_json::json!({"observation":"synthetic test"}),
    );
    for gate in [
        "session_memory",
        "verification_rendering",
        "trajectory_custody",
        "controls_scoring",
    ] {
        let pin = mk_pin(
            gate,
            serde_json::json!({
                "schema":"violet-x50-phase0-gate-v1",
                "gate":gate,
                "passed":true,
                "evidence":[{"path":evidence.path,"sha256":evidence.sha256}],
            }),
        );
        phase.gates.insert(gate.into(), pin);
    }
    validate_phase0(&phase).unwrap();
    fs::write(&evidence.path, b"changed since grading").unwrap();
    assert!(validate_phase0(&phase).is_err());
    fs::remove_dir_all(root).unwrap();
}
