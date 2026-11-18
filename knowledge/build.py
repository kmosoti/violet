"""Reconcile Violet's local evidence and build or verify the offline SQLite index."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sqlite3
from tempfile import TemporaryDirectory

from snapshot import NAMES, SOURCE, reconcile, references, require

ROOT = SOURCE.parent
KB = ROOT / "knowledge"
OUTPUT = KB / "violet.sqlite3"
IMPORT = "source/" + NAMES["post-ar-kb.json"]
REVIEW = "knowledge/review.json"
PLAN = "experiments/README.md"
CARD = "experiments/X-14/README.md"


def insert(db, table, rows):
    if rows:
        fields = list(rows[0])
        columns = ", ".join(fields)
        params = ", ".join(":" + field for field in fields)
        db.executemany(f"INSERT INTO {table} ({columns}) VALUES ({params})", rows)


def load_queue(db, experiments):
    rows = []
    for line in (ROOT / PLAN).read_text().splitlines():
        if not line.startswith("| "):
            continue
        fields = [f.strip() for f in line.strip("|").split("|")]
        match = re.fullmatch(r"(X-\d+)|\[(X-\d+)\]\([^)]+\)", fields[0])
        if not match:
            continue
        key = match[1] or match[2]
        _, prerequisite_text, window, current, decision = fields
        listed = [] if prerequisite_text == "None" else prerequisite_text.split(", ")
        require(listed == references(experiments[key]["dependencies"]), f"Revised prerequisites for {key}")
        rows.append((len(rows) + 1, key, window, current, decision))
    require({r[1] for r in rows} == experiments.keys(), "Run order does not cover all studies")
    db.executemany("INSERT INTO queue VALUES (?,?,?,?,?)", rows)


def populate(db):
    graph = reconcile()
    review = json.loads((ROOT / REVIEW).read_text())
    db.executescript((KB / "schema.sql").read_text())
    local_sources = {s["url"] for s in review["sources"] if not s["url"].startswith("https://")}
    docs = {PLAN, CARD, "experiments/X-00/README.md", "experiments/X-02/README.md",
            "source/" + NAMES["post-ar-experiment-plan.md"], *local_sources}
    inputs = {ROOT / path for path in [*docs, REVIEW]} | {SOURCE / n for n in [*NAMES.values(), "Post-AR Manifest.json"]}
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
    extra_study = review["experiment"]
    study_sources = "V-H2;V-H2-CODE;V-GRAG"
    nodes = list(graph["nodes"])
    for source in extra_sources:
        nodes.append(dict(id=source["id"], type="Source", title=source["title"], domain="Sources",
                          epistemic=source["kind"], summary=source["scope"], source_ids=source["url"],
                          priority=None, status="indexed"))
    nodes.append(dict(id=extra_study["id"], type="Experiment", title=extra_study["question"], domain="Research",
                      epistemic="proposed", summary=extra_study["treatment"], source_ids=study_sources,
                      priority=extra_study["priority"], status=extra_study["status"]))
    origins = {s["id"]: REVIEW for s in extra_sources} | {extra_study["id"]: CARD}
    for kind, rows in (("node", nodes), ("edge", graph["edges"]), ("finding", review["findings"])):
        for row in rows:
            origin = REVIEW if kind == "finding" else origins.get(row["id"], IMPORT)
            db.execute("INSERT INTO records VALUES (?,?,?)", (row["id"], kind, origin))
    insert(db, "nodes", nodes)
    for table in ("edges", "claims", "decisions", "roadmap", "hardware"):
        insert(db, table, graph[table])
    insert(db, "sources", graph["source_registry"] + extra_sources)
    experiments = {r["id"]: r for r in [*graph["experiments"], extra_study]}
    insert(db, "experiments", list(experiments.values()))
    load_queue(db, experiments)

    citations = set()
    for row in [*nodes, *graph["edges"], *graph["claims"], *graph["hardware"]]:
        if row.get("type") != "Source":
            citations.update((row["id"], s) for s in references(row["source_ids"]))
    for finding in review["findings"]:
        key = finding["id"]
        db.execute("INSERT INTO findings VALUES (?,?,?,?,?)",
                   (key, finding["as_of"], finding["basis"], finding["statement"], finding["limitation"]))
        citations.update((key, s) for s in finding["sources"])
        db.executemany("INSERT INTO finding_subjects VALUES (?,?)", [(key, s) for s in finding["subjects"]])
    db.executemany("INSERT INTO citations VALUES (?,?)", sorted(citations))
    db.executescript("""
        INSERT INTO search
            SELECT n.id, n.type, printf('%s [%s] %s %s. %s. %s', n.id, n.epistemic, n.status,
                                        n.title, n.summary, n.source_ids)
            FROM nodes n WHERE n.type != 'Claim';
        INSERT INTO search
            SELECT id, 'Claim assessment', 'Imported verdict: ' || verdict || '. ' || assessment ||
               ' Implication: ' || implication || ' Proposition assessed: ' || statement FROM claims;
        INSERT INTO search
            SELECT id, 'Relationship', printf('%s [%s] %s %s %s. %s. %s',
                id, epistemic, source, predicate, target, rationale, source_ids) FROM edges;
        INSERT INTO search
            SELECT id, 'Finding', basis || ' — ' || statement || ' Scope: ' || limitation FROM findings;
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
    for term in ("planning", "allocation", "supported"):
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
