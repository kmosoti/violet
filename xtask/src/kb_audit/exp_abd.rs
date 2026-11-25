//! Experiments A (9-stage ladder + ID-set parity), B (exact-ID + successors), & D (unconfounded 2x2).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use leonardo_verify::kb_ablation::{EdgeSpec, SupportGroupSpec, compute_kb_closure};
use rusqlite::Connection;

use crate::atlas::kb_data::load_kb_from_conn;

use super::intents::{EXPECTED_SUCCESSORS, INTENTS, SECTION1_WITHDRAWALS};
use super::report::{
    ExperimentAReport, ExperimentBReport, ExperimentDReport, FactorialCellRow,
    SentinelCheckRow, StratumCountRow, StructuralStageRow,
};
use super::retrieval::{format_fts_query, quote_fts_token, query_fts, score_hits};

pub struct BaselineSnapshot {
    pub records: BTreeSet<String>,
    pub record_kinds: BTreeMap<String, String>,
    pub revoked: BTreeSet<String>,
    pub groups: Vec<SupportGroupSpec>,
    pub edges: Vec<EdgeSpec>,
}

fn bounded_baseline_compat(rev: &BTreeSet<String>, groups: &[SupportGroupSpec]) -> BTreeSet<String> {
    let mut by_rec: BTreeMap<&str, Vec<&SupportGroupSpec>> = BTreeMap::new();
    for g in groups {
        by_rec.entry(g.record_id.as_str()).or_default().push(g);
    }
    let mut col = rev.clone();
    for _ in 0..8 {
        let mut changed = true;
        while changed {
            changed = false;
            for (&rid, gs) in &by_rec {
                if !col.contains(rid) && gs.len() == 1 && gs[0].premises.iter().any(|p| col.contains(p)) {
                    col.insert(rid.to_string());
                    changed = true;
                }
            }
        }
        for (&rid, gs) in &by_rec {
            if !col.contains(rid) && gs.iter().all(|g| g.premises.iter().any(|p| col.contains(p))) {
                col.insert(rid.to_string());
            }
        }
    }
    col
}

