//! Pure-Rust WSP Safetensors + UQFF Integrity Gate (`wsp-audit`) for Study X-45:
//! verifies BF16 `Q8_0` block metrics (`changed_blocks > 0`, `max_block_inflation <= max`,
//! `q8_signal_retention >= min`), distinct `.uqff` artifacts, and rollback parent integrity.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use safetensors::Dtype as StDtype;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sys_metrics::sha256_file;
use crate::wsp::operator::WspReceipt;
use crate::wsp::{
    StReader, compute_q8_tensor_stats, parse_linear_layer_weight, round4, safe_q8_retention,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WspAuditReport {
    pub schema: String,
    pub passed: bool,
    pub reasons: Vec<String>,
    pub base_merged_dir: String,
    pub wsp_merged_dir: String,
    pub base_weights_sha256: String,
    pub wsp_weights_sha256: String,
    pub base_uqff_sha256: String,
    pub wsp_uqff_sha256: String,
    pub total_blocks: usize,
    pub changed_blocks: usize,
    pub inflated_blocks: usize,
    pub max_block_inflation: f64,
    pub q8_signal_retention: f64,
    pub max_inflation_limit: f64,
    pub min_retention_limit: f64,
    pub receipt_valid: bool,
}

fn check_uqff_pair(base_uqff: &Path, wsp_uqff: &Path, reasons: &mut Vec<String>) -> (String, String) {
    let base_sha = match fs::metadata(base_uqff) {
        Ok(m) if m.is_file() && m.len() > 0 => match sha256_file(base_uqff) {
            Ok(s) => s,
            Err(e) => {
                reasons.push(format!("failed hashing base_uqff: {e}"));
                String::new()
            }
        },
        _ => {
            reasons.push(format!("base_uqff missing or empty: {}", base_uqff.display()));
            String::new()
        }
    };
    let wsp_sha = match fs::metadata(wsp_uqff) {
        Ok(m) if m.is_file() && m.len() > 0 => match sha256_file(wsp_uqff) {
            Ok(s) => s,
            Err(e) => {
                reasons.push(format!("failed hashing wsp_uqff: {e}"));
                String::new()
            }
        },
        _ => {
            reasons.push(format!("wsp_uqff missing or empty: {}", wsp_uqff.display()));
            String::new()
        }
    };
    if !base_sha.is_empty() && !wsp_sha.is_empty() && base_sha == wsp_sha {
        reasons.push("base_uqff and wsp_uqff have identical SHA-256 (no effective quantization change)".into());
    }
    (base_sha, wsp_sha)
}

fn check_receipt_and_rollback(
    wsp_dir: &Path,
    base_sha: &str,
    wsp_sha: &str,
    reasons: &mut Vec<String>,
) -> bool {
    let rcpt_path = wsp_dir.join("wsp_receipt.json");
    let raw = match fs::read_to_string(&rcpt_path) {
        Ok(s) => s,
        Err(e) => {
            reasons.push(format!("missing wsp_receipt.json ({}): {e}", rcpt_path.display()));
            return false;
        }
    };
    let rcpt: WspReceipt = match serde_json::from_str(&raw) {
        Ok(r) => r,
        Err(e) => {
            reasons.push(format!("invalid wsp_receipt.json: {e}"));
            return false;
        }
    };
    let mut ok = true;
    if rcpt.out_weights_sha256 != wsp_sha {
        reasons.push(format!(
            "wsp_receipt out_weights_sha256 mismatch: {} != {wsp_sha}",
            rcpt.out_weights_sha256
        ));
        ok = false;
    }
    if rcpt.parent_weights_sha256 != base_sha {
        reasons.push(format!(
            "wsp_receipt parent_weights_sha256 mismatch: {} != {base_sha}",
            rcpt.parent_weights_sha256
        ));
        ok = false;
    }
    let parent_st = Path::new(&rcpt.parent_dir).join("model.safetensors");
    match sha256_file(&parent_st) {
        Ok(s) if s == base_sha => {}
        Ok(s) => {
            reasons.push(format!("rollback parent_dir weights mismatch: {s} != {base_sha}"));
            ok = false;
        }
        Err(e) => {
            reasons.push(format!("rollback parent_dir unreadable ({}): {e}", parent_st.display()));
            ok = false;
        }
    }
    let tr_path = wsp_dir.join("train_receipt.json");
    match fs::read_to_string(&tr_path).map(|s| serde_json::from_str::<Value>(&s)) {
        Ok(Ok(val)) => {
            if let Some(ms) = val.get("merged_weights_sha256").and_then(|v| v.as_str())
                && ms != wsp_sha
            {
                reasons.push(format!("train_receipt merged_weights_sha256 mismatch: {ms} != {wsp_sha}"));
                ok = false;
            }
        }
        _ => {
            reasons.push(format!("missing or invalid train_receipt.json in {}", wsp_dir.display()));
            ok = false;
        }
    }
    ok
}

pub fn run_wsp_audit(
    base_merged_dir: &Path,
    wsp_merged_dir: &Path,
    base_uqff: &Path,
    wsp_uqff: &Path,
    max_inflation: f64,
    min_retention: f64,
    out_json: &Path,
) -> Result<WspAuditReport> {
    let base_st = base_merged_dir.join("model.safetensors");
    let wsp_st = wsp_merged_dir.join("model.safetensors");
    let base_weights_sha256 = sha256_file(&base_st)?;
    let wsp_weights_sha256 = sha256_file(&wsp_st)?;

    let mut base_rdr = StReader::open(&base_st)?;
    let mut wsp_rdr = StReader::open(&wsp_st)?;
    let names = base_rdr.tensor_names();

    let mut reasons = Vec::new();
    let (mut total_blocks, mut changed_blocks, mut inflated_blocks) = (0usize, 0usize, 0usize);
    let (mut max_inf, mut tot_delta_sq, mut tot_q8_dot) = (1.0f64, 0.0f64, 0.0f64);
    let mut non_bf16_linears = 0usize;

    for name in &names {
        if parse_linear_layer_weight(name).is_none() {
            continue;
        }
        let Some(w_info) = wsp_rdr.info(name) else {
            bail!("wsp_merged missing linear tensor `{name}`");
        };
        if w_info.dtype != StDtype::BF16 {
            non_bf16_linears += 1;
        }
        let (b_shape, w_base) = base_rdr.read_f32(name)?;
        let (w_shape, w_wsp) = wsp_rdr.read_f32(name)?;
        if b_shape != w_shape {
            bail!("shape mismatch on `{name}`: {b_shape:?} != {w_shape:?}");
        }
        let stats = compute_q8_tensor_stats(&w_base, &w_wsp)
            .with_context(|| format!("Q8 audit diff on `{name}`"))?;
        total_blocks += stats.total_blocks;
        changed_blocks += stats.changed_blocks;
        inflated_blocks += stats.inflated_blocks;
        max_inf = max_inf.max(stats.max_block_inflation);
        tot_delta_sq += stats.norm_delta_sq;
        tot_q8_dot += stats.q8_dot_delta;
    }

    if total_blocks == 0 {
        reasons.push("no linear weight blocks found".into());
    }
    if non_bf16_linears > 0 {
        reasons.push(format!("{non_bf16_linears} linear weights in wsp_merged are not BF16"));
    }
    if changed_blocks == 0 {
        reasons.push("changed_blocks == 0 (no Q8_0 block modified)".into());
    }
    if max_inf > max_inflation {
        reasons.push(format!(
            "max_block_inflation {max_inf:.4} exceeds limit {max_inflation:.4}"
        ));
    }
    let retention = safe_q8_retention(tot_q8_dot, tot_delta_sq);
    if retention < min_retention {
        reasons.push(format!(
            "q8_signal_retention {retention:.4} below min {min_retention:.4}"
        ));
    }

    let (base_uqff_sha256, wsp_uqff_sha256) = check_uqff_pair(base_uqff, wsp_uqff, &mut reasons);
    let receipt_valid = check_receipt_and_rollback(
        wsp_merged_dir,
        &base_weights_sha256,
        &wsp_weights_sha256,
        &mut reasons,
    );

    let report = WspAuditReport {
        schema: "violet-x45-wsp-audit-v1".into(),
        passed: reasons.is_empty(),
        reasons,
        base_merged_dir: base_merged_dir.display().to_string(),
        wsp_merged_dir: wsp_merged_dir.display().to_string(),
        base_weights_sha256,
        wsp_weights_sha256,
        base_uqff_sha256,
        wsp_uqff_sha256,
        total_blocks,
        changed_blocks,
        inflated_blocks,
        max_block_inflation: round4(max_inf),
        q8_signal_retention: round4(retention),
        max_inflation_limit: max_inflation,
        min_retention_limit: min_retention,
        receipt_valid,
    };

    if let Some(parent) = out_json.parent() && !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out_json, serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(report)
}
