//! Bitemporal LongMemEval public-dev evaluator enforcing `question_date` & `4 KiB / 32 KiB` caps.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use serde::Serialize;

use super::benchmark::default_authority_policy;
use super::engine::TwoClockStore;
use super::kv_journal::BitemporalKvJournal;
use super::longmem_index::{
    NormItem, SourceItem, TurnCandidate, answer_span_present, build_turn_events, content_tokens,
    extract_relative_shift_mins, parse_longmem_datetime, rank_top_turns,
};
use super::types::{
    MAX_DURABLE_STATE_BYTES, MAX_VISIBLE_READ_BYTES, MemoryQuery, QueryAnswer, QueryKind,
};
use crate::{VerifyError, VerifyResult};

#[derive(Clone, Debug, Serialize)]
pub struct LongMemCaseReport {
    pub question_id: String,
    pub question_type: String,
    pub question_date: String,
    pub raw_haystack_bytes: usize,
    pub kv_session_hit: bool,
    pub graph_session_hit: bool,
    pub kv_all_sessions_hit: bool,
    pub graph_all_sessions_hit: bool,
    pub kv_answer_span_hit: bool,
    pub graph_answer_span_hit: bool,
    pub relative_valid_order_preserved: Option<bool>,
    pub no_qdate_valid_order_preserved: Option<bool>,
    pub naive_4kib_tail_span_hit: bool,
    pub kv_read_bytes: usize,
    pub kv_durable_bytes: usize,
    pub graph_read_bytes: usize,
    pub graph_durable_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct LongMemSuiteReport {
    pub total_cases: usize,
    pub kv_session_hits: usize,
    pub graph_session_hits: usize,
    pub kv_all_sessions_hits: usize,
    pub graph_all_sessions_hits: usize,
    pub kv_answer_span_hits: usize,
    pub graph_answer_span_hits: usize,
    pub relative_order_applicable: usize,
    pub relative_order_preserved: usize,
    pub no_qdate_order_preserved: usize,
    pub naive_4kib_tail_hits: usize,
    pub max_kv_read_bytes: usize,
    pub max_kv_durable_bytes: usize,
    pub max_graph_read_bytes: usize,
    pub max_graph_durable_bytes: usize,
    pub cases: Vec<LongMemCaseReport>,
}

pub fn run_longmem_dev(norm_path: &Path, source_path: &Path) -> VerifyResult<LongMemSuiteReport> {
    let norm_items: Vec<NormItem> = serde_json::from_reader(BufReader::new(
        File::open(norm_path).map_err(|e| VerifyError::InvalidInput(e.to_string()))?,
    ))
    .map_err(|e| VerifyError::InvalidInput(e.to_string()))?;
    let src_items: Vec<SourceItem> = serde_json::from_reader(BufReader::new(
        File::open(source_path).map_err(|e| VerifyError::InvalidInput(e.to_string()))?,
    ))
    .map_err(|e| VerifyError::InvalidInput(e.to_string()))?;

    let policy = default_authority_policy();
    let mut cases = Vec::new();
    let (mut kv_sh, mut gr_sh, mut kv_all, mut gr_all, mut kv_sp, mut gr_sp) = (0, 0, 0, 0, 0, 0);
    let (mut ord_n, mut ord_ok, mut no_qd_ord_ok, mut tail_hits) = (0, 0, 0, 0);
    let (mut max_kv_r, mut max_kv_d, mut max_gr_r, mut max_gr_d) = (0, 0, 0, 0);

    for item in &norm_items {
        let src = src_items
            .iter()
            .find(|s| s.question == item.question)
            .ok_or_else(|| VerifyError::InvalidInput(format!("unmatched question: {}", item.question)))?;
        let raw_bytes_vec = serde_json::to_vec(&item.haystack_sessions).unwrap_or_default();
        let raw_bytes = raw_bytes_vec.len();
        let q_min = parse_longmem_datetime(&src.question_date)?;
        let q_day_end = (q_min / 1440 + 1) * 1440;
        let expected = match &src.answer {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        };

        let dated = rank_top_turns(item, src, true, 12);
        let undated = rank_top_turns(item, src, false, 12);
        let (kv_res, kv_r, kv_d) = query_top_turns_kv(&dated, &policy, q_day_end)?;
        let (gr_res, gr_r, gr_d) = query_top_turns_graph(&dated, &policy, q_day_end)?;

        let ans_sids: BTreeSet<&str> = src.answer_session_ids.iter().map(String::as_str).collect();
        let kv_sids: BTreeSet<&str> = kv_res.iter().map(|t| t.1.as_str()).collect();
        let gr_sids: BTreeSet<&str> = gr_res.iter().map(|t| t.1.as_str()).collect();

        let kv_hit = kv_r <= MAX_VISIBLE_READ_BYTES && kv_d <= MAX_DURABLE_STATE_BYTES && !ans_sids.is_disjoint(&kv_sids);
        let gr_hit = gr_r <= MAX_VISIBLE_READ_BYTES && gr_d <= MAX_DURABLE_STATE_BYTES && !ans_sids.is_disjoint(&gr_sids);
        let kv_all_hit = kv_r <= MAX_VISIBLE_READ_BYTES && !ans_sids.is_empty() && ans_sids.is_subset(&kv_sids);
        let gr_all_hit = gr_r <= MAX_VISIBLE_READ_BYTES && !ans_sids.is_empty() && ans_sids.is_subset(&gr_sids);

        let kv_text = kv_res.iter().map(|x| x.2.as_str()).collect::<Vec<_>>().join("\n");
        let gr_text = gr_res.iter().map(|x| x.2.as_str()).collect::<Vec<_>>().join("\n");
        let kv_span = kv_r <= MAX_VISIBLE_READ_BYTES && answer_span_present(&kv_text, &expected);
        let gr_span = gr_r <= MAX_VISIBLE_READ_BYTES && answer_span_present(&gr_text, &expected);

        let tail_start = raw_bytes_vec.len().saturating_sub(MAX_VISIBLE_READ_BYTES);
        let tail_hit = answer_span_present(&String::from_utf8_lossy(&raw_bytes_vec[tail_start..]), &expected);

        let dated_pts: Vec<(i64, String)> = kv_res.iter().map(|(v, s, _)| (*v, s.clone())).collect();
        let undated_pts: Vec<(i64, String)> = undated.iter().map(|c| (c.valid_from, c.session_id.clone())).collect();
        let ord_check = check_relative_order(&src.question_type, item, src, &ans_sids, &dated_pts);
        let no_qd_ord = check_relative_order(&src.question_type, item, src, &ans_sids, &undated_pts);
        if let Some(ok) = ord_check {
            ord_n += 1;
            if ok { ord_ok += 1; }
            if no_qd_ord == Some(true) { no_qd_ord_ok += 1; }
        }
        if kv_hit { kv_sh += 1; }
        if gr_hit { gr_sh += 1; }
        if kv_all_hit { kv_all += 1; }
        if gr_all_hit { gr_all += 1; }
        if kv_span { kv_sp += 1; }
        if gr_span { gr_sp += 1; }
        if tail_hit { tail_hits += 1; }
        max_kv_r = max_kv_r.max(kv_r);
        max_kv_d = max_kv_d.max(kv_d);
        max_gr_r = max_gr_r.max(gr_r);
        max_gr_d = max_gr_d.max(gr_d);

        cases.push(LongMemCaseReport {
            question_id: item.question_id.clone(),
            question_type: src.question_type.clone(),
            question_date: src.question_date.clone(),
            raw_haystack_bytes: raw_bytes,
            kv_session_hit: kv_hit,
            graph_session_hit: gr_hit,
            kv_all_sessions_hit: kv_all_hit,
            graph_all_sessions_hit: gr_all_hit,
            kv_answer_span_hit: kv_span,
            graph_answer_span_hit: gr_span,
            relative_valid_order_preserved: ord_check,
            no_qdate_valid_order_preserved: no_qd_ord,
            naive_4kib_tail_span_hit: tail_hit,
            kv_read_bytes: kv_r,
            kv_durable_bytes: kv_d,
            graph_read_bytes: gr_r,
            graph_durable_bytes: gr_d,
        });
    }

    Ok(LongMemSuiteReport {
        total_cases: cases.len(),
        kv_session_hits: kv_sh,
        graph_session_hits: gr_sh,
        kv_all_sessions_hits: kv_all,
        graph_all_sessions_hits: gr_all,
        kv_answer_span_hits: kv_sp,
        graph_answer_span_hits: gr_sp,
        relative_order_applicable: ord_n,
        relative_order_preserved: ord_ok,
        no_qdate_order_preserved: no_qd_ord_ok,
        naive_4kib_tail_hits: tail_hits,
        max_kv_read_bytes: max_kv_r,
        max_kv_durable_bytes: max_kv_d,
        max_graph_read_bytes: max_gr_r,
        max_graph_durable_bytes: max_gr_d,
        cases,
    })
}

type RetrievedTurn = (i64, String, String);

fn query_top_turns_kv(
    cands: &[TurnCandidate],
    policy: &super::types::AuthorityPolicy,
    qd: i64,
) -> VerifyResult<(Vec<RetrievedTurn>, usize, usize)> {
    let kv = BitemporalKvJournal::recompute_from_log(&build_turn_events(cands), policy)?;
    collect_bounded_results(cands, qd, kv.durable_state_bytes(), |q| kv.query(q))
}

fn query_top_turns_graph(
    cands: &[TurnCandidate],
    policy: &super::types::AuthorityPolicy,
    qd: i64,
) -> VerifyResult<(Vec<RetrievedTurn>, usize, usize)> {
    let gr = TwoClockStore::recompute_from_log(&build_turn_events(cands), policy)?;
    let d_bytes = gr.durable_state_bytes()?;
    collect_bounded_results(cands, qd, d_bytes, |q| gr.query(q))
}

fn collect_bounded_results<F>(
    cands: &[TurnCandidate],
    qd: i64,
    durable_bytes: usize,
    exec: F,
) -> VerifyResult<(Vec<RetrievedTurn>, usize, usize)>
where
    F: Fn(&MemoryQuery) -> VerifyResult<QueryAnswer>,
{
    let mut kept = Vec::new();
    let mut total_read_bytes = 2usize;
    for c in cands {
        let q = MemoryQuery {
            kind: QueryKind::AsOfValue, relation: "mem_turn".into(), subject: c.subject.clone(),
            target_id: None, as_of_v: qd, as_of_t: qd, include_imagined: false, question_date: Some(qd),
        };
        if let Some(val) = exec(&q)?.value {
            let add_bytes = c.snippet.len() + c.session_id.len() + 24;
            if total_read_bytes + add_bytes > MAX_VISIBLE_READ_BYTES { break; }
            total_read_bytes += add_bytes;
            kept.push((c.valid_from, c.session_id.clone(), val));
        }
    }
    Ok((kept, total_read_bytes, durable_bytes))
}

fn check_relative_order(
    qtype: &str,
    item: &NormItem,
    src: &SourceItem,
    ans_sids: &BTreeSet<&str>,
    retrieved: &[(i64, String)],
) -> Option<bool> {
    if !(qtype == "temporal-reasoning" || qtype == "knowledge-update") || ans_sids.len() < 2 {
        return None;
    }
    let mut gold_min_ts: BTreeMap<&str, i64> = BTreeMap::new();
    let q_toks = content_tokens(&item.question);
    for (s_idx, (dt, sess)) in item.haystack_dates.iter().zip(&item.haystack_sessions).enumerate() {
        let Some(sid) = src.haystack_session_ids.get(s_idx).map(String::as_str) else { continue; };
        if !ans_sids.contains(sid) { continue; }
        let Ok(sess_min) = parse_longmem_datetime(dt) else { continue; };
        for (t_idx, turn) in sess.iter().enumerate() {
            if q_toks.is_disjoint(&content_tokens(&turn.content)) { continue; }
            let shift = extract_relative_shift_mins(&turn.content.to_lowercase(), sess_min / 1440);
            let ts = sess_min + shift + (t_idx as i64);
            gold_min_ts.entry(sid).and_modify(|m| *m = (*m).min(ts)).or_insert(ts);
        }
    }
    let mut gold_seq: Vec<(&str, i64)> = gold_min_ts.into_iter().collect();
    gold_seq.sort_by_key(|x| x.1);
    let mut pred_min_ts: BTreeMap<&str, i64> = BTreeMap::new();
    for (vf, sid) in retrieved {
        if ans_sids.contains(sid.as_str()) {
            pred_min_ts.entry(sid.as_str()).and_modify(|m| *m = (*m).min(*vf)).or_insert(*vf);
        }
    }
    if pred_min_ts.len() < gold_seq.len() || gold_seq.len() < 2 {
        return Some(false);
    }
    let mut pred_seq: Vec<(&str, i64)> = pred_min_ts.into_iter().collect();
    pred_seq.sort_by_key(|x| x.1);
    let gold_ids: Vec<&str> = gold_seq.into_iter().map(|x| x.0).collect();
    let pred_ids: Vec<&str> = pred_seq.into_iter().map(|x| x.0).collect();
    Some(gold_ids == pred_ids)
}
