//! Read-only SQLite queries + exact in-memory hypergraph withdrawal closure for Violet KB.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{Connection, OpenFlags, Row};

use super::kb_types::{
    AnalysisRow, DeadEndRow, FrontierRow, KbCounts, KbSnapshot, LineageRow, NeedsReviewRow,
    RecordSummaryRow, StorageBundleRow, StudyPlanRow, SupportGroupRow,
};

pub fn load_kb(db_path: &Path) -> Result<KbSnapshot, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db_path, flags)
        .map_err(|e| format!("open {}: {e}", db_path.display()))?;
    let meta = load_metadata(&conn)?;
    let revoked = load_revoked(&conn)?;
    let raw_groups = load_raw_support_groups(&conn)?;
    let collapsed = compute_withdrawal_closure(&revoked, &raw_groups);
    let record_kinds = load_record_kinds(&conn)?;

    let total_records = record_kinds.len() as i64;
    let collapsed_records = record_kinds
        .keys()
        .filter(|id| collapsed.contains(*id))
        .count() as i64;
    let revoked_records = record_kinds
        .keys()
        .filter(|id| revoked.contains(*id))
        .count() as i64;
    let live_records = total_records - collapsed_records;

    let counts = KbCounts {
        total_records,
        live_records,
        revoked_records,
        collapsed_records,
        experiments: count_one(&conn, "experiments")?,
        analyses: count_one(&conn, "analyses")?,
        metric_cells: count_one(&conn, "metric_cells")?,
        lineage_edges: count_one(&conn, "epistemic_lineage")?,
        support_groups: raw_groups.len() as i64,
        storage_bundles: count_one(&conn, "storage_bundles")?,
    };

    let (support_groups, needs_review) =
        build_support_views(&raw_groups, &collapsed, &record_kinds);
    let study_plan = query_rows(
        &conn,
        "SELECT position, id, family, current_position, owner, model, policy_revision, \
         COALESCE(ram_bytes, 0), COALESCE(vram_bytes, 0), \
         COALESCE(next_decision, ''), COALESCE(question, '') \
         FROM study_plan ORDER BY position",
        |r| {
            Ok(StudyPlanRow {
                position: r.get(0)?,
                id: r.get(1)?,
                family: r.get(2)?,
                current_position: r.get(3)?,
                owner: r.get(4)?,
                model: r.get(5)?,
                policy_revision: r.get(6)?,
                ram_bytes: r.get(7)?,
                vram_bytes: r.get(8)?,
                next_decision: r.get(9)?,
                question: r.get(10)?,
            })
        },
    )?;
    let analyses = query_rows(
        &conn,
        "SELECT analysis_id, study, cohort_id, challenger_arm, control_arm, \
         point_delta, canonical_status, disposition, COALESCE(estimand, '') \
         FROM analyses ORDER BY study, analysis_id",
        |r| {
            let analysis_id: String = r.get(0)?;
            let is_live = !collapsed.contains(&analysis_id);
            Ok(AnalysisRow {
                analysis_id,
                study: r.get(1)?,
                cohort_id: r.get(2)?,
                challenger_arm: r.get(3)?,
                control_arm: r.get(4)?,
                point_delta: r.get(5)?,
                canonical_status: r.get(6)?,
                disposition: r.get(7)?,
                estimand: r.get(8)?,
                is_live,
            })
        },
    )?;
    let active_studies: BTreeSet<&str> = analyses
        .iter()
        .filter(|a| a.disposition == "active" && a.is_live)
        .map(|a| a.study.as_str())
        .collect();
    let frontier = study_plan
        .iter()
        .filter(|sp| {
            matches!(sp.current_position.as_str(), "ready" | "in_progress" | "waiting" | "blocked" | "pilot_verified")
                || active_studies.contains(sp.id.as_str())
        })
        .map(|sp| FrontierRow {
            position: sp.position, study: sp.id.clone(), current_position: sp.current_position.clone(),
            owner: sp.owner.clone(), model: sp.model.clone(), next_decision: sp.next_decision.clone(),
        })
        .collect();

    Ok(KbSnapshot {
        review_date: meta.get("review_date").cloned().unwrap_or_default(),
        counts,
        frontier,
        study_plan,
        needs_review,
        dead_ends: query_rows(
            &conn,
            "SELECT seq_order, record_id, COALESCE(study, ''), relation, disposition, \
             COALESCE(reason, ''), COALESCE(reopen_trigger, '') \
             FROM dead_end_registry \
             ORDER BY CASE WHEN seq_order IS NULL THEN 1 ELSE 0 END, seq_order, study, record_id",
            |r| {
                Ok(DeadEndRow {
                    seq_order: r.get(0)?,
                    record_id: r.get(1)?,
                    study: r.get(2)?,
                    relation: r.get(3)?,
                    disposition: r.get(4)?,
                    reason: r.get(5)?,
                    reopen_trigger: r.get(6)?,
                })
            },
        )?,
        analyses,
        lineage: query_rows(
            &conn,
            "SELECT seq_order, edge_id, as_of, actor, source_id, relation, target_id, \
             target_disposition, COALESCE(reason, ''), COALESCE(reopen_trigger, '') \
             FROM epistemic_lineage ORDER BY seq_order",
            |r| {
                Ok(LineageRow {
                    seq_order: r.get(0)?,
                    edge_id: r.get(1)?,
                    as_of: r.get(2)?,
                    actor: r.get(3)?,
                    source_id: r.get(4)?,
                    relation: r.get(5)?,
                    target_id: r.get(6)?,
                    target_disposition: r.get(7)?,
                    reason: r.get(8)?,
                    reopen_trigger: r.get(9)?,
                })
            },
        )?,
        support_groups,
        storage_bundles: query_rows(
            &conn,
            "SELECT bundle_id, tier, custody_class, status, COALESCE(exclusive_bytes, 0), \
             COALESCE(logical_path, ''), COALESCE(remote_uri, '') \
             FROM storage_bundles ORDER BY tier, custody_class, bundle_id",
            |r| {
                Ok(StorageBundleRow {
                    bundle_id: r.get(0)?,
                    tier: r.get(1)?,
                    custody_class: r.get(2)?,
                    status: r.get(3)?,
                    exclusive_bytes: r.get(4)?,
                    local_path: r.get(5)?,
                    remote_path: r.get(6)?,
                })
            },
        )?,
        records: load_records(&conn, &revoked, &collapsed)?,
    })
}

