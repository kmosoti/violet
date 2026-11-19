"""Bind preregistered public blocks, independently scored evidence and Astra decisions."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re
import subprocess
import sys

from archive import digest, encode, locked, put, read

HERE = Path(__file__).resolve().parent
PROTOCOL = HERE / "protocol.json"
STAGES = ("qualification", "dev-01", "dev-02", "bounded", "humanevalfix", "swe")
NAME = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{0,95}\Z")


class Pending(Exception):
    pass


def rows(path):
    return [json.loads(line) for line in Path(path).read_bytes().splitlines()]


def record_path(archive, stage, kind):
    return archive / "records" / f"{stage}.{kind}.json"


def save_record(archive, stage, kind, data):
    return put(record_path(archive, stage, kind), encode({
        "record_id": f"composite-v1.{stage}.{kind}", "stage": stage, "kind": kind, **data}))


def publish(archive, record):
    result = subprocess.run([HERE / "fabric/report", archive, record], check=False)
    if result.returncode == 2:
        raise Pending(f"awaiting Fabric projection for {record.name}")
    if result.returncode:
        raise ValueError(f"Fabric reporter failed for {record.name}, exit {result.returncode}")


def freeze(archive, stage, revision, arms, prior=None):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("source revision must be an immutable Git commit")
    if not arms or len(set(arms)) != len(arms) or any(not NAME.fullmatch(a) for a in arms):
        raise ValueError("expected distinct, named arms")
    spec = read(PROTOCOL)
    public = archive / "public" / f"{stage}.jsonl"
    if not public.exists():
        raise Pending(f"missing public cohort for {stage}")
    cohort = rows(public)
    ids = [r["id"] for r in cohort]
    if not ids or any(not isinstance(i, str) or not NAME.fullmatch(i) for i in ids) or len(set(ids)) != len(ids):
        raise ValueError("invalid or repeated case IDs in preregistration")
    if stage.startswith("dev-") and len(ids) != spec["public_block_size"]:
        raise ValueError("development requires exactly 16 paired cases")
    if stage == "bounded" and len(ids) != spec["bounded_confirmation_cases"]:
        raise ValueError("bounded confirmation requires 88 fresh cases")
    if stage in ("humanevalfix", "swe") and len(ids) > spec["luna_calls"][stage]:
        raise ValueError("public transfer cohort exceeds its allowance")
    prediction = {
        "protocol_sha256": digest(PROTOCOL.read_bytes()), "source_revision": revision,
        "public_sha256": digest(public.read_bytes()), "n": len(ids), "arms": sorted(arms),
        "assumption": spec["assumption"], "prediction": spec["prediction"], "rival": spec["rival"],
        "falsifier": spec["development_gate"]}
    if prior:
        prediction["previous_decision_sha256"] = digest(prior.read_bytes())
        directive = read(prior)["decision"]
        prediction["next_test"] = directive["next_test"]
        prediction["expected_observations"] = directive["predicted_observations"]
    prereg = archive / "cohorts" / f"{stage}.json"
    put(prereg, encode({"ids": ids, **prediction}))
    return save_record(archive, stage, "prediction", prediction)


def previous(archive, stage):
    index = STAGES.index(stage)
    if not index:
        return None
    prior = record_path(archive, STAGES[index - 1], "decision")
    if not prior.exists():
        raise Pending(f"awaiting prior review {prior.name}")
    action = read(prior)["decision"]["decision"]
    if action == "stop" or (stage in ("bounded", "humanevalfix", "swe") and action == "inconclusive"):
        raise Pending(f"preceding stage closed as {action}")
    return prior


def collect(archive, stage, score_file):
    prereg_path = archive / "cohorts" / f"{stage}.json"
    prereg = read(prereg_path)
    public = archive / "public" / f"{stage}.jsonl"
    if digest(public.read_bytes()) != prereg["public_sha256"]:
        raise ValueError("public cohort changed since registration")
    ids, arms = prereg["ids"], prereg["arms"]
    scored = {}
    for row in rows(score_file):
        ident = row["id"]
        if ident not in ids or ident in scored or not isinstance(row["group"], str) or not row["group"]:
            raise ValueError("unexpected, ungrouped or repeated score row")
        actual = set(row["arms"])
        if actual - set(arms):
            raise ValueError("unregistered arm in scored results")
        if set(arms) - actual:
            raise Pending(f"incomplete paired outcome for {ident}")
        scored[ident] = row
    if len(scored) != len(ids):
        raise Pending(f"received {len(scored)} of {len(ids)} paired cases")
    totals = {name: Counter() for name in arms}
    disagreement = []
    for index, ident in enumerate(ids):
        row = scored[ident]
        first, covered = [], []
        for name in arms:
            result = row["arms"][name]
            if result.get("attempted") is False:
                raise Pending(f"missing terminal attempt for {ident}/{name}")
            top, any_valid = result["first"], result["covered"]
            if type(top) is not bool or type(any_valid) is not bool or top and not any_valid:
                raise ValueError("invalid first-fix or coverage measurement")
            elapsed = result.get("elapsed_ms") if result.get("elapsed_available", True) else None
            if elapsed is not None and (type(elapsed) not in (int, float) or not math.isfinite(elapsed) or elapsed < 0):
                raise ValueError("invalid elapsed time")
            tally = totals[name]
            tally["first"] += top
            tally["covered"] += any_valid
            tally["timed"] += elapsed is not None
            tally["elapsed_ms"] += elapsed or 0
            if top:
                first.append(name)
            if any_valid:
                covered.append(name)
        # Use arm indexes to keep the sanitized Fabric record small on repository cohorts.
        disagreement.append([index, [arms.index(a) for a in first], [arms.index(a) for a in covered]])
    aggregate = {}
    for name, tally in totals.items():
        n = tally["covered"]
        aggregate[name] = {**tally, "missed_by_selector": n - tally["first"],
                           "first_given_valid": tally["first"] / n if n else None}
    raw = Path(score_file).read_bytes()
    put(archive / "graded" / f"{stage}.jsonl", raw)
    return save_record(archive, stage, "observation", {
        "prediction_sha256": digest(record_path(archive, stage, "prediction").read_bytes()),
        "score_sha256": digest(raw), "paired_cases": len(ids), "groups": len({r["group"] for r in scored.values()}),
        "arms": arms, "aggregate": aggregate, "paired_first_and_coverage": disagreement})


def review(archive, stage, packet):
    decision = record_path(archive, stage, "decision")
    if decision.exists():
        if read(decision)["observation_sha256"] != digest(packet.read_bytes()):
            raise ValueError("decision was made against a different observation")
        return decision
    prediction = record_path(archive, stage, "prediction")
    evidence = {"campaign": "composite-v1", "stage": stage, "preregistration": read(prediction),
                "evidence": read(packet), "evidence_sha256": digest(packet.read_bytes()),
                "allowed_pivot": read(PROTOCOL)["pivot"]}
    request = put(archive / "reviews" / f"{stage}.input.json", encode(evidence))
    response = archive / "reviews" / f"{stage}.output.json"
    if not response.exists():
        proc = subprocess.run([HERE / "providers/review", request, response], check=False)
        if proc.returncode:
            raise Pending(f"Astra review unavailable, exit {proc.returncode}")
    result = read(response)
    if (result.get("model") != "gpt-6.2-astra" or result.get("reasoning_effort", result.get("effort")) != "xhigh"
            or result.get("status") != "completed" or result.get("input_sha256") != digest(request.read_bytes())):
        raise ValueError("unexpected reviewer identity")
    data = result["result"]
    if data["decision"] not in {"proceed", "revise", "stop", "inconclusive"}:
        raise ValueError("invalid research decision")
    for key in ("assumption", "rival_explanation", "next_test", "predicted_observations", "summary", "evidence", "limitations"):
        if not isinstance(data.get(key), (str, list)) or not data[key]:
            raise ValueError(f"review lacks {key}")
    return save_record(archive, stage, "decision", {
        "observation_sha256": digest(packet.read_bytes()), "request_sha256": digest(request.read_bytes()),
        "provider_receipt_sha256": digest(response.read_bytes()), "decision": data})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("archive", type=Path)
    subs = p.add_subparsers(dest="cmd", required=True)
    reg = subs.add_parser("register")
    reg.add_argument("stage", choices=STAGES)
    reg.add_argument("revision")
    reg.add_argument("arms", nargs="+")
    finish = subs.add_parser("review")
    finish.add_argument("stage", choices=STAGES)
    finish.add_argument("scores", type=Path)
    subs.add_parser("status")
    args = p.parse_args()
    archive = args.archive.resolve()
    with locked(archive):
        if args.cmd == "status":
            print(json.dumps({s: [k for k in ("prediction", "observation", "decision")
                                  if record_path(archive, s, k).exists()] for s in STAGES}))
        elif args.cmd == "register":
            prior = previous(archive, args.stage)
            if prior:
                publish(archive, prior)
            publish(archive, freeze(archive, args.stage, args.revision, args.arms, prior))
        else:
            publish(archive, record_path(archive, args.stage, "prediction"))
            packet = collect(archive, args.stage, args.scores)
            publish(archive, packet)
            publish(archive, review(archive, args.stage, packet))


if __name__ == "__main__":
    try:
        main()
    except Pending as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(2)
    except (OSError, ValueError, KeyError, TypeError) as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(1)
