//! Independent aggregate-only replay of private Rust repair rows.
use serde_json::Value;
use std::{env, fs, process};
use violet_campaign_verification::{domain, evaluate};
mod graph_check;

fn verify(path: &str) -> Result<(), String> {
    let data = fs::read_to_string(path).map_err(|_| "cannot read input")?;
    let rows: Vec<Value> = match serde_json::from_str::<Vec<Value>>(&data) {
        Ok(rows) => rows,
        Err(_) => data.lines().map(|line| serde_json::from_str(line).map_err(|_| "invalid JSONL".to_string())).collect::<Result<_,_>>()?,
    };
    let mut bad = 0usize;
    let mut ambiguous = 0usize;
    let mut assignments = 0usize;
    for row in &rows {
        if check_row(row).map(|(a, n)| { ambiguous += usize::from(a); assignments += n; }).is_err() { bad += 1; }
    }
    println!("{{\"rows\":{},\"assignments\":{},\"ambiguous_rows\":{},\"invalid_rows\":{}}}", rows.len(), assignments, ambiguous, bad);
    if bad != 0 { return Err("repair verification failed".into()); }
    Ok(())
}
fn check_row(row: &Value) -> Result<(bool, usize), String> {
    let case = row.get("case").ok_or("missing case")?;
    let n = case.get("choices").and_then(Value::as_array).ok_or("missing choices")?.len();
    if !(3..=6).contains(&n) { return Err("invalid slot count".into()); }
    let expected: Vec<i32> = row.get("expected").and_then(Value::as_array).ok_or("missing expected")?.iter()
        .map(|v| v.as_i64().and_then(|i| i32::try_from(i).ok()).ok_or("bad expected"))
        .collect::<Result<_, _>>()?;
    if expected.len() != 81 { return Err("bad domain length".into()); }
    let mut computed = Vec::new();
    for i in 0..(1usize << n) {
        let bits = format!("{i:0n$b}");
        if domain(case, &bits)? == expected { computed.push(bits); }
    }
    let supplied: Vec<&str> = row.get("valid_bits").and_then(Value::as_array).ok_or("missing valid bits")?.iter()
        .map(|v| v.as_str().ok_or("bad valid bits")) .collect::<Result<_, _>>()?;
    let computed_refs: Vec<&str> = computed.iter().map(String::as_str).collect();
    if computed_refs != supplied || computed.is_empty() { return Err("valid mask mismatch".into()); }
    let original = row.get("original_bits").and_then(Value::as_str).ok_or("missing original bits")?;
    if !computed_refs.contains(&original) { return Err("original not valid".into()); }
    let examples = case.get("public_examples").and_then(Value::as_array).ok_or("missing examples")?;
    if examples.len() != 4 { return Err("bad examples".into()); }
    for e in examples {
        let x = e.get("x").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()).ok_or("bad x")?;
        let y = e.get("y").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()).ok_or("bad y")?;
        let val = e.get("value").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()).ok_or("bad value")?;
        if !(-4..=4).contains(&x) || !(-4..=4).contains(&y) || evaluate(case, original, x, y)? != val { return Err("public example mismatch".into()); }
    }
    Ok((computed.len() > 1, 1usize << n))
}
fn main() {
    let args: Vec<String> = env::args().collect();
    let outcome = if args.len() == 3 && args[1] == "repair" { verify(&args[2]) }
        else if args.len() == 6 && args[1] == "graph" { graph_check::run(&args[2],&args[3],&args[4],&args[5]) }
        else { eprintln!("usage: verifier repair PRIVATE_JSON_ARRAY | graph TRAIN_PLAN TRAIN_PUBLIC DEV_PLAN DEV_PUBLIC"); process::exit(2); };
    if let Err(e) = outcome { eprintln!("{e}"); process::exit(1); }
}
