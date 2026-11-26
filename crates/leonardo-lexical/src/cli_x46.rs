//! Study X-46 CLI handlers (`VerifyBench48`, `HarvestBarbExperiences`).
#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Result;

use leonardo_lexical::x46_barb::{
    audit_bench48_zero_overlap, harvest_barb_experiences, verify_bench48_gold_offline,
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
