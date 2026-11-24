PRAGMA foreign_keys = ON;

CREATE TABLE files (path TEXT PRIMARY KEY, bytes INTEGER NOT NULL, sha256 TEXT NOT NULL);
CREATE TABLE records (id TEXT PRIMARY KEY, kind TEXT NOT NULL, origin TEXT NOT NULL REFERENCES files);
CREATE TABLE nodes (
    id TEXT PRIMARY KEY REFERENCES records, type TEXT, title TEXT, domain TEXT,
    epistemic TEXT, summary TEXT, source_ids TEXT, priority TEXT, status TEXT
);
CREATE TABLE edges (
    id TEXT PRIMARY KEY REFERENCES records, source TEXT NOT NULL REFERENCES nodes,
    predicate TEXT NOT NULL, target TEXT NOT NULL REFERENCES nodes, rationale TEXT,
    source_ids TEXT, epistemic TEXT
);
CREATE INDEX outgoing ON edges(source, predicate);
CREATE INDEX incoming ON edges(target, predicate);
CREATE TABLE claims (
    id TEXT PRIMARY KEY REFERENCES nodes, statement TEXT, verdict TEXT NOT NULL,
    assessment TEXT NOT NULL, source_ids TEXT, implication TEXT
);
CREATE TABLE experiments (
    id TEXT PRIMARY KEY REFERENCES nodes, family TEXT, question TEXT, baseline TEXT,
    treatment TEXT, controls TEXT, metrics TEXT, decision_gate TEXT, falsifier TEXT,
    device TEXT, dependencies TEXT, priority TEXT, phase TEXT, status TEXT
);
CREATE TABLE roadmap (
    id TEXT PRIMARY KEY REFERENCES nodes, phase TEXT, workstream TEXT, deliverable TEXT,
    entry TEXT, exit_gate TEXT, dependencies TEXT, priority TEXT, status TEXT
);
CREATE TABLE hardware (
    id TEXT PRIMARY KEY REFERENCES nodes, item TEXT, assumption TEXT,
    design_requirement TEXT, verification TEXT, status TEXT, source_ids TEXT
);
CREATE TABLE decisions (
    id TEXT PRIMARY KEY REFERENCES nodes, topic TEXT, preferred TEXT, alternative TEXT,
    rationale TEXT, pivot_trigger TEXT, status TEXT
);
CREATE TABLE sources (
    id TEXT PRIMARY KEY REFERENCES nodes, title TEXT, url TEXT, kind TEXT,
    year INTEGER, scope TEXT, caveat TEXT
);
CREATE TABLE findings (
    id TEXT PRIMARY KEY REFERENCES records, as_of TEXT NOT NULL, basis TEXT NOT NULL,
    statement TEXT NOT NULL, limitation TEXT NOT NULL
);
CREATE TABLE decision_ledger (
    id TEXT PRIMARY KEY REFERENCES decisions,
    as_of TEXT NOT NULL,
    supersedes TEXT UNIQUE REFERENCES decisions
);
CREATE TABLE decision_findings (
    decision_id TEXT REFERENCES decision_ledger,
    finding_id TEXT REFERENCES findings,
    PRIMARY KEY(decision_id, finding_id)
);
CREATE VIEW current_decisions AS
    SELECT d.*, l.as_of, l.supersedes
    FROM decision_ledger l JOIN decisions d ON d.id = l.id
    WHERE NOT EXISTS (SELECT 1 FROM decision_ledger newer WHERE newer.supersedes = l.id);
CREATE TABLE citations (
    record_id TEXT REFERENCES records, source_id TEXT REFERENCES sources,
    PRIMARY KEY(record_id, source_id)
);
CREATE TABLE finding_subjects (
    finding_id TEXT REFERENCES findings, subject_id TEXT REFERENCES nodes,
    PRIMARY KEY(finding_id, subject_id)
);
CREATE TABLE resource_policy (
    revision TEXT PRIMARY KEY, effective_date TEXT NOT NULL, ram_bytes INTEGER NOT NULL,
    vram_bytes INTEGER NOT NULL, swap_bytes INTEGER NOT NULL, cpu_quota TEXT,
    max_workers INTEGER NOT NULL, gpu_qualification TEXT NOT NULL
);
CREATE TABLE queue (
    position INTEGER PRIMARY KEY, study TEXT UNIQUE NOT NULL REFERENCES experiments,
    work_window TEXT NOT NULL, current_position TEXT NOT NULL, next_decision TEXT NOT NULL,
    owner TEXT NOT NULL, model TEXT NOT NULL, acceptance TEXT NOT NULL,
    question TEXT, baseline TEXT, metrics TEXT, falsifier TEXT, device TEXT, outcome TEXT,
    policy_revision TEXT NOT NULL DEFAULT 'fedora-shared-v3' REFERENCES resource_policy(revision)
);
CREATE TABLE study_evidence (
    study TEXT REFERENCES queue(study), path TEXT REFERENCES files(path),
    PRIMARY KEY(study, path)
);
CREATE TABLE documents (path TEXT PRIMARY KEY REFERENCES files, content TEXT NOT NULL);
CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE VIRTUAL TABLE search USING fts5(id UNINDEXED, kind UNINDEXED, body);

