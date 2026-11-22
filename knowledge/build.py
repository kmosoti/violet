"""Reconcile Violet's local evidence and build or verify the offline SQLite index."""
import argparse
from datetime import date
from graphlib import TopologicalSorter
from hashlib import sha256
import json
import os
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory

from snapshot import NAMES, SOURCE, by_id, reconcile, references, require

ROOT = SOURCE.parent
KB = ROOT / "knowledge"
OUTPUT = KB / "violet.sqlite3"
IMPORT = "source/" + NAMES["post-ar-kb.json"]
REVIEW = "knowledge/review.json"
PLAN = "experiments/README.md"
LEDGER = "workflow/ledger.json"
POLICY = "workflow/policy.json"


def insert(db, table, rows):
    if rows:
        fields = list(rows[0])
        columns = ", ".join(fields)
        params = ", ".join(":" + field for field in fields)
        db.executemany(f"INSERT INTO {table} ({columns}) VALUES ({params})", rows)


def load_workflow(db, experiments, tasks, policy):
    fields = ("revision", "effective_date", "ram_bytes", "vram_bytes", "swap_bytes",
              "cpu_quota", "max_workers", "gpu_qualification")
    insert(db, "resource_policy", [{k: policy[k] for k in fields}])
    require({t["study"] for t in tasks} == experiments.keys(), "Ledger does not cover all studies")
    states = {"ready", "in_progress", "waiting", "blocked", "pilot_verified", "complete", "not_promoted", "inconclusive"}
    for position, task in enumerate(tasks, 1):
        key = task["study"]
        require(task["prerequisites"] == references(experiments[key]["dependencies"]), f"Prerequisites of {key}")
        require(task["state"] in states, f"Unknown state for {key}")
        require(all(task[k].strip() for k in ("owner", "model", "acceptance", "next_action", "work_window")),
                f"Incomplete handoff for {key}")
        if task["state"] in {"pilot_verified", "complete", "not_promoted", "inconclusive"}:
            require(task["evidence"] and task.get("outcome"), f"Missing result or evidence for {key}")
        card = task.get("active_card", {})
        db.execute("INSERT INTO queue VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                   (position, key, task["work_window"], task["state"], task["next_action"], task["owner"],
                    task["model"], task["acceptance"],
                    *(card.get(k) for k in ("question", "baseline", "metrics", "falsifier", "device")),
                    task.get("outcome")))
        db.executemany("INSERT INTO study_evidence VALUES (?,?)", [(key, p) for p in task["evidence"]])


