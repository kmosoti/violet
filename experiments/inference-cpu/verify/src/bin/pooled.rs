//! Read back pooled and separate native results against the frozen Sudoku reference.
use serde_json::{Value, json};
use std::{env, fs, path::{Path, PathBuf}, process::{Command, ExitCode}};
type R<T> = Result<T,String>;
fn check(ok:bool, s:impl Into<String>)->R<()> { if ok {Ok(())} else {Err(s.into())} }
fn bytes(p:&Path)->R<Vec<u8>> {fs::read(p).map_err(|e|format!("{}: {e}",p.display()))}
fn hash(p:&Path)->R<String> {let o=Command::new("sha256sum").arg("--").arg(p).output().map_err(|e|e.to_string())?; check(o.status.success(),"hash failed")?; Ok(String::from_utf8(o.stdout).map_err(|e|e.to_string())?.split_whitespace().next().ok_or("missing digest")?.to_string())}
fn js(p:&Path)->R<Value> {serde_json::from_slice(&bytes(p)?).map_err(|e|format!("{}: {e}",p.display()))}
fn rows(p:&Path)->R<Vec<Value>> {let data=bytes(p)?; std::str::from_utf8(&data).map_err(|e|e.to_string())?.lines().map(|s|serde_json::from_str(s).map_err(|e|format!("{}: {e}",p.display()))).collect()}
fn f(p:&Path, rel:&str)->PathBuf {p.join(rel)}
fn native(out:&Path, expected_r:&[Value], expected_p:&[Value], expected_t:&[Value])->R<Value> {
    let p=f(out,"native/predictions.jsonl"); let t=f(out,"native/trace.jsonl"); let cli=f(out,"predictions.jsonl"); let request=f(out,"requests.jsonl");
    check(rows(&request)?==expected_r,format!("{} request mismatch",out.display()))?;
    check(rows(&p)?==expected_p,format!("{} native prediction mismatch",out.display()))?;
    check(rows(&cli)?==expected_p,format!("{} CLI prediction mismatch",out.display()))?;
    check(rows(&t)?==expected_t,format!("{} native trace mismatch",out.display()))?;
    let log=String::from_utf8(bytes(&f(out,"launcher.stdout"))?).map_err(|e|e.to_string())?;
    let starts:Vec<_>=log.lines().filter(|s|s.strip_prefix("adapter-start ").is_some_and(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit()))).collect();
    check(starts.len()==1,format!("{} missing unique adapter start",out.display()))?;
    Ok(json!({"directory":out,"native_predictions_sha256":hash(&p)?,"trace_sha256":hash(&t)?,"cli_predictions_sha256":hash(&cli)?,"requests_sha256":hash(&request)?,"launcher_start":starts[0]}))
}
fn run()->R<()> {
    let a:Vec<_>=env::args().collect(); check(a.len()==5,"usage: pooled POOL_DIR ARCHIVE_DIR CASES WORKER_RECEIPT")?;
    let root=Path::new(&a[1]); let archive=Path::new(&a[2]);
    let cases=Path::new(&a[3]); let worker=Path::new(&a[4]); let receipt=js(worker)?;
    check(receipt["status"]=="passed" && receipt["worker_exit"]==0 && receipt["service_exit"]==0 && receipt["elapsed_seconds"].as_f64().is_some_and(|v|v.is_finite() && v>0.),"worker receipt not passed")?;
    check(hash(cases)?=="221296200a00e77deaac3c44de8b333b59734b47f87e6b26715876804936d688","case digest mismatch")?;
    let pp=f(archive,"predictions.jsonl"); let tt=f(archive,"trace.jsonl");
    check(hash(&pp)?=="c994e9adfd1443ad216c759bcea39de4f6d5e3b8281b05c95a048b64f1268737" && hash(&tt)?=="3c5954db1a526426e3201d6cf2078756e2d8a6c27a83aa04c2b01f305d377fb0","archived reference digest mismatch")?;
    let req=rows(cases)?; let p=rows(&pp)?; let t=rows(&tt)?; check(p.len()==16 && t.len()==16,"reference count")?;
    let book=js(&f(root,"pool.json"))?; check(book["model"]=="sudoku" && book["native_width"]==8 && book["threads"]==4 && book["input_sha256"]=="221296200a00e77deaac3c44de8b333b59734b47f87e6b26715876804936d688","pool protocol mismatch")?;
    let shards=book["shards"].as_array().filter(|x|x.len()==2).ok_or("missing shards")?;
    for (i,shard) in shards.iter().enumerate() {let path=f(root,&format!("shard-{i}.jsonl")); check(shard["sha256"]==hash(&path)? && shard["bytes"].as_u64()==Some(bytes(&path)?.len() as u64) && rows(&path)?.len()==8 && shard["rows"]==8,"shard mismatch")?;}
    let combined=[bytes(&f(root,"shard-0.jsonl"))?,bytes(&f(root,"shard-1.jsonl"))?].concat();
    check(combined==bytes(cases)?,"shards do not reconstruct frozen input")?;
    let blocks=book["blocks"].as_array().filter(|x|x.len()==4).ok_or("missing blocks")?;
    let orders=[["split","pooled"],["split","pooled"],["pooled","split"],["split","pooled"]];
    let mut runs=Vec::new();
    for (i,block) in blocks.iter().enumerate() {
        let dir=f(root,&format!("block-{i}")); let data=block["results"].as_array().filter(|x|x.len()==2).ok_or("missing results")?;
        check(block["block"]==format!("block-{i}") && block["warmup"]==(i==0) && js(&f(&dir,"timings.json"))?==block["results"],"block identity/order mismatch")?;
        for (j,trial) in data.iter().enumerate() {
            let arm=orders[i][j]; check(trial["arm"]==arm,"trial arm/order mismatch")?;
            let wall=trial["wall_ns"].as_u64().filter(|n|*n>0).ok_or("bad wall timing")?;
            let cpu=trial["child_cpu_seconds"].as_f64().filter(|n|n.is_finite()&&*n>=0.).ok_or("bad CPU timing")?;
            let artifacts=trial["artifacts"].as_array().ok_or("missing artifacts")?;
            check(artifacts.len()==if arm=="split" {2} else {1},"wrong process count")?;
            let mut evidence=Vec::new();
            if arm=="split" {for k in 0..2 {let path=f(&dir,&format!("split/{k}")); evidence.push(native(&path,&req[k*8..k*8+8],&p[k*8..k*8+8],&t[k*8..k*8+8])?);}} else {evidence.push(native(&f(&dir,"pooled/both"),&req,&p,&t)?);}
            for (index,e) in evidence.iter().enumerate() {let reported=&artifacts[index];
                check(reported["requests_sha256"]==e["requests_sha256"] && reported["native_predictions_sha256"]==e["native_predictions_sha256"] && reported["trace_sha256"]==e["trace_sha256"] && reported["predictions_sha256"]==e["cli_predictions_sha256"] && reported["launcher"]==e["launcher_start"],"reported artifact mismatch")?;}
            runs.push(json!({"block":i,"warmup":i==0,"arm":arm,"wall_ns":wall,"child_cpu_seconds":cpu,"boards_per_second":16e9/(wall as f64),"artifacts":evidence}));
        }
    }
    let seed=f(root,"seed-check"); let seed_runs=js(&f(&seed,"runs.json"))?;
    check(seed_runs.as_array().is_some_and(|a|a.len()==2 && a[0]["arm"]=="split" && a[1]["arm"]=="pooled"),"missing seed trials")?;
    let mut sp=Vec::new(); let mut st=Vec::new(); let mut sr=Vec::new();
    for k in 0..2 {let d=f(&seed,&format!("split/{k}")); let pred=rows(&f(&d,"native/predictions.jsonl"))?; let trace=rows(&f(&d,"native/trace.jsonl"))?; check(pred.len()==1&&trace.len()==1&&pred[0]["id"]==format!("tinystories-seed-{}",42+k)&&trace[0]["id"]==pred[0]["id"],"seed identity")?; let request=rows(&f(&seed,&format!("seed-{}.jsonl",42+k)))?; native(&d,&request,&pred,&trace)?; sr.extend(request); sp.extend(pred);st.extend(trace);}
    let seed_evidence=native(&f(&seed,"pooled/both"),&sr,&sp,&st)?;
    println!("{}",serde_json::to_string_pretty(&json!({"schema":"violet/inference-cpu-pooled-readback/v1","pool_json_sha256":hash(&f(root,"pool.json"))?,"worker_receipt_sha256":hash(worker)?,"worker_source_revision":receipt["source_revision"],"reference_predictions_sha256":hash(&pp)?,"reference_trace_sha256":hash(&tt)?,"shards":shards,"runs":runs,"seed_pooled":seed_evidence})).map_err(|e|e.to_string())?); Ok(())
}
fn main()->ExitCode {match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("verification failed: {e}");ExitCode::FAILURE}}}