#[allow(clippy::too_many_arguments)]
pub fn run_experiment_a(
    _base_conn: &Connection,
    cur_conn: &Connection,
    cur_db_path: &Path,
    base: &BaselineSnapshot,
    cur_kinds: &BTreeMap<String, String>,
    cur_collapsed: &BTreeSet<String>,
    cur_groups: &[SupportGroupSpec],
    cur_edges: &[EdgeSpec],
    cur_derived: &BTreeSet<String>,
) -> Result<ExperimentAReport, String> {
    let orig_total = base.records.len();
    let stage1 = bounded_baseline_compat(&base.revoked, &base.groups);
    let mut rev_groups = base.groups.clone();
    rev_groups.reverse();
    let mut rev_edges = base.edges.clone();
    rev_edges.reverse();
    let stage2 = compute_kb_closure(&base.revoked, &rev_groups, &[], &BTreeSet::new());
    let sec1_rev: BTreeSet<String> = base.revoked.iter().cloned().chain(SECTION1_WITHDRAWALS.iter().map(|s| (*s).to_string())).collect();
    let stage4 = compute_kb_closure(&base.revoked, &base.groups, &[], &BTreeSet::new());
    let base_ep = compute_kb_closure(&base.revoked, &base.groups, &base.edges, &BTreeSet::new());
    let sec1_closed = compute_kb_closure(&sec1_rev, &base.groups, &base.edges, &BTreeSet::new());
    let corr_only = compute_kb_closure(&base.revoked, cur_groups, &base.edges, cur_derived);
    let overlay_diffs: i64 = cur_conn
        .query_row("SELECT count(*) FROM search s JOIN historical_search hs ON hs.id=s.id WHERE s.body != hs.body", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let stage8_col = if overlay_diffs > 0 { stage4.clone() } else { BTreeSet::new() };

    let stages = vec![
        make_stage("1_baseline_stored_compat", orig_total, &base.record_kinds, &stage1, &[], &stage1),
        make_stage("2_ordering_only", orig_total, &base.record_kinds, &stage2, &[], &stage1),
        make_stage("3_direct_dispositions_only", orig_total, &base.record_kinds, &sec1_rev, &[], &stage1),
        make_stage("4_exact_closure_only", orig_total, &base.record_kinds, &stage4, &[], &stage1),
        make_stage("5_endpoint_closure_only", orig_total, &base.record_kinds, &base_ep, &base.edges, &stage1),
        make_stage("6_section1_52_plus_endpoints", orig_total, &base.record_kinds, &sec1_closed, &base.edges, &stage1),
        make_stage("7_corrected_support_only", orig_total, &base.record_kinds, &corr_only, &base.edges, &stage1),
        make_stage("8_search_body_overlays_only", orig_total, &base.record_kinds, &stage8_col, &[], &stage1),
        make_stage("9_curated_final_state", cur_kinds.len(), cur_kinds, cur_collapsed, cur_edges, &stage1),
    ];

    let strata = load_counts(cur_conn, "SELECT stratum, count(*), sum(is_live) FROM epistemic_strata GROUP BY stratum ORDER BY count(*) DESC, stratum")?;
    let taxonomy = load_counts(cur_conn, "SELECT artifact_role, count(*), sum(is_live) FROM source_taxonomy GROUP BY artifact_role ORDER BY count(*) DESC, artifact_role")?;
    let r_cnt = cur_conn.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? as usize;
    let s_cnt = cur_conn.query_row("SELECT count(*) FROM search", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? as usize;
    let hs_cnt = cur_conn.query_row("SELECT count(*) FROM historical_search", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? as usize;
    let parity = check_cli_atlas_sql_parity(cur_conn, Some(cur_db_path))?;

    Ok(ExperimentAReport {
        stages,
        strata,
        taxonomy_counts: taxonomy,
        fts_count_matches_records: r_cnt == s_cnt && r_cnt == hs_cnt && overlay_diffs > 0,
        sql_rust_atlas_cli_parity: parity,
    })
}

fn make_stage(stage: &str, total: usize, kinds: &BTreeMap<String, String>, closed: &BTreeSet<String>, edges: &[EdgeSpec], base_closed: &BTreeSet<String>) -> StructuralStageRow {
    let mut live_by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for (id, k) in kinds {
        if !closed.contains(id) {
            *live_by_kind.entry(k.clone()).or_insert(0) += 1;
        }
    }
    let col_cnt = kinds.keys().filter(|id| closed.contains(*id)).count();
    let edge_cnt = edges.iter().filter(|e| closed.contains(&e.edge_id)).count();
    let delta: Vec<String> = closed.difference(base_closed).filter(|id| kinds.contains_key(*id)).cloned().collect();
    StructuralStageRow { stage: stage.into(), total_records: total, live_records: total - col_cnt, collapsed_records: col_cnt, collapsed_ordinary_edges: edge_cnt, live_by_kind, collapsed_delta_vs_baseline: delta }
}

pub fn check_cli_atlas_sql_parity(conn: &Connection, db_path: Option<&Path>) -> Result<bool, String> {
    let sql_all: BTreeSet<String> = conn.prepare("SELECT id FROM records").map_err(|e| e.to_string())?.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let sql_live: BTreeSet<String> = conn.prepare("SELECT id FROM live_records").map_err(|e| e.to_string())?.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let sql_rev: BTreeSet<(String, String)> = conn.prepare("SELECT record_id, support_status FROM needs_review").map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;

    let atlas = load_kb_from_conn(conn)?;
    let at_all: BTreeSet<String> = atlas.records.iter().map(|r| r.id.clone()).collect();
    let at_live: BTreeSet<String> = atlas.records.iter().filter(|r| r.is_live).map(|r| r.id.clone()).collect();
    let at_rev: BTreeSet<(String, String)> = atlas.needs_review.iter().map(|r| (r.record_id.clone(), r.support_status.clone())).collect();
    let mut ok = sql_all == at_all && sql_live == at_live && sql_rev == at_rev;

    if let Some(p) = db_path {
        let out = Command::new("./workflow/kb").args(["--db", &p.display().to_string(), "brief", "--json"]).output().map_err(|e| format!("run kb brief: {e}"))?;
        if !out.status.success() {
            return Err(format!("kb brief failed: {}", String::from_utf8_lossy(&out.stderr)));
        }
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let cli_rev: BTreeSet<(String, String)> = v["needs_review"]["items"].as_array().map(|a| a.iter().filter_map(|x| Some((x["record_id"].as_str()?.to_string(), x["support_status"].as_str()?.to_string()))).collect()).unwrap_or_default();
        ok = ok && v["counts"]["total_records"].as_u64() == Some(sql_all.len() as u64)
            && v["counts"]["live_records"].as_u64() == Some(sql_live.len() as u64)
            && cli_rev == sql_rev;
    }
    Ok(ok)
}

pub fn run_experiment_b(conn: &Connection, base: &BaselineSnapshot, cur_collapsed: &BTreeSet<String>) -> Result<ExperimentBReport, String> {
    let mut hist_hits = 0usize;
    let mut live_count = 0usize;
    let mut active_hits = 0usize;
    let mut leaked = 0usize;
    let mut q_hist = conn.prepare("SELECT s.id FROM historical_search s WHERE historical_search MATCH ? ORDER BY CASE WHEN lower(s.id)=lower(?) THEN 0 ELSE 1 END, bm25(historical_search), s.id LIMIT 5").map_err(|e| e.to_string())?;
    let mut q_act = conn.prepare("SELECT s.id FROM search s JOIN live_records lr ON lr.id = s.id WHERE search MATCH ? ORDER BY CASE WHEN lower(s.id)=lower(?) THEN 0 ELSE 1 END, bm25(search), s.id LIMIT 5").map_err(|e| e.to_string())?;
    let mut q_succ = conn.prepare("SELECT DISTINCT source_id FROM epistemic_lineage WHERE target_id = ? AND source_id NOT IN (SELECT id FROM collapsed_records) ORDER BY source_id").map_err(|e| e.to_string())?;

    let sentinel_set = ["F-168", "F-173", "C-002", "V-D-WEIGHTS-READOUT"];
    let mut sentinels = Vec::new();
    for id in &base.records {
        let quoted = quote_fts_token(id);
        let h_ids: Vec<String> = q_hist.query_map((&quoted, id), |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        let a_ids: Vec<String> = q_act.query_map((&quoted, id), |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        let h_rank = h_ids.iter().position(|x| x == id).map(|i| i + 1);
        let a_rank = a_ids.iter().position(|x| x == id).map(|i| i + 1);
        if h_rank == Some(1) { hist_hits += 1; }
        let is_live = !cur_collapsed.contains(id);
        if is_live {
            live_count += 1;
            if a_rank == Some(1) { active_hits += 1; }
        } else if a_rank.is_some() {
            leaked += 1;
        }
        if sentinel_set.contains(&id.as_str()) {
            let succs: Vec<String> = q_succ.query_map([id], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
            let dist = h_rank == Some(1) && (is_live == (a_rank == Some(1))) && h_ids.iter().skip(1).all(|x| !base.records.contains(x) || x != id);
            sentinels.push(SentinelCheckRow { id: id.clone(), expected_live: is_live, active_hit_rank: a_rank, historical_hit_rank: h_rank, mentioning_distinguished: dist, successor_ids: succs });
        }
    }

    let mut nav_ok = 0usize;
    for (wid, exp_succ) in EXPECTED_SUCCESSORS {
        let succs: Vec<String> = q_succ.query_map([*wid], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        if succs.iter().any(|s| s == exp_succ) { nav_ok += 1; }
    }
    Ok(ExperimentBReport { original_id_count: base.records.len(), historical_rank1_hits: hist_hits, live_original_count: live_count, active_live_rank1_hits: active_hits, withdrawn_returned_active: leaked, withdrawn_with_successor_nav: nav_ok, total_withdrawn_checked: EXPECTED_SUCCESSORS.len(), sentinels })
}

pub fn run_experiment_d(base_conn: &Connection, cur_conn: &Connection) -> Result<ExperimentDReport, String> {
    let cells = factorial_suite(base_conn, cur_conn, true)?;
    let conj_cells = factorial_suite(base_conn, cur_conn, false)?;

    let mem = Connection::open_in_memory().map_err(|e| e.to_string())?;
    mem.execute_batch("CREATE TABLE docs(id TEXT PRIMARY KEY, is_live INTEGER); CREATE VIRTUAL TABLE s USING fts5(id UNINDEXED, body);").map_err(|e| e.to_string())?;
    for i in 0..250 {
        let id = format!("WD-{i:03}");
        mem.execute("INSERT INTO docs VALUES (?, 0)", [&id]).map_err(|e| e.to_string())?;
        mem.execute("INSERT INTO s VALUES (?, 'quota limit quota limit quota limit obsolete')", [&id]).map_err(|e| e.to_string())?;
    }
    mem.execute("INSERT INTO docs VALUES ('LIVE-LOW', 1)", []).map_err(|e| e.to_string())?;
    mem.execute("INSERT INTO s VALUES ('LIVE-LOW', 'quota limit current effective boundary')", []).map_err(|e| e.to_string())?;
    let active: Vec<String> = mem.prepare("SELECT s.id FROM s JOIN docs d ON d.id = s.id WHERE s MATCH 'quota AND limit' AND d.is_live = 1 ORDER BY bm25(s) LIMIT 5")
        .map_err(|e| e.to_string())?.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let suppressed = mem.query_row("SELECT COUNT(*) FROM s JOIN docs d ON d.id = s.id WHERE s MATCH 'quota AND limit' AND d.is_live = 0", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? as usize;

    let x28_body: String = cur_conn.query_row("SELECT body FROM search WHERE id = 'AN-X28-CHARTER'", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let x04_body: String = cur_conn.query_row("SELECT body FROM search WHERE id = 'AN-X04-MASKED'", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let x21_body: String = cur_conn.query_row("SELECT body FROM search WHERE id = 'AN-X21-SCORER-REPLAY'", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let x21_delta_null: bool = cur_conn.query_row("SELECT point_delta IS NULL FROM effective_analyses WHERE analysis_id = 'AN-X21-PUBLIC-RUN-TIMING'", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? == 1;
    let x17_ctrl: String = cur_conn.query_row("SELECT control_arm FROM effective_analyses WHERE analysis_id = 'AN-X17-JEPA-NEARMISS'", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let x30_ctrl: String = cur_conn.query_row("SELECT control_arm FROM effective_analyses WHERE analysis_id = 'AN-X30-LEWM-C002'", [], |r| r.get(0)).map_err(|e| e.to_string())?;

    let c002_conf = query_fts(cur_conn, "search", "live_records", "\"C-002 confirmed\"", true, 20, false)?.len();
    let hist_c002 = query_fts(cur_conn, "historical_search", "live_records", "\"C-002 confirmed\"", false, 10, false)?.contains(&"AN-X30-LEWM-C002".to_string());
    let obs_set: BTreeSet<&str> = ["HW-BUDGET", "F-20", "V-POLICY", "D-004", "R-NO-CODE", "W-10"].into_iter().collect();
    let h4096 = query_fts(cur_conn, "search", "live_records", "4096 MiB", true, 10, true)?.iter().filter(|id| obs_set.contains(id.as_str())).count();
    let hno = query_fts(cur_conn, "search", "live_records", "No implementation", true, 10, true)?.iter().filter(|id| obs_set.contains(id.as_str())).count();

    let (full_docs, full_avg) = corpus_stats(cur_conn, None)?;
    let (act_docs, act_avg) = corpus_stats(cur_conn, Some("live_records"))?;
    let (base_act_docs, base_act_avg) = corpus_stats(base_conn, Some("mem.live_ids"))?;
    Ok(ExperimentDReport {
        factorial_cells: cells,
        conjunctive_factorial_cells: conj_cells,
        synthetic_250_suppressed_live_found: active == vec!["LIVE-LOW"],
        synthetic_250_suppressed_count: suppressed,
        an_x28_null_rendered_na: x28_body.contains("delta=n/a CI95=[n/a,n/a] p=n/a"),
        an_x04_ci_cleared_na: x04_body.contains("CI95=[n/a,n/a]"),
        c002_confirmed_live_hits: c002_conf,
        historical_c002_preserved: hist_c002 && c002_conf == 0,
        an_x17_control_arm: x17_ctrl,
        an_x30_control_arm: x30_ctrl,
        an_x21_parity_free_of_2116: !x21_body.contains("2.116") && x21_delta_null,
        query_4096_mib_live_obsolete_hits: h4096,
        query_no_impl_live_obsolete_hits: hno,
        full_corpus_docs: full_docs,
        active_corpus_docs: act_docs,
        baseline_active_corpus_docs: base_act_docs,
        full_corpus_avg_tokens: full_avg,
        active_corpus_avg_tokens: act_avg,
        baseline_active_corpus_avg_tokens: base_act_avg,
    })
}

fn factorial_suite(base_conn: &Connection, cur_conn: &Connection, use_or: bool) -> Result<Vec<FactorialCellRow>, String> {
    let mut cells = Vec::new();
    for (name, c, live_rel, bef, cur_body) in [
        ("baseline_after_limit200", base_conn, "mem.live_ids", false, false),
        ("baseline_before_limit", base_conn, "mem.live_ids", true, false),
        ("curated_after_limit200", cur_conn, "live_records", false, true),
        ("curated_before_limit", cur_conn, "live_records", true, true),
    ] {
        let mut s_sum = 0.0;
        let mut obs_sum = 0usize;
        for spec in INTENTS {
            for q in spec.queries {
                let hits = if bef { query_fts(c, "search", live_rel, q, true, 10, use_or)? } else { query_after_limit200(c, live_rel, q, 10, use_or)? };
                let sc = score_hits(&hits, spec);
                s_sum += sc.2;
                obs_sum += sc.3;
            }
        }
        cells.push(FactorialCellRow { arm: name.into(), filter_before_limit: bef, uses_curated_bodies: cur_body, mean_suff_recall5: s_sum / ((INTENTS.len() * 3) as f64), obsolete_hits5: obs_sum });
    }
    Ok(cells)
}

fn query_after_limit200(conn: &Connection, live_rel: &str, raw: &str, limit: usize, use_or: bool) -> Result<Vec<String>, String> {
    let expr = format_fts_query(raw);
    let sql = format!("SELECT s.id, lr.id IS NOT NULL FROM search s LEFT JOIN {live_rel} lr ON lr.id = s.id WHERE search MATCH ? ORDER BY CASE WHEN lower(s.id)=lower(?) THEN 0 ELSE 1 END, bm25(search), s.id LIMIT 200");
    let mut rows: Vec<(String, bool)> = conn.prepare(&sql).map_err(|e| e.to_string())?.query_map((&expr, raw), |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let raw_toks: Vec<&str> = raw.split_whitespace().filter(|t| !t.is_empty()).collect();
    let has_op = raw_toks.iter().any(|t| matches!(*t, "AND" | "OR" | "NOT") || t.starts_with('"'));
    if use_or && rows.len() < 200 && raw_toks.len() >= 2 && !has_op {
        let or_expr = raw_toks.iter().map(|t| quote_fts_token(t)).collect::<Vec<_>>().join(" OR ");
        let extra: Vec<(String, bool)> = conn.prepare(&sql).map_err(|e| e.to_string())?.query_map((&or_expr, raw), |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        for (id, live) in extra {
            if !rows.iter().any(|(x, _)| x == &id) && rows.len() < 200 { rows.push((id, live)); }
        }
    }
    Ok(rows.into_iter().filter(|(_, live)| *live).take(limit).map(|(id, _)| id).collect())
}

fn corpus_stats(conn: &Connection, live_rel: Option<&str>) -> Result<(usize, f64), String> {
    let sql = live_rel.map_or_else(|| "SELECT body FROM search".into(), |r| format!("SELECT s.body FROM search s JOIN {r} lr ON lr.id = s.id"));
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let (mut docs, mut toks) = (0usize, 0usize);
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        docs += 1;
        toks += r.get::<_, String>(0).map_err(|e| e.to_string())?.split_whitespace().count();
    }
    Ok((docs, if docs == 0 { 0.0 } else { (toks as f64) / (docs as f64) }))
}

fn load_counts(conn: &Connection, sql: &str) -> Result<Vec<StratumCountRow>, String> {
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(StratumCountRow { stratum: r.get(0)?, total: r.get::<_, i64>(1)? as usize, live: r.get::<_, i64>(2)? as usize })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}
