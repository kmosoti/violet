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
CREATE TABLE citations (
    record_id TEXT REFERENCES records, source_id TEXT REFERENCES sources,
    PRIMARY KEY(record_id, source_id)
);
CREATE TABLE finding_subjects (
    finding_id TEXT REFERENCES findings, subject_id TEXT REFERENCES nodes,
    PRIMARY KEY(finding_id, subject_id)
);
CREATE TABLE queue (
    position INTEGER PRIMARY KEY, study TEXT UNIQUE NOT NULL REFERENCES experiments,
    work_window TEXT NOT NULL, current_position TEXT NOT NULL, next_decision TEXT NOT NULL
);
CREATE TABLE documents (path TEXT PRIMARY KEY REFERENCES files, content TEXT NOT NULL);
CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE VIRTUAL TABLE search USING fts5(id UNINDEXED, kind UNINDEXED, body);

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
    SELECT q.position, x.id, x.question, q.work_window, q.current_position, x.dependencies,
           q.next_decision, x.baseline, x.metrics, x.decision_gate, x.falsifier,
           r.origin AS card_origin, 'experiments/README.md' AS queue_origin
    FROM queue q JOIN experiments x ON x.id = q.study JOIN records r ON r.id = x.id;
