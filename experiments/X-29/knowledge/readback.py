#!/usr/bin/env python3
"""Verify Violet's released claims and their exact snapshots through research-kb."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def sha(data):
    return hashlib.sha256(data).hexdigest()


def check(condition, message):
    if not condition:
        raise ValueError(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--db", type=Path, required=True)
    parser.add_argument("--vault", type=Path, required=True)
    parser.add_argument("--principal", default="codex")
    args = parser.parse_args()
    command = [str(args.cli.resolve()), "--db", str(args.db.resolve()),
               "--principal", args.principal, "--hosted"]

    def read(*words):
        return json.loads(subprocess.check_output([*command, *words], text=True))

    def fetch(identifier):
        items = read("fetch", identifier)["items"]
        check(len(items) == 1 and items[0]["id"] == identifier,
              f"unexpected record for {identifier}")
        return items[0]

    receipt = []
    catalog = json.loads(args.manifest.read_bytes())
    check(bool(catalog["claims"]), "empty publication")
    claim_ids = [entry["id"] for entry in catalog["claims"]]
    check(len(claim_ids) == len(set(claim_ids)), "duplicate claim ID")
    for entry in catalog["claims"]:
        record = fetch(entry["id"])
        claim = record["claim"]
        check(claim["disposition"] == "reviewed" and claim["support"] == "current",
              f"claim {entry['id']} is ineligible")
        check(claim["text"] == entry["text"] and claim["reviewed_by"] == entry["reviewer"],
              "claim wording or reviewer changed")
        check(claim["evidence"] and sorted(claim["evidence"]) == sorted(entry["evidence"]),
              "claim evidence changed")
        checked_sources = []
        for evidence_id in claim["evidence"]:
            item = fetch(evidence_id)
            evidence = item["evidence"]
            binding = entry["evidence"][evidence_id]
            check(evidence["path"] == binding["path"], "unexpected evidence path")
            source = (args.vault / evidence["path"]).resolve()
            check(source.is_relative_to(args.vault.resolve()), "source outside vault")
            original = source.read_bytes()
            check(sha(original) == binding["sha256"] == item["observation"]["content_hash"],
                  f"snapshot changed for {source.name}")
            captured = original[evidence["byte_start"]:evidence["byte_end"]]
            check(captured == item["text"].encode(), f"capture mismatch for {evidence_id}")
            checked_sources.append(evidence_id)
        result = read("context", entry["query"], "--limit", "20")
        visible = {item["id"] for item in result["items"]}
        check(entry["id"] in visible, f"claim absent from normal context: {entry['id']}")
        receipt.append({"claim": entry["id"], "evidence": checked_sources,
                        "snapshot_id": result["snapshot_id"], "policy_id": result["policy_id"]})
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