-- Epoch 2 STRICT tables (SQLite 3.51.2)
CREATE TABLE attempts (
    attempt_id TEXT PRIMARY KEY,
    study TEXT NOT NULL REFERENCES experiments(id),
    host_profile TEXT NOT NULL,
    policy_revision TEXT NOT NULL REFERENCES resource_policy(revision),
    git_sha TEXT NOT NULL,
    input_sha256 TEXT NOT NULL,
    evaluator_sha256 TEXT NOT NULL,
    terminal_status TEXT NOT NULL CHECK (length(trim(terminal_status)) > 0),
    receipt_path TEXT NOT NULL,
    fabric_row TEXT
) STRICT;
CREATE INDEX idx_attempts_study ON attempts(study);

CREATE TABLE metric_cells (
    attempt_id TEXT NOT NULL REFERENCES attempts(attempt_id),
    arm_id TEXT NOT NULL,
    fit_id TEXT NOT NULL,
    cohort_id TEXT NOT NULL,
    stratum_id TEXT NOT NULL,
    budget_id TEXT NOT NULL,
    metric_id TEXT NOT NULL,
    value REAL NOT NULL,
    denominator INTEGER CHECK (denominator IS NULL OR denominator >= 0),
    PRIMARY KEY (attempt_id, arm_id, fit_id, cohort_id, stratum_id, budget_id, metric_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE analyses (
    analysis_id TEXT PRIMARY KEY,
    study TEXT NOT NULL REFERENCES experiments(id),
    challenger_arm TEXT NOT NULL,
    control_arm TEXT NOT NULL,
    cohort_id TEXT NOT NULL,
    cluster_unit TEXT NOT NULL,
    n_clusters INTEGER NOT NULL CHECK (n_clusters >= 0),
    budget_id TEXT NOT NULL,
    estimand TEXT NOT NULL,
    point_delta REAL,
    ci95_low REAL,
    ci95_high REAL,
    p_value REAL,
    multiplicity_family TEXT,
    canonical_status TEXT NOT NULL CHECK (canonical_status IN (
        'proved', 'bounded', 'tested', 'refuted', 'unknown', 'stale'
    )),
    disposition TEXT NOT NULL CHECK (disposition IN (
        'active', 'promoted', 'not_promoted', 'superseded',
        'falsified', 'invalidated_methodology', 'scoped_only', 'hardware_blocked'
    ))
) STRICT;
CREATE INDEX idx_analyses_study ON analyses(study);

CREATE TABLE epistemic_lineage (
    edge_id TEXT PRIMARY KEY,
    seq_order INTEGER NOT NULL UNIQUE,
    as_of TEXT NOT NULL,
    actor TEXT NOT NULL,
    source_id TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    relation TEXT NOT NULL CHECK (relation IN (
        'supersedes', 'invalidates', 'falsifies', 'refines', 'contradicts', 'waives_prerequisite'
    )),
    target_id TEXT NOT NULL,
    target_kind TEXT NOT NULL,
    target_disposition TEXT NOT NULL CHECK (target_disposition IN (
        'superseded', 'falsified', 'invalidated_methodology', 'scoped_only', 'retracted', 'waived'
    )),
    reason TEXT NOT NULL,
    reopen_trigger TEXT,
    evidence_path TEXT
) STRICT;
CREATE INDEX idx_lineage_target ON epistemic_lineage(target_id);
CREATE INDEX idx_lineage_source ON epistemic_lineage(source_id);

CREATE TABLE support_groups (
    group_id TEXT PRIMARY KEY,
    record_id TEXT NOT NULL REFERENCES records(id),
    rationale TEXT NOT NULL
) STRICT;
CREATE INDEX idx_support_groups_record ON support_groups(record_id);

CREATE TABLE support_group_members (
    group_id TEXT NOT NULL REFERENCES support_groups(group_id),
    premise_id TEXT NOT NULL REFERENCES records(id),
    PRIMARY KEY (group_id, premise_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX idx_support_members_premise ON support_group_members(premise_id);

CREATE TABLE storage_bundles (
    bundle_id TEXT PRIMARY KEY,
    logical_path TEXT NOT NULL,
    tier TEXT NOT NULL,
    custody_class TEXT NOT NULL,
    exclusive_bytes INTEGER NOT NULL CHECK (exclusive_bytes >= 0),
    shared_hardlink_bytes INTEGER NOT NULL CHECK (shared_hardlink_bytes >= 0),
    bundle_sha256 TEXT,
    manifest_sha256 TEXT,
    remote_uri TEXT,
    remote_object_id TEXT,
    restore_verified_at TEXT,
    evicted_at TEXT,
    status TEXT NOT NULL
) STRICT;
CREATE INDEX idx_storage_bundles_status ON storage_bundles(status);

-- Epoch 1 views (study_plan fixed to join on q.policy_revision)
CREATE VIEW prerequisites AS
    SELECT e.source AS study, e.target AS prerequisite, e.id AS edge
    FROM edges e JOIN experiments x ON x.id = e.source
    WHERE e.predicate = 'requires';
CREATE VIEW prerequisite_closure AS
    WITH RECURSIVE links(study, prerequisite) AS (
        SELECT study, prerequisite FROM prerequisites
        UNION
        SELECT links.study, p.prerequisite
        FROM links JOIN prerequisites p ON p.study = links.prerequisite
    ) SELECT study, prerequisite FROM links;
CREATE VIEW claim_register AS
    SELECT id, verdict AS imported_verdict, assessment, implication,
           source_ids, statement AS proposition_assessed
    FROM claims;
CREATE VIEW study_plan AS
    SELECT q.position, x.id, coalesce(q.question,x.question) AS question,
           q.work_window, q.current_position, x.dependencies, q.outcome, q.next_decision,
           coalesce(q.baseline,x.baseline) AS baseline, coalesce(q.metrics,x.metrics) AS metrics,
           q.acceptance AS decision_gate, coalesce(q.falsifier,x.falsifier) AS falsifier,
           coalesce(q.device,x.device) AS device, q.owner, q.model, p.revision AS policy_revision, p.ram_bytes, p.vram_bytes,
           p.swap_bytes, p.cpu_quota, p.max_workers, p.gpu_qualification,
           r.origin AS card_origin, 'workflow/ledger.json' AS queue_origin, x.family
    FROM queue q JOIN experiments x ON x.id=q.study JOIN records r ON r.id=x.id
    JOIN resource_policy p ON p.revision = q.policy_revision;

-- Epoch 2 epistemic withdrawal & lifecycle views
CREATE VIEW revoked_records AS
    SELECT DISTINCT target_id AS id FROM epistemic_lineage
    WHERE relation IN ('supersedes', 'invalidates', 'falsifies')
       OR target_disposition IN ('superseded', 'falsified', 'invalidated_methodology', 'retracted')
    UNION
    SELECT DISTINCT supersedes AS id FROM decision_ledger WHERE supersedes IS NOT NULL
    UNION
    SELECT DISTINCT analysis_id AS id FROM analyses
    WHERE disposition IN ('superseded', 'falsified', 'invalidated_methodology');

-- Implements NOT Live_R(v) where Live_R(v) = (v not in R) AND EXISTS H in H(v): FORALL p in H: Live_R(p).
-- Records with zero support_groups rows or an empty support group are authorized foundations unless revoked.
CREATE VIEW collapsed_records AS
    WITH RECURSIVE
      d0(id) AS (SELECT id FROM revoked_records),
      l0(id) AS (
          SELECT id FROM d0
          UNION
          SELECT g.record_id FROM l0
          JOIN support_group_members m ON m.premise_id = l0.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d1(id) AS (
          SELECT id FROM l0
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l0 ON l0.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l1(id) AS (
          SELECT id FROM d1
          UNION
          SELECT g.record_id FROM l1
          JOIN support_group_members m ON m.premise_id = l1.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d2(id) AS (
          SELECT id FROM l1
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l1 ON l1.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l2(id) AS (
          SELECT id FROM d2
          UNION
          SELECT g.record_id FROM l2
          JOIN support_group_members m ON m.premise_id = l2.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d3(id) AS (
          SELECT id FROM l2
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l2 ON l2.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l3(id) AS (
          SELECT id FROM d3
          UNION
          SELECT g.record_id FROM l3
          JOIN support_group_members m ON m.premise_id = l3.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d4(id) AS (
          SELECT id FROM l3
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l3 ON l3.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l4(id) AS (
          SELECT id FROM d4
          UNION
          SELECT g.record_id FROM l4
          JOIN support_group_members m ON m.premise_id = l4.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d5(id) AS (
          SELECT id FROM l4
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l4 ON l4.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l5(id) AS (
          SELECT id FROM d5
          UNION
          SELECT g.record_id FROM l5
          JOIN support_group_members m ON m.premise_id = l5.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d6(id) AS (
          SELECT id FROM l5
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l5 ON l5.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l6(id) AS (
          SELECT id FROM d6
          UNION
          SELECT g.record_id FROM l6
          JOIN support_group_members m ON m.premise_id = l6.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      ),
      d7(id) AS (
          SELECT id FROM l6
          UNION
          SELECT DISTINCT g.record_id FROM support_groups g
          WHERE NOT EXISTS (
              SELECT 1 FROM support_groups g2
              WHERE g2.record_id = g.record_id
                AND NOT EXISTS (
                    SELECT 1 FROM support_group_members m
                    JOIN l6 ON l6.id = m.premise_id
                    WHERE m.group_id = g2.group_id
                )
          )
      ),
      l7(id) AS (
          SELECT id FROM d7
          UNION
          SELECT g.record_id FROM l7
          JOIN support_group_members m ON m.premise_id = l7.id
          JOIN support_groups g ON g.group_id = m.group_id
          WHERE 1 = (SELECT count(*) FROM support_groups g2 WHERE g2.record_id = g.record_id)
      )
    SELECT id FROM l7;

CREATE VIEW live_records AS
    SELECT r.id, r.kind, r.origin,
           coalesce(n.type, CASE r.kind
               WHEN 'finding' THEN 'Finding'
               WHEN 'edge' THEN 'Relationship'
               WHEN 'analysis' THEN 'Analysis'
               WHEN 'lineage' THEN 'Lineage'
               ELSE r.kind END) AS record_type,
           coalesce(n.title, a.estimand, l.relation, f.statement, e.predicate) AS label,
           n.status,
           a.canonical_status,
           a.disposition
    FROM records r
    LEFT JOIN nodes n ON n.id = r.id
    LEFT JOIN edges e ON e.id = r.id
    LEFT JOIN findings f ON f.id = r.id
    LEFT JOIN analyses a ON a.analysis_id = r.id
    LEFT JOIN epistemic_lineage l ON l.edge_id = r.id
    WHERE r.id NOT IN (SELECT id FROM collapsed_records);

CREATE VIEW needs_review AS
    WITH group_stats AS (
        SELECT g.record_id,
               count(*) AS total_groups,
               sum(CASE WHEN EXISTS (
                   SELECT 1 FROM support_group_members m
                   WHERE m.group_id = g.group_id
                     AND m.premise_id IN (SELECT id FROM collapsed_records)
               ) THEN 1 ELSE 0 END) AS collapsed_groups
        FROM support_groups g
        GROUP BY g.record_id
    )
    SELECT r.id AS record_id,
           r.kind,
           r.origin,
           CASE
               WHEN coalesce(gs.total_groups, 0) > 0 AND coalesce(gs.total_groups - gs.collapsed_groups, 0) = 0
                   THEN 'collapsed_support'
               WHEN coalesce(gs.collapsed_groups, 0) > 0 AND coalesce(gs.total_groups - gs.collapsed_groups, 0) > 0
                   THEN 'surviving_alternate'
               ELSE 'stale_or_contested'
           END AS support_status,
           coalesce(gs.total_groups, 0) AS total_groups,
           coalesce(gs.total_groups - gs.collapsed_groups, 0) AS surviving_groups,
           coalesce(gs.collapsed_groups, 0) AS collapsed_groups,
           CASE WHEN r.id NOT IN (SELECT id FROM collapsed_records) THEN 1 ELSE 0 END AS is_live,
           coalesce(
               (SELECT group_concat(l.relation || ':' || l.reason, '; ')
                FROM epistemic_lineage l
                WHERE l.target_id = r.id AND l.relation IN ('contradicts', 'refines')),
               CASE
                   WHEN coalesce(gs.total_groups, 0) > 0 AND coalesce(gs.total_groups - gs.collapsed_groups, 0) = 0
                       THEN 'All support groups collapsed due to withdrawn premises'
                   WHEN coalesce(gs.collapsed_groups, 0) > 0
                       THEN 'Degraded support: one or more support groups collapsed, alternate group survives'
                   ELSE 'Marked stale pending re-evaluation'
               END
           ) AS detail
    FROM records r
    LEFT JOIN group_stats gs ON gs.record_id = r.id
    LEFT JOIN analyses a ON a.analysis_id = r.id
    WHERE r.id NOT IN (SELECT id FROM revoked_records)
      AND (
          coalesce(gs.collapsed_groups, 0) > 0
          OR a.canonical_status = 'stale'
          OR EXISTS (
              SELECT 1 FROM epistemic_lineage l
              WHERE l.target_id = r.id
                AND l.relation IN ('contradicts', 'refines')
                AND l.target_disposition = 'scoped_only'
                AND l.edge_id NOT IN (SELECT id FROM collapsed_records)
          )
      );

CREATE VIEW dead_end_registry AS
    SELECT l.target_id AS record_id,
           l.target_kind AS record_kind,
           coalesce(a.study, x.id) AS study,
           l.target_disposition AS disposition,
           l.relation,
           l.reason,
           l.reopen_trigger,
           l.as_of,
           l.seq_order,
           l.evidence_path
    FROM epistemic_lineage l
    LEFT JOIN analyses a ON a.analysis_id = l.target_id
    LEFT JOIN experiments x ON x.id = l.target_id
    WHERE l.target_disposition IN ('falsified', 'invalidated_methodology', 'superseded', 'retracted')
       OR l.relation IN ('falsifies', 'invalidates', 'supersedes')
    UNION ALL
    SELECT a.analysis_id AS record_id,
           'analysis' AS record_kind,
           a.study AS study,
           a.disposition,
           a.canonical_status AS relation,
           a.estimand || ' (' || a.challenger_arm || ' vs ' || a.control_arm || ')' AS reason,
           q.next_decision AS reopen_trigger,
           (SELECT value FROM metadata WHERE key = 'review_date') AS as_of,
           NULL AS seq_order,
           NULL AS evidence_path
    FROM analyses a
    LEFT JOIN queue q ON q.study = a.study
    WHERE (a.disposition IN ('not_promoted', 'falsified', 'invalidated_methodology', 'superseded')
           OR a.canonical_status = 'refuted')
      AND NOT EXISTS (
          SELECT 1 FROM epistemic_lineage l
          WHERE l.target_id = a.analysis_id
            AND (l.target_disposition IN ('falsified', 'invalidated_methodology', 'superseded', 'retracted')
                 OR l.relation IN ('falsifies', 'invalidates', 'supersedes'))
      );

CREATE VIEW active_frontier AS
    SELECT sp.position,
           sp.id AS study,
           sp.family,
           sp.current_position,
           sp.work_window,
           sp.owner,
           sp.model,
           sp.policy_revision,
           sp.ram_bytes,
           sp.vram_bytes,
           sp.decision_gate,
           sp.next_decision,
           NOT EXISTS (
               SELECT 1 FROM prerequisites pr
               JOIN queue pq ON pq.study = pr.prerequisite
               WHERE pr.study = sp.id
                 AND pq.current_position NOT IN ('complete', 'pilot_verified')
                 AND NOT EXISTS (
                     SELECT 1 FROM epistemic_lineage wl
                     WHERE wl.relation = 'waives_prerequisite'
                       AND wl.source_id = sp.id
                       AND wl.target_id = pr.prerequisite
                       AND wl.edge_id NOT IN (SELECT id FROM collapsed_records)
                 )
           ) AS prerequisites_satisfied
    FROM study_plan sp
    WHERE sp.current_position IN ('ready', 'in_progress', 'waiting', 'blocked', 'pilot_verified')
       OR EXISTS (
           SELECT 1 FROM analyses a
           WHERE a.study = sp.id
             AND a.disposition = 'active'
             AND a.analysis_id NOT IN (SELECT id FROM collapsed_records)
       );
