//! Independent readback of frozen Sudoku NCM output and worker receipts.
use serde_json::{Value, json};
use std::{collections::HashSet, env, fs, process::{Command, ExitCode}};

type R<T> = Result<T, String>;
fn read(path: &str) -> R<Vec<u8>> { fs::read(path).map_err(|e| format!("{path}: {e}")) }
fn hash(path: &str) -> R<String> {
    let out = Command::new("sha256sum").arg("--").arg(path).output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err(format!("sha256sum failed: {path}")); }
    let s = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
    Ok(s.split_whitespace().next().ok_or("missing digest")?.to_string())
}
fn artifact(path: &str) -> R<Value> { Ok(json!({"path":path,"sha256":hash(path)?})) }
fn lines(path: &str) -> R<Vec<Value>> {
    let bytes = read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("{path}: {e}"))?;
    text.lines().enumerate().map(|(i,l)| serde_json::from_str(l).map_err(|e| format!("{path}:{}: {e}",i+1))).collect()
}
fn field<'a>(v: &'a Value, name: &str) -> R<&'a str> { v.get(name).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(||format!("missing {name}")) }
fn keys(v: &Value, fields: &[&str]) -> bool { v.as_object().is_some_and(|o| o.len()==fields.len() && fields.iter().all(|k|o.contains_key(*k))) }
fn check(c: bool, message: impl Into<String>) -> R<()> { if c { Ok(()) } else { Err(message.into()) } }
fn main1() -> R<()> {
    let args: Vec<_> = env::args().collect();
    check(args.len()==2, "usage: inference-cpu-verify MANIFEST.json")?;
    let manifest: Value = serde_json::from_slice(&read(&args[1])?).map_err(|e| e.to_string())?;
    let input = field(&manifest,"input")?;
    let receipt_path = field(&manifest,"worker_receipt")?;
    let receipt: Value = serde_json::from_slice(&read(receipt_path)?).map_err(|e| e.to_string())?;
    check(receipt["status"]=="passed" && receipt["worker_exit"]==0 && receipt["service_exit"]==0, "worker receipt did not pass")?;
    let seconds = receipt["elapsed_seconds"].as_f64().filter(|x| x.is_finite() && *x>0.).ok_or("invalid worker elapsed_seconds")?;
    let memory = receipt["memory_peak_bytes"].as_u64().filter(|n| *n>0).ok_or("invalid worker peak")?;
    let revision = field(&receipt,"source_revision")?;
    if let Some(expected)=manifest.get("source_revision").and_then(Value::as_str) { check(expected==revision,"worker revision mismatch")?; }
    check(hash(input)? == "221296200a00e77deaac3c44de8b333b59734b47f87e6b26715876804936d688", "input differs from frozen protocol")?;
    let requests=lines(input)?;
    check(!requests.is_empty(),"empty inputs")?;
    let mut ids=HashSet::new();
    for row in &requests {
        check(keys(row,&["id","case"]),"invalid request shape")?;
        let id=field(row,"id")?;
        check(ids.insert(id.to_string()),format!("duplicate request ID {id}"))?;
        let case=&row["case"];
        let cells=field(case,"cells")?;
        check(keys(case,&["kind","cells"]) && case["kind"]=="sudoku_board" && cells.len()==81 && cells.bytes().all(|b|b.is_ascii_digit()),format!("invalid board {id}"))?;
    }
    let arms=manifest["arms"].as_array().filter(|a|a.len()>=2).ok_or("expected at least two arms")?;
    let mut names=HashSet::new(); let mut baseline: Option<(Vec<Value>,Vec<Value>)>=None; let mut results=Vec::new();
    for arm in arms {
        let name=field(arm,"name")?; check(names.insert(name.to_string()),format!("duplicate arm {name}"))?;
        let pp=field(arm,"predictions")?; let tp=field(arm,"trace")?;
        if baseline.is_none() {
            check(hash(pp)? == "c994e9adfd1443ad216c759bcea39de4f6d5e3b8281b05c95a048b64f1268737", "reference predictions differ from frozen protocol")?;
            check(hash(tp)? == "3c5954db1a526426e3201d6cf2078756e2d8a6c27a83aa04c2b01f305d377fb0", "reference trace differs from frozen protocol")?;
        }
        let predictions=lines(pp)?; let trace=lines(tp)?;
        check(predictions.len()==requests.len() && trace.len()==requests.len(),format!("{name}: row count mismatch"))?;
        for ((req,pred),tr) in requests.iter().zip(&predictions).zip(&trace) {
            let id=field(req,"id")?;
            check(keys(pred,&["id","prediction"]) && pred["id"]==id && tr["id"]==id,format!("{name}: incorrect ID/order for {id}"))?;
            let p=&pred["prediction"]; let decoded=tr["decoded"].as_str().ok_or_else(||format!("{name}: missing decoded text {id}"))?;
            check(keys(p,&["kind","cells"]) && p["kind"]=="sudoku_solution" && p["cells"].as_str()==Some(decoded.replace('|',"").as_str()),format!("{name}: decoded/prediction mismatch {id}"))?;
            for key in ["prefix_ids","raw_ids"] { let a=tr[key].as_array().filter(|a|!a.is_empty()).ok_or_else(||format!("{name}: invalid {key} {id}"))?; check(a.iter().all(|x|x.as_u64().is_some()),format!("{name}: invalid token {id}"))?; }
            check(tr["source_tokens"].as_u64().is_some(),format!("{name}: missing source_tokens {id}"))?;
        }
        let (prediction_diff, prefix_diff, raw_diff, decoded_diff) = if let Some((bp,bt))=&baseline {
            (predictions.iter().zip(bp).filter(|(a,b)|a!=b).count(),trace.iter().zip(bt).filter(|(a,b)|a["prefix_ids"]!=b["prefix_ids"] || a["source_tokens"]!=b["source_tokens"]).count(),trace.iter().zip(bt).filter(|(a,b)|a["raw_ids"]!=b["raw_ids"]).count(),trace.iter().zip(bt).filter(|(a,b)|a["decoded"]!=b["decoded"]).count())
        } else { baseline=Some((predictions.clone(),trace.clone())); (0,0,0,0) };
        results.push(json!({"name":name,"count":requests.len(),"predictions":artifact(pp)?,"trace":artifact(tp)?,"prediction_differences":prediction_diff,"prefix_differences":prefix_diff,"raw_token_differences":raw_diff,"decoded_differences":decoded_diff}));
    }
    let output=json!({"schema":"violet/inference-cpu-independent-readback/v1","manifest":artifact(&args[1])?,"input":artifact(input)?,"worker_receipt":artifact(receipt_path)?,"worker_revision":revision,"worker_elapsed_seconds":seconds,"worker_peak_bytes":memory,"baseline":field(&arms[0],"name")?,"arms":results});
    println!("{}",serde_json::to_string_pretty(&output).map_err(|e|e.to_string())?); Ok(())
}
fn main() -> ExitCode { match main1() { Ok(())=>ExitCode::SUCCESS, Err(e)=>{eprintln!("verification failed: {e}"); ExitCode::FAILURE} } }