def populate(db):
    graph = reconcile()
    review = json.loads((ROOT / REVIEW).read_text())
    tasks = json.loads((ROOT / LEDGER).read_text())
    policy = json.loads((ROOT / POLICY).read_text())
    db.executescript((KB / "schema.sql").read_text())
    local_cards = review["experiments"]
    experiments = by_id([*graph["experiments"], *(card["experiment"] for card in local_cards)])
    dependencies = {key: references(card["dependencies"]) for key, card in experiments.items()}
    for key, required in dependencies.items():
        require(len(set(required)) == len(required) and set(required) <= experiments.keys(),
                f"Invalid prerequisites for {key}")
    list(TopologicalSorter(dependencies).static_order())
    local_sources = {s["url"] for s in review["sources"] if not s["url"].startswith("https://")}
    docs = {PLAN, LEDGER, POLICY, "research/workstation.md", "experiments/X-00/README.md", "experiments/X-01/README.md", "experiments/X-02/README.md",
            "experiments/X-02/families/README.md", "experiments/X-14/qualification/README.md",
            "experiments/X-09/README.md", "experiments/X-10/README.md", "experiments/X-11/README.md",
            "experiments/model-comparisons/README.md",
            "experiments/X-14/qualification/exploratory/README.md", "workflow/README.md",
            "source/" + NAMES["post-ar-experiment-plan.md"], *local_sources,
            *(card["origin"] for card in local_cards)}
    evidence = {p for t in tasks for p in t["evidence"]}
    require(all((ROOT / p).resolve().is_relative_to(ROOT) for p in evidence), "Evidence path outside Violet")
    require(all((ROOT / p).resolve().is_relative_to(ROOT) for p in docs), "Document path outside Violet")
    inputs = {ROOT / path for path in [*docs, REVIEW, *evidence]} | {SOURCE / n for n in [*NAMES.values(), "Post-AR Manifest.json"]}
    for path in sorted(inputs):
        data = path.read_bytes()
        relative = path.relative_to(ROOT).as_posix()
        digest = sha256(data).hexdigest()
        if relative in review["pinned_receipts"]:
            require(digest == review["pinned_receipts"][relative], f"Reviewed observation changed: {relative}")
        db.execute("INSERT INTO files VALUES (?,?,?)", (relative, len(data), digest))
        if relative in docs:
            db.execute("INSERT INTO documents VALUES (?,?)", (relative, data.decode()))
    db.execute("INSERT INTO metadata VALUES (?,?)", ("import_schema", json.dumps(graph["schema"])))
    db.execute("INSERT INTO metadata VALUES (?,?)", ("review_date", review["as_of"]))
    require(review["pinned_receipts"].keys() <= local_sources, "Reviewed observation missing from source registry")

    extra_sources = review["sources"]
    nodes = list(graph["nodes"])
    for source in extra_sources:
        nodes.append(dict(id=source["id"], type="Source", title=source["title"], domain="Sources",
                          epistemic=source["kind"], summary=source["scope"], source_ids=source["url"],
                          priority=None, status="indexed"))
    edges = list(graph["edges"])
    origins = {s["id"]: REVIEW for s in extra_sources}
    decision_entries = review.get("decisions", [])
    decisions = [*graph["decisions"], *(entry["decision"] for entry in decision_entries)]
    decision_ids = set(by_id(decisions))
    supersession = {}
    for entry in decision_entries:
        decision = entry["decision"]
        key = decision["id"]
        previous = entry.get("supersedes")
        require(previous is None or previous in decision_ids, f"Unknown superseded decision: {key}")
        supersession[key] = [previous] if previous else []
        require(date.fromisoformat(entry["as_of"]).isoformat() == entry["as_of"],
                f"Invalid decision date: {key}")
        require(entry["findings"], f"Decision lacks observations: {key}")
        origins[key] = REVIEW
        nodes.append(dict(id=key, type="Decision", title=decision["topic"], domain="Research",
                          epistemic="dated decision", summary=" ".join(
                              decision[k] for k in ("preferred", "rationale", "pivot_trigger")),
                          source_ids=";".join(entry["sources"]), priority=None, status=decision["status"]))
    list(TopologicalSorter(supersession).static_order())
    for card in local_cards:
        study = card["experiment"]
        key = study["id"]
        origins[key] = card["origin"]
        nodes.append(dict(id=key, type="Experiment", title=study["question"], domain="Research",
                          epistemic="proposed", summary=study["treatment"], source_ids=";".join(card["sources"]),
                          priority=study["priority"], status=study["status"]))
        for prerequisite in dependencies[key]:
            edge_id = f"V-REQ-{key}-{prerequisite}"
            origins[edge_id] = REVIEW
            edges.append(dict(id=edge_id, source=key, predicate="requires", target=prerequisite,
                              rationale="Prerequisite in the local study registry.", source_ids="",
                              epistemic="proposed"))
    for kind, rows in (("node", nodes), ("edge", edges), ("finding", review["findings"])):
        for row in rows:
            origin = REVIEW if kind == "finding" else origins.get(row["id"], IMPORT)
            db.execute("INSERT INTO records VALUES (?,?,?)", (row["id"], kind, origin))
    insert(db, "nodes", nodes)
    insert(db, "edges", edges)
    for table in ("claims", "roadmap", "hardware"):
        insert(db, table, graph[table])
    insert(db, "decisions", decisions)
    insert(db, "sources", graph["source_registry"] + extra_sources)
    insert(db, "experiments", list(experiments.values()))
    load_workflow(db, experiments, tasks, policy)

    citations = set()
    for row in [*nodes, *edges, *graph["claims"], *graph["hardware"]]:
        if row.get("type") != "Source":
            citations.update((row["id"], s) for s in references(row["source_ids"]))
    for finding in review["findings"]:
        key = finding["id"]
        db.execute("INSERT INTO findings VALUES (?,?,?,?,?)",
                   (key, finding["as_of"], finding["basis"], finding["statement"], finding["limitation"]))
        citations.update((key, s) for s in finding["sources"])
        db.executemany("INSERT INTO finding_subjects VALUES (?,?)", [(key, s) for s in finding["subjects"]])
    for entry in decision_entries:
        key = entry["decision"]["id"]
        db.execute("INSERT INTO decision_ledger VALUES (?,?,?)", (key, entry["as_of"], entry.get("supersedes")))
        db.executemany("INSERT INTO decision_findings VALUES (?,?)", [(key, f) for f in entry["findings"]])
    db.executemany("INSERT INTO citations VALUES (?,?)", sorted(citations))
    db.executescript("""
        INSERT INTO search
            SELECT n.id, n.type, printf('%s [%s; %s] %s %s. %s. %s', n.id,
                                        CASE WHEN r.origin LIKE 'source/%' THEN 'Drive snapshot' ELSE 'Local registry' END,
                                        n.epistemic, n.status,
                                        n.title, n.summary, n.source_ids)
            FROM nodes n JOIN records r ON r.id=n.id WHERE n.type NOT IN ('Claim','Experiment');
        INSERT INTO search
            SELECT id, 'Active study', printf('%s [%s] %s. %s. %s. Result: %s. Gate: %s. Next: %s. '
                || 'Policy %s: %d RAM bytes, %d VRAM bytes. CPU quota: %s.',
                id, current_position, family, question, work_window, coalesce(outcome,'No result recorded'),
                decision_gate, next_decision,
                policy_revision, ram_bytes, vram_bytes, coalesce(cpu_quota,'none')) FROM study_plan;
        INSERT INTO search
            SELECT id, 'Claim assessment', 'Imported verdict: ' || verdict || '. ' || assessment ||
               ' Implication: ' || implication || ' Proposition assessed: ' || statement FROM claims;
        INSERT INTO search
            SELECT e.id, 'Relationship', printf('%s [%s; %s] %s %s %s. %s. %s',
                e.id, CASE WHEN r.origin LIKE 'source/%' THEN 'Drive snapshot' ELSE 'Local registry' END,
                e.epistemic, e.source, e.predicate, e.target, e.rationale, e.source_ids)
            FROM edges e JOIN records r ON r.id=e.id;
        INSERT INTO search
            SELECT id, 'Finding', as_of || ' ' || basis || ' — ' || statement || ' Scope: ' || limitation FROM findings;
        INSERT INTO search(search) VALUES('integrity-check');
    """)
    check_integrity(db)
    require(db.execute("SELECT count(*) FROM records").fetchone() == db.execute("SELECT count(*) FROM search").fetchone(),
            "Search index membership mismatch")
    require(db.execute("SELECT count(*) FROM search WHERE body IS NULL OR trim(body)=''").fetchone()[0] == 0,
            "Search records must include text even when optional graph fields are empty")
    db.commit()


