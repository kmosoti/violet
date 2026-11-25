//! Pure-Rust knowledge-base epistemic audit & counterfactual ablation runner (`xtask kb-audit`).

mod exp_abd;
mod exp_e;
mod exp_f;
mod intents;
mod render;
mod report;
mod retrieval;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use leonardo_verify::kb_ablation::{
    EdgeSpec, ReviewInputs, SupportGroupSpec, compute_kb_closure, evaluate_support_and_review,
};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

use crate::boundaries;
use exp_abd::{BaselineSnapshot, run_experiment_a, run_experiment_b, run_experiment_d};
use exp_e::run_experiment_e;
use exp_f::run_experiment_f;
use intents::{BASELINE_DB_SHA256, INTENTS};
use render::render_markdown;
use report::{AuditGates, AuditReport};
use retrieval::run_experiment_c;

pub fn run(
    db: &Path,
    baseline_db: &Path,
    md_out: &Path,
    json_out: &Path,
    check: bool,
) -> Result<(), String> {
    let root = boundaries::repo_root()?;
    let db_path = resolve(&root, db);
    let base_path = resolve(&root, baseline_db);
    let md_path = resolve(&root, md_out);
    let json_path = resolve(&root, json_out);

    let base_bytes = fs::read(&base_path).map_err(|e| format!("read {}: {e}", base_path.display()))?;
    let baseline_db_sha256 = format!("{:x}", Sha256::new_with_prefix(&base_bytes).finalize());
    if baseline_db_sha256 != BASELINE_DB_SHA256 {
        return Err(format!(
            "baseline DB SHA-256 mismatch at {}: got {baseline_db_sha256}, expected {BASELINE_DB_SHA256}",
            base_path.display()
        ));
    }

    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(&db_path, flags).map_err(|e| format!("open {}: {e}", db_path.display()))?;
    let base_uri = format!("file:{}?mode=ro&immutable=1", base_path.display());
    let base_flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let base_conn = Connection::open_with_flags(&base_uri, base_flags).map_err(|e| format!("open {}: {e}", base_path.display()))?;

    let sqlite_version: String = conn.query_row("SELECT sqlite_version()", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let review_date: String = conn.query_row("SELECT value FROM metadata WHERE key = 'review_date'", [], |r| r.get(0)).unwrap_or_else(|_| "unknown".into());
    let inputs_sha256 = compute_inputs_sha256(&conn)?;
    let code_sha256 = compute_code_sha256(&root)?;
    let judgments_json = serde_json::to_vec(INTENTS).map_err(|e| e.to_string())?;
    let judgments_sha256 = format!("{:x}", Sha256::new_with_prefix(&judgments_json).finalize());

    let baseline = load_baseline_snapshot(&base_conn)?;
    attach_baseline_live_ids(&base_conn, &baseline)?;
    let record_kinds = load_map(&conn, "SELECT id, kind FROM records")?;
    let revoked = load_set(&conn, "SELECT id FROM revoked_records")?;
    let edges = load_edges(&conn)?;
    let groups = load_groups(&conn, "effective_support_groups")?;
    let curated_derived = load_set(&conn, "SELECT record_id FROM curated_derived_records")?;
    let rust_collapsed = compute_kb_closure(&revoked, &groups, &edges, &curated_derived);
    let sql_collapsed = load_set(&conn, "SELECT id FROM collapsed_records")?;
    let curr_decisions = load_set(&conn, "SELECT id FROM current_decisions")?;

    let exp_a = run_experiment_a(&base_conn, &conn, &db_path, &baseline, &record_kinds, &sql_collapsed, &groups, &edges, &curated_derived)?;
    let exp_b = run_experiment_b(&conn, &baseline, &sql_collapsed)?;
    let exp_c = run_experiment_c(&base_conn, &conn)?;
    let exp_d = run_experiment_d(&base_conn, &conn)?;
    let exp_e = run_experiment_e(&base_conn, &conn, &record_kinds, &revoked, &sql_collapsed, &groups, &edges, &curated_derived, &curr_decisions)?;
    let exp_f = run_experiment_f(&conn, &db_path)?;

    let stale_analyses = load_set(&conn, "SELECT analysis_id FROM effective_analyses WHERE canonical_status = 'stale'")?;
    let active_contradictions = load_contradictions(&conn, &sql_collapsed)?;
    let (_, rev_rows) = evaluate_support_and_review(&ReviewInputs {
        record_kinds: &record_kinds,
        revoked: &revoked,
        groups: &groups,
        collapsed: &sql_collapsed,
        stale_analyses: &stale_analyses,
        active_contradictions: &active_contradictions,
    });

    let gates = evaluate_gates(&conn, &edges, &rust_collapsed, &sql_collapsed, &rev_rows, &exp_a, &exp_b, &exp_c, &exp_d, &exp_e, &exp_f)?;
    let report = AuditReport {
        schema: "violet/x40-kb-ablation-audit/v2".into(),
        review_date,
        sqlite_version,
        baseline_db_sha256,
        inputs_sha256,
        code_sha256,
        judgments_sha256,
        gates,
        experiment_a: exp_a,
        experiment_b: exp_b,
        experiment_c: exp_c,
        experiment_d: exp_d,
        experiment_e: exp_e,
        experiment_f: exp_f,
    };
    let json_text = serde_json::to_string_pretty(&report).map_err(|e| format!("serialize audit: {e}"))? + "\n";
    let md_text = render_markdown(&report);

    if check {
        verify_bytes(&json_path, &json_text)?;
        verify_bytes(&md_path, &md_text)?;
        if !report.gates.all_passed {
            return Err(format!("kb-audit --check failed gates: {:?}", report.gates));
        }
        println!("kb-audit: ALL GATES PASSED (100% deterministic match)");
        return Ok(());
    }
    atomic_write(&json_path, json_text.as_bytes())?;
    atomic_write(&md_path, md_text.as_bytes())?;
    if !report.gates.all_passed {
        return Err(format!("kb-audit wrote report but FAILED gates: {:?}", report.gates));
    }
    println!("kb-audit: ALL GATES PASSED -> {}, {}", md_path.display(), json_path.display());
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn evaluate_gates(
    conn: &Connection,
    edges: &[EdgeSpec],
    rust_col: &BTreeSet<String>,
    sql_col: &BTreeSet<String>,
    rev_rows: &[leonardo_verify::kb_ablation::ReviewCandidate],
    exp_a: &report::ExperimentAReport,
    exp_b: &report::ExperimentBReport,
    exp_c: &report::ExperimentCReport,
    exp_d: &report::ExperimentDReport,
    exp_e: &report::ExperimentEReport,
    exp_f: &report::ExperimentFReport,
) -> Result<AuditGates, String> {
    let unbacked_an = query_usize(conn, "SELECT count(*) FROM analyses a WHERE a.analysis_id NOT IN (SELECT id FROM collapsed_records) AND NOT EXISTS (SELECT 1 FROM effective_support_groups g WHERE g.record_id = a.analysis_id)")?;
    let unbacked_dec = query_usize(conn, "SELECT count(*) FROM current_decisions d WHERE NOT EXISTS (SELECT 1 FROM effective_support_groups g WHERE g.record_id = d.id)")?;
    let unbacked_cl = query_usize(conn, "SELECT count(*) FROM claims c WHERE c.id NOT IN (SELECT id FROM collapsed_records) AND NOT EXISTS (SELECT 1 FROM effective_support_groups g WHERE g.record_id = c.id)")?;
    let orphan_src = query_usize(conn, "SELECT count(*) FROM sources s WHERE s.url IS NOT NULL AND s.url NOT LIKE 'https://%' AND NOT EXISTS (SELECT 1 FROM edges e WHERE e.source = s.id OR e.target = s.id) AND NOT EXISTS (SELECT 1 FROM citations c WHERE c.record_id = s.id OR c.source_id = s.id) AND NOT EXISTS (SELECT 1 FROM finding_subjects fs WHERE fs.subject_id = s.id) AND NOT EXISTS (SELECT 1 FROM epistemic_lineage l WHERE l.source_id = s.id OR l.target_id = s.id) AND NOT EXISTS (SELECT 1 FROM support_group_members m WHERE m.premise_id = s.id)")?;
    let dangling = edges.iter().filter(|e| !sql_col.contains(&e.edge_id) && (sql_col.contains(&e.source) || sql_col.contains(&e.target))).count();
    let exact_ok = exp_b.withdrawn_with_successor_nav == exp_b.total_withdrawn_checked
        && exp_b.withdrawn_returned_active == 0
        && exp_b.historical_rank1_hits == exp_b.original_id_count
        && exp_b.active_live_rank1_hits == exp_b.live_original_count
        && exp_b.sentinels.iter().all(|s| s.mentioning_distinguished);
    let overlays_ok = exp_d.historical_c002_preserved
        && exp_d.an_x17_control_arm == "sparse_16_probe"
        && exp_d.an_x30_control_arm == "fixed_pixel_geometry"
        && exp_d.an_x21_parity_free_of_2116
        && exp_d.an_x28_null_rendered_na
        && exp_d.an_x04_ci_cleared_na
        && exp_d.c002_confirmed_live_hits == 0;
    let exp_e_ok = exp_e.kahn_oracle_agreement_all_cuts
        && exp_e.monotonicity_verified
        && exp_e.idempotence_verified
        && exp_e.provenance_completeness.baseline_attempts_match
        && exp_e.provenance_completeness.baseline_cells_match
        && exp_e.study_ablations.iter().all(|r| r.lineage_records_intact)
        && exp_e.shard_ablations.iter().all(|r| r.lineage_records_intact)
        && exp_e.epoch_ablations.iter().all(|r| r.lineage_records_intact);

    let mut g = AuditGates {
        sql_rust_closure_parity: sql_col == rust_col,
        cli_atlas_sql_parity: exp_a.sql_rust_atlas_cli_parity && exp_f.direct_write_test04_cli_atlas_parity && exp_a.fts_count_matches_records,
        zero_live_edges_collapsed_endpoints: dangling == 0,
        zero_unbacked_live_analyses: unbacked_an == 0,
        zero_unbacked_current_decisions: unbacked_dec == 0,
        zero_unbacked_live_claims: unbacked_cl == 0,
        zero_orphan_sources: orphan_src == 0,
        zero_unresolved_needs_review: rev_rows.is_empty(),
        x32_diamond_bug_repaired: exp_e.x32_survives_f169 && exp_e.x32_survives_f173 && exp_e.x32_survives_both_findings && exp_e.x32_collapses_on_v_x32_results,
        fts_over_200_suppressed_passes: exp_d.synthetic_250_suppressed_live_found && exp_d.synthetic_250_suppressed_count == 250 && exp_d.query_4096_mib_live_obsolete_hits == 0 && exp_d.query_no_impl_live_obsolete_hits == 0,
        active_overlays_consistent: overlays_ok,
        all_54_prerequisites_topological: exp_f.backward_prerequisites_in_order == 0 && exp_f.prerequisites_total == 54 && exp_f.study_plan_rows == 41,
        exact_id_and_successor_gate: exact_ok,
        exp_e_oracle_and_provenance_ok: exp_e_ok,
        sql_direct_write_cycles_rejected: exp_f.sql_support_cycle_rejected && exp_f.sql_lineage_cycle_rejected && exp_f.sql_sup_sg_update_cycle_rejected && exp_f.sql_deferred_fk_cycle_rejected,
        sql_newline_ids_rejected: exp_f.sql_newline_id_rejected,
        sql_cascade_over_4096_passes: exp_f.sql_rust_barrier_64_match && exp_f.shuffled_insertion_match && exp_f.sql_cascade_4200_over_4096_match && exp_f.bounded_proof_count == 7 && exp_f.obsidian_false_wikilinks == 0,
        direct_write_f168_rollback_ok: exp_f.direct_write_f168_rollback_ok,
        retrieval_gate_passed: exp_c.gate_passed,
        all_passed: false,
    };
    g.all_passed = g.sql_rust_closure_parity && g.cli_atlas_sql_parity && g.zero_live_edges_collapsed_endpoints
        && g.zero_unbacked_live_analyses && g.zero_unbacked_current_decisions && g.zero_unbacked_live_claims
        && g.zero_orphan_sources && g.zero_unresolved_needs_review && g.x32_diamond_bug_repaired
        && g.fts_over_200_suppressed_passes && g.active_overlays_consistent && g.all_54_prerequisites_topological
        && g.exact_id_and_successor_gate && g.exp_e_oracle_and_provenance_ok
        && g.sql_direct_write_cycles_rejected && g.sql_newline_ids_rejected
        && g.sql_cascade_over_4096_passes && g.direct_write_f168_rollback_ok && g.retrieval_gate_passed;
    Ok(g)
}

fn attach_baseline_live_ids(base_conn: &Connection, baseline: &BaselineSnapshot) -> Result<(), String> {
    let base_compat = compute_kb_closure(&baseline.revoked, &baseline.groups, &[], &BTreeSet::new());
    base_conn
        .execute_batch("ATTACH DATABASE ':memory:' AS mem; CREATE TABLE mem.live_ids(id TEXT PRIMARY KEY);")
        .map_err(|e| format!("attach mem.live_ids: {e}"))?;
    let mut stmt = base_conn
        .prepare("INSERT INTO mem.live_ids(id) VALUES (?)")
        .map_err(|e| e.to_string())?;
    for id in &baseline.records {
        if !base_compat.contains(id) {
            stmt.execute([id]).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn load_baseline_snapshot(base_conn: &Connection) -> Result<BaselineSnapshot, String> {
    Ok(BaselineSnapshot {
        records: load_set(base_conn, "SELECT id FROM records")?,
        record_kinds: load_map(base_conn, "SELECT id, kind FROM records")?,
        revoked: load_set(base_conn, "SELECT id FROM revoked_records")?,
        groups: load_groups(base_conn, "support_groups")?,
        edges: load_edges(base_conn)?,
    })
}

fn compute_inputs_sha256(conn: &Connection) -> Result<String, String> {
    let mut h = Sha256::new();
    let mut stmt = conn.prepare("SELECT path, sha256 FROM files WHERE path NOT LIKE 'experiments/X-40/kb-ablation-audit.%' ORDER BY path").map_err(|e| e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        h.update(r.get::<_, String>(0).map_err(|e| e.to_string())?.as_bytes());
        h.update(b"\t");
        h.update(r.get::<_, String>(1).map_err(|e| e.to_string())?.as_bytes());
        h.update(b"\n");
    }
    Ok(format!("{:x}", h.finalize()))
}

fn compute_code_sha256(root: &Path) -> Result<String, String> {
    let mut h = Sha256::new();
    for rel in [
        "knowledge/schema.sql", "knowledge/build.py", "knowledge/snapshot.py", "workflow/kb",
        "crates/leonardo-verify/src/kb_ablation.rs", "xtask/src/atlas/kb_data.rs", "xtask/src/kb_audit/mod.rs",
        "xtask/src/kb_audit/intents.rs", "xtask/src/kb_audit/retrieval.rs", "xtask/src/kb_audit/exp_abd.rs",
        "xtask/src/kb_audit/exp_e.rs", "xtask/src/kb_audit/exp_f.rs", "xtask/src/kb_audit/report.rs", "xtask/src/kb_audit/render.rs",
    ] {
        h.update(rel.as_bytes());
        h.update(b"\0");
        h.update(&fs::read(root.join(rel)).map_err(|e| e.to_string())?);
    }
    Ok(format!("{:x}", h.finalize()))
}

fn resolve(root: &Path, p: &Path) -> std::path::PathBuf { if p.is_absolute() { p.to_path_buf() } else { root.join(p) } }
fn query_usize(conn: &Connection, sql: &str) -> Result<usize, String> { conn.query_row(sql, [], |r| r.get::<_, i64>(0)).map(|v| v as usize).map_err(|e| e.to_string()) }
fn load_set(conn: &Connection, sql: &str) -> Result<BTreeSet<String>, String> { conn.prepare(sql).map_err(|e| e.to_string())?.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<BTreeSet<_>, _>>().map_err(|e| e.to_string()) }
fn load_map(conn: &Connection, sql: &str) -> Result<BTreeMap<String, String>, String> { conn.prepare(sql).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.collect::<Result<BTreeMap<_, _>, _>>().map_err(|e| e.to_string()) }
fn load_edges(conn: &Connection) -> Result<Vec<EdgeSpec>, String> { conn.prepare("SELECT id, source, target FROM edges ORDER BY id").map_err(|e| e.to_string())?.query_map([], |r| Ok(EdgeSpec { edge_id: r.get(0)?, source: r.get(1)?, target: r.get(2)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string()) }
fn load_groups(conn: &Connection, table: &str) -> Result<Vec<SupportGroupSpec>, String> {
    let sql = format!("SELECT group_id, record_id, COALESCE(rationale,'') FROM {table} ORDER BY record_id, group_id");
    let raw = conn.prepare(&sql).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mems = conn.prepare("SELECT group_id, premise_id FROM support_group_members ORDER BY group_id, premise_id").map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (g, p) in mems { map.entry(g).or_default().push(p); }
    Ok(raw.into_iter().map(|(gid, rid, rat)| SupportGroupSpec { premises: map.remove(&gid).unwrap_or_default(), group_id: gid, record_id: rid, rationale: rat }).collect())
}
fn load_contradictions(conn: &Connection, collapsed: &BTreeSet<String>) -> Result<BTreeMap<String, Vec<String>>, String> {
    let rows = conn.prepare("SELECT edge_id, target_id, reason FROM epistemic_lineage WHERE relation = 'contradicts' AND target_disposition = 'scoped_only' ORDER BY seq_order").map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (e, t, r) in rows { if !collapsed.contains(&e) { map.entry(t).or_default().push(r); } }
    Ok(map)
}
fn verify_bytes(path: &Path, expected: &str) -> Result<(), String> { if fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))? != expected { return Err(format!("kb-audit --check: {} differs from freshly rendered output", path.display())); } Ok(()) }
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> { if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; } let tmp = path.with_extension("tmp"); fs::write(&tmp, bytes).map_err(|e| e.to_string())?; fs::rename(&tmp, path).map_err(|e| e.to_string()) }
