//! Study X-46 CLI handlers (`VerifyBench48`, `HarvestBarbExperiences`, `PartitionBarbLease`, `ExportX46Eval`).
#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Result;

use leonardo_lexical::x46_barb::{
    LeasePartitionPolicy, X46EvalExportConfig, audit_bench48_zero_overlap, export_x46_eval,
    harvest_barb_experiences, partition_barb_train_lease_jsonl, verify_bench48_gold_offline,
};

pub fn cmd_verify_bench48(timeout_ms: u64) -> Result<()> {
    let overlap = audit_bench48_zero_overlap()?;
    let gold = verify_bench48_gold_offline(timeout_ms)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "overlap": overlap,
            "gold": gold,
        }))?
    );
    Ok(())
}

pub fn cmd_harvest_barb_experiences(
    data_root: PathBuf,
    out_dir: PathBuf,
    require_disk: bool,
) -> Result<()> {
    let manifest = harvest_barb_experiences(Some(data_root.as_path()), &out_dir, require_disk)?;
    println!("{}", serde_json::to_string_pretty(&manifest)?);
    Ok(())
}

pub fn cmd_partition_barb_lease(
    input_jsonl: PathBuf,
    out_path: PathBuf,
    allow_empty_strata: bool,
) -> Result<()> {
    let policy = LeasePartitionPolicy {
        allow_empty_strata,
        ..LeasePartitionPolicy::default()
    };
    let lease = partition_barb_train_lease_jsonl(&input_jsonl, &out_path, &policy)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": lease.schema,
            "total_records": lease.total_records,
            "total_components": lease.total_components,
            "strata": lease.strata,
            "disjointness_audit": lease.disjointness_audit,
            "overlap_audit": lease.overlap_audit,
            "out": out_path.display().to_string(),
        }))?
    );
    Ok(())
}

pub fn cmd_export_x46_eval(out_dir: PathBuf, skip_rustc_gold: bool) -> Result<()> {
    let cfg = X46EvalExportConfig {
        verify_bench48_gold: !skip_rustc_gold,
        ..X46EvalExportConfig::default()
    };
    let manifest = export_x46_eval(&out_dir, &cfg)?;
    println!("{}", serde_json::to_string_pretty(&manifest)?);
    Ok(())
}