def check_integrity(db):
    require(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "SQLite integrity failure")
    require(db.execute("PRAGMA foreign_key_check").fetchall() == [], "Foreign key failure")


def compare(existing, expected):
    check_integrity(existing)
    schema_sql = "SELECT type, name, sql FROM sqlite_schema ORDER BY type, name"
    require(existing.execute(schema_sql).fetchall() == expected.execute(schema_sql).fetchall(), "Database schema drift")
    tables = expected.execute("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")
    for (table,) in tables:
        # Compare the FTS content through its public table. Shadow layouts vary by SQLite release.
        if table.startswith("search_"):
            continue
        query = f'SELECT * FROM "{table}"'
        actual = set(existing.execute(query))
        wanted = set(expected.execute(query))
        require(actual == wanted and existing.execute(f'SELECT count(*) FROM "{table}"').fetchone()[0] == len(wanted),
                f"Database differs from inputs in {table}")
    for term in ("planning", "allocation", "supported", "benchmark"):
        query = "SELECT id FROM search WHERE search MATCH ? ORDER BY id"
        require(existing.execute(query, (term,)).fetchall() == expected.execute(query, (term,)).fetchall(),
                f"Search differs for {term}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="reconcile inputs and verify the existing index read-only")
    args = parser.parse_args()
    if args.check:
        expected = sqlite3.connect(":memory:")
        try:
            populate(expected)
            existing = sqlite3.connect(OUTPUT.as_uri() + "?mode=ro", uri=True)
            try:
                compare(existing, expected)
            finally:
                existing.close()
        finally:
            expected.close()
        print("Verified snapshot replicas, provenance, dependency graphs and the current SQLite index.")
    else:
        with TemporaryDirectory(dir=KB) as work:
            stage = Path(work) / OUTPUT.name
            db = sqlite3.connect(stage)
            try:
                populate(db)
            finally:
                db.close()
            os.replace(stage, OUTPUT)
        print(f"Built {OUTPUT.name} from reconciled local sources.")


if __name__ == "__main__":
    main()