struct RawSupportGroup {
    group_id: String,
    record_id: String,
    rationale: String,
    premises: Vec<String>,
}

fn load_revoked(conn: &Connection) -> Result<BTreeSet<String>, String> {
    let ids = query_rows(conn, "SELECT id FROM revoked_records", |r| r.get::<_, String>(0))?;
    Ok(ids.into_iter().collect())
}

fn load_record_kinds(conn: &Connection) -> Result<BTreeMap<String, String>, String> {
    let pairs = query_rows(conn, "SELECT id, kind FROM records", |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    Ok(pairs.into_iter().collect())
}

fn load_raw_support_groups(conn: &Connection) -> Result<Vec<RawSupportGroup>, String> {
    let groups = query_rows(
        conn,
        "SELECT group_id, record_id, COALESCE(rationale, '') \
         FROM support_groups ORDER BY record_id, group_id",
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
    )?;
    let members = query_rows(
        conn,
        "SELECT group_id, premise_id FROM support_group_members ORDER BY group_id, premise_id",
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    )?;
    let mut mem_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (gid, pid) in members {
        mem_map.entry(gid).or_default().push(pid);
    }
    Ok(groups
        .into_iter()
        .map(|(group_id, record_id, rationale)| {
            let premises = mem_map.remove(&group_id).unwrap_or_default();
            RawSupportGroup {
                group_id,
                record_id,
                rationale,
                premises,
            }
        })
        .collect())
}

fn compute_withdrawal_closure(
    revoked: &BTreeSet<String>,
    groups: &[RawSupportGroup],
) -> BTreeSet<String> {
    let mut by_record: BTreeMap<&str, Vec<&RawSupportGroup>> = BTreeMap::new();
    for g in groups {
        by_record.entry(&g.record_id).or_default().push(g);
    }
    let mut collapsed = revoked.clone();
    loop {
        let mut changed = false;
        for (&rec_id, rec_groups) in &by_record {
            if collapsed.contains(rec_id) {
                continue;
            }
            let all_collapsed = rec_groups
                .iter()
                .all(|g| g.premises.iter().any(|p| collapsed.contains(p)));
            if all_collapsed {
                collapsed.insert(rec_id.to_string());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    collapsed
}

fn build_support_views(
    groups: &[RawSupportGroup],
    collapsed: &BTreeSet<String>,
    record_kinds: &BTreeMap<String, String>,
) -> (Vec<SupportGroupRow>, Vec<NeedsReviewRow>) {
    let mut rows = Vec::with_capacity(groups.len());
    let mut stats: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for g in groups {
        let surviving = !g.premises.iter().any(|p| collapsed.contains(p));
        let entry = stats.entry(&g.record_id).or_insert((0, 0));
        entry.0 += 1;
        if surviving {
            entry.1 += 1;
        }
        rows.push(SupportGroupRow {
            group_id: g.group_id.clone(),
            record_id: g.record_id.clone(),
            rationale: g.rationale.clone(),
            premises: g.premises.join(", "),
            group_surviving: surviving,
        });
    }
    let mut review = Vec::new();
    for (rec_id, (total, surv)) in stats {
        let col = total - surv;
        if col > 0 {
            let (status, detail) = if surv == 0 {
                ("collapsed_support", "All support groups collapsed under revoked premises.")
            } else {
                ("surviving_alternate", "Some support group(s) collapsed; alternate group survives.")
            };
            review.push(NeedsReviewRow {
                record_id: rec_id.to_string(),
                kind: record_kinds.get(rec_id).cloned().unwrap_or_default(),
                support_status: status.to_string(),
                surviving_groups: surv,
                total_groups: total,
                collapsed_groups: col,
                is_live: !collapsed.contains(rec_id),
                detail: detail.to_string(),
            });
        }
    }
    review.sort_by(|a, b| a.surviving_groups.cmp(&b.surviving_groups).then_with(|| a.record_id.cmp(&b.record_id)));
    (rows, review)
}

fn load_records(
    conn: &Connection,
    revoked: &BTreeSet<String>,
    collapsed: &BTreeSet<String>,
) -> Result<Vec<RecordSummaryRow>, String> {
    query_rows(
        conn,
        "SELECT r.id, r.kind, COALESCE(r.origin, ''), COALESCE(s.body, '') \
         FROM records r JOIN search s ON s.id = r.id ORDER BY r.kind, r.id",
        |r| {
            let id: String = r.get(0)?;
            let is_revoked = revoked.contains(&id);
            let is_collapsed = collapsed.contains(&id);
            Ok(RecordSummaryRow {
                id,
                kind: r.get(1)?,
                origin: r.get(2)?,
                body: r.get(3)?,
                is_live: !is_collapsed,
                is_revoked,
                is_collapsed,
            })
        },
    )
}

fn query_rows<T, F>(conn: &Connection, sql: &str, f: F) -> Result<Vec<T>, String>
where
    F: FnMut(&Row<'_>) -> rusqlite::Result<T>,
{
    let mut stmt = conn.prepare(sql).map_err(|e| format!("prepare: {e}"))?;
    let rows = stmt.query_map([], f).map_err(|e| format!("query: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("collect: {e}"))
}

fn count_one(conn: &Connection, table: &str) -> Result<i64, String> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    conn.query_row(&sql, [], |r| r.get(0))
        .map_err(|e| format!("count {table}: {e}"))
}

fn load_metadata(conn: &Connection) -> Result<BTreeMap<String, String>, String> {
    let pairs = query_rows(conn, "SELECT key, value FROM metadata", |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    Ok(pairs.into_iter().collect())
}
