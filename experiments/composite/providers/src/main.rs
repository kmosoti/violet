#[allow(dead_code)]
#[path = "../../../X-16/src/case.rs"]
mod case;
mod ledger;
mod packet;
mod transport;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

const ARCHIVE: &str = "/data/violet/composite-v1/providers";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error(&'static str);

type ProviderResult<T> = Result<T, Error>;

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn read(path: &Path, limit: u64) -> ProviderResult<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(|_| Error("input_unavailable"))?;
    if !file
        .metadata()
        .map_err(|_| Error("input_unavailable"))?
        .is_file()
    {
        return Err(Error("invalid_input_type"));
    }
    let mut data = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| Error("input_unavailable"))?;
    if data.len() as u64 > limit {
        return Err(Error("input_too_large"));
    }
    Ok(data)
}

fn json_bytes(value: &Value) -> Vec<u8> {
    let mut bytes = value.to_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

fn invoke(packet: packet::Packet) -> ProviderResult<Value> {
    let prompt_sha256 = digest(packet.prompt.as_bytes());
    let schema_sha256 = digest(packet.schema.to_string().as_bytes());
    let identity = json!({"id": packet.id, "stage": packet.stage, "input_sha256": packet.input_sha256,
        "prompt_sha256": prompt_sha256, "output_schema_sha256": schema_sha256,
        "provider": "openai-chatgpt-via-codex", "model": packet.model, "effort": packet.effort});
    let ledger = ledger::CaseLedger::open(Path::new(ARCHIVE), &packet.stage, &packet.id)?;
    if let Some(prior) = ledger.existing(&identity)? {
        return Ok(prior);
    }
    let request = transport::Prepared::new(&packet.schema, packet.model, packet.effort)?;
    let mut receipt = ledger.reserve(identity, packet.cap)?;
    let start = Instant::now();
    let response = request.call(&packet.prompt);
    receipt["elapsed_ms"] = json!(start.elapsed().as_millis());
    match response {
        Ok(response) => {
            receipt["thread_id"] = json!(response.id);
            receipt["usage"] = response.usage;
            if packet.validate_result(&response.result) {
                receipt["status"] = json!("completed");
                receipt["result"] = response.result;
            } else {
                receipt["status"] = json!("failed");
                receipt["error"] = json!("result_schema_mismatch");
            }
        }
        Err(Error(code)) => {
            receipt["status"] = json!("failed");
            receipt["error"] = json!(code);
        }
    }
    ledger.complete(&mut receipt)?;
    Ok(receipt)
}

fn one(stage: &str, input: &Path, output: &Path) -> ProviderResult<()> {
    let data = read(input, 96 * 1024)?;
    let value = serde_json::from_slice(&data).map_err(|_| Error("input_invalid_json"))?;
    let packet = packet::Packet::new(stage, value)?;
    ledger::preflight_output(output)?;
    let mut receipt = invoke(packet)?;
    if stage == "review" {
        receipt["file_sha256"] = json!(digest(&data));
    }
    ledger::output(output, &json_bytes(&receipt))
}

fn batch(
    stage: &str,
    input: &Path,
    output: &Path,
    expected: usize,
    arm: &str,
) -> ProviderResult<()> {
    let data = read(input, 1024 * 1024)?;
    let data = std::str::from_utf8(&data).map_err(|_| Error("input_invalid_jsonl"))?;
    let mut ids = std::collections::HashSet::new();
    let mut packets = Vec::new();
    for line in data.lines() {
        let value = serde_json::from_str(line).map_err(|_| Error("input_invalid_jsonl"))?;
        let packet = packet::Packet::new(stage, value)?;
        if !ids.insert(packet.id.clone()) {
            return Err(Error("duplicate_batch_id"));
        }
        packets.push(packet);
    }
    if packets.len() != expected {
        return Err(Error("batch_cardinality_mismatch"));
    }
    ledger::preflight_output(output)?;
    // Provider jobs have separate ephemeral sessions. Run four in flight at most and emit in manifest order.
    let mut rows = Vec::new();
    let mut packets = packets.into_iter();
    loop {
        let group: Vec<_> = packets.by_ref().take(4).collect();
        if group.is_empty() {
            break;
        }
        let receipts = std::thread::scope(|threads| {
            group
                .into_iter()
                .map(|packet| threads.spawn(move || invoke(packet)))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|worker| worker.join().expect("provider call panicked"))
                .collect::<ProviderResult<Vec<_>>>()
        })?;
        for receipt in receipts {
            let pool = match receipt["result"]["mask"].as_str() {
                Some(mask) if receipt["status"] == "completed" => vec![mask],
                _ => Vec::new(),
            };
            rows.extend(json_bytes(
                &json!({"id": receipt["id"], "arm": arm, "pool": pool,
                "elapsed_ms": receipt["elapsed_ms"].as_u64().unwrap_or(0)}),
            ));
        }
    }
    ledger::output(output, &rows)
}

fn run() -> ProviderResult<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let path = |i: usize| PathBuf::from(&args[i]);
    match args.first().and_then(|arg| arg.to_str()) {
        Some("review") if args.len() == 3 => one("review", &path(1), &path(2)),
        Some("luna") if args.len() == 4 => {
            let stage = args[1].to_str().ok_or(Error("invalid_stage"))?;
            if stage == "review" {
                return Err(Error("invalid_stage"));
            }
            one(stage, &path(2), &path(3))
        }
        Some("luna-development-block") if args.len() == 3 => {
            batch("development", &path(1), &path(2), 16, "luna-low")
        }
        _ => Err(Error(
            "usage: runner luna STAGE INPUT OUTPUT | review INPUT OUTPUT | luna-development-block INPUT OUTPUT",
        )),
    }
}

fn main() {
    if let Err(Error(code)) = run() {
        eprintln!("violet provider: {code}");
        std::process::exit(1);
    }
}
