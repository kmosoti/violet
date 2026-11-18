#!/usr/bin/env python3
"""Run the fixed X-16 development grid and select the single registered decision."""

import argparse
from fractions import Fraction
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic_ns

from fixtures import digest, pool_manifest, read_rows, truth_table, write_json, write_rows
from replay import ACCEPTED, Checker, SCORER_DIR, data_hash, load_boundary, manifest, search, top_one

ARMS = ("fixed", "examples", "frequency", "lookup", "unary", "pairwise", "nonlinear")
ENERGIES = frozenset(ARMS[4:])
STRATA = ("matched", "shift")
RIDGES = ("0.001", "0.01")
SEED = "11"
PREFIX_PER_STRATUM = 8
GRID = {arm: RIDGES if arm in ENERGIES else ("0",) for arm in ARMS}


def config_name(arm, ridge):
    return f"{arm}-{ridge}"


def configs():
    return [(arm, ridge) for arm in ARMS for ridge in GRID[arm]]


def rank_parity(cases, pools, predictions, arm):
    for row, frozen, ranked in zip(read_rows(cases), read_rows(pools), read_rows(predictions), strict=True):
        if row["id"] != frozen["id"] or row["id"] != ranked["id"] or pool_manifest(row) != frozen:
            raise ValueError("ranking and public proposal manifest disagree")
        if ranked["status"] != ACCEPTED:
            continue
        order = ranked["prediction"]
        if sorted(order) != frozen["pool"]:
            raise ValueError("ranker prediction did not cover the common typed pool")
        if arm == "fixed":
            if order != frozen["tie_order"]:
                raise ValueError("fixed arm differs from frozen digest order")
            continue
        case = row["case"]
        indices = [(example["x"] + 4) * 9 + example["y"] + 4 for example in case["public_examples"]]
        expected = [example["value"] for example in case["public_examples"]]
        errors = []
        for bits in order:
            output = truth_table(case["ast"], case["choices"], bits)
            errors.append(sum(output[index] != value for index, value in zip(indices, expected, strict=True)))
        if errors != sorted(errors):
            raise ValueError(f"{arm} violated the first key of public-example mismatch count")
        if arm == "examples":
            tie = {value: index for index, value in enumerate(frozen["tie_order"])}
            if list(zip(errors, map(tie.get, order))) != sorted(zip(errors, map(tie.get, order))):
                raise ValueError("example arm differs from the common digest tie-break")


def fit_rank(boundary, runner, data, binary, output):
    import candidate_build

    assert Path(candidate_build.__file__).parent == boundary.resolve()
    output.mkdir(mode=0o700)
    cases = data / "dev-public.jsonl"
    pools = data / "dev-pools.jsonl"
    manifest(cases, pools)
    order = json.loads((data / "train-fit-order.json").read_bytes())
    if digest(order["orders"]) != order["orders_sha256"]:
        raise ValueError("training order matrix digest differs")
    for arm, ridge in configs():
        project = output / config_name(arm, ridge)
        project.mkdir(mode=0o700)
        input_name = "empty-train.jsonl" if arm in ("fixed", "examples") else "train-labels.jsonl"
        started = monotonic_ns()
        try:
            candidate_build.fit(binary, data / input_name, project / "fit", 300.0, [arm, SEED, ridge])
        except subprocess.TimeoutExpired:
            failed_fit(project, cases, "timeout", monotonic_ns() - started)
            continue
        except ValueError as error:
            if not str(error).startswith("candidate command failed") or "bwrap:" in str(error):
                raise
            failed_fit(project, cases, "candidate_error", monotonic_ns() - started, str(error))
            continue
        model_path = project / "fit/model.json"
        model = json.loads(model_path.read_bytes())
        count = 0 if input_name == "empty-train.jsonl" else 512
        expected_order = "" if count == 0 else order["order_sha256"][SEED]
        if (model["training_order_sha256"] != expected_order or model["training_roots"] != count
                or model["arm"] != arm or model["seed"] != int(SEED) or model["ridge"] != float(ridge)):
            raise ValueError("model fit does not match the registered grid")
        rank_start = monotonic_ns()
        runner.evaluate("repair", binary, model_path, cases, project / "rank")
        rank_elapsed = monotonic_ns() - rank_start
        rank_parity(cases, pools, project / "rank/predictions.jsonl", arm)
        fit = json.loads((project / "fit/identity.json").read_bytes())
        write_json(project / "config.json", {
            "arm": arm, "ridge": ridge, "fit_ns": fit["elapsed_ns"], "rank_ns": rank_elapsed,
            "parameters": len(model["weights"]), "grammar_counts": len(model["counts"]["grammar"]),
            "lookup_contexts": len(model["counts"]["lookup"]), "rank_sha256": data_hash(project / "rank/predictions.jsonl"),
        })


def failed_fit(project, cases, status, elapsed, diagnostic=None):
    rank = project / "rank"
    rank.mkdir(mode=0o700)
    predictions = rank / "predictions.jsonl"
    write_rows(predictions, (
        {"id": row["id"], "status": status, "prediction": None} for row in read_rows(cases)
    ))
    write_json(project / "config.json", {
        "fit_failure": status, "fit_ns": elapsed, "diagnostic": diagnostic, "parameters": None,
        "rank_sha256": data_hash(predictions),
    })


def part(rows, name):
    used = dict.fromkeys(STRATA, 0)
    for row in rows:
        stratum = row["stratum"]
        prefix = used[stratum] < PREFIX_PER_STRATUM
        used[stratum] += 1
        if prefix == (name == "prefix"):
            yield row["id"]
    if set(used.values()) != {64}:
        raise ValueError("development release must have 64 roots per stratum")


def subset(path, selected, target):
    rows = [row for row in read_rows(path) if row["id"] in selected]
    if len(rows) != len(selected):
        raise ValueError("missing cases in requested score partition")
    write_rows(target, rows)
    return target


def grade(mode, checker, runner, data, ranks, binary, output, partition, grid):
    output.mkdir(mode=0o700)
    oracle = data / "dev-oracle.jsonl"
    public = data / "dev-public.jsonl"
    pools = data / "dev-pools.jsonl"
    manifest(public, pools)
    selected = set(part(read_rows(oracle), partition))
    receipts = {}
    for arm, ridge in grid:
        name = config_name(arm, ridge)
        project = ranks / name
        output_path = output / f"{name}.jsonl"
        prediction = project / "rank/predictions.jsonl"
        config = json.loads((project / "config.json").read_bytes())
        if config["rank_sha256"] != data_hash(prediction):
            raise ValueError("frozen candidate prediction digest changed before grading")
        started = monotonic_ns()
        with TemporaryDirectory(dir=output) as raw:
            scratch = Path(raw)
            part_cases = subset(public, selected, scratch / "public.jsonl")
            part_oracle = subset(oracle, selected, scratch / "oracle.jsonl")
            part_pred = subset(prediction, selected, scratch / "predictions.jsonl")
            if mode == "top":
                top_one(checker, part_cases, part_oracle, part_pred, output_path)
            elif "fit_failure" not in config:
                search(checker, runner, binary, project / "fit/model.json", part_cases, part_oracle, part_pred, output_path)
            else:
                from replay import failure
                write_rows(output_path, (failure({"id": row["id"], "stratum": row["stratum"]},
                                                 config["fit_failure"], None)
                                         for row in read_rows(part_oracle)))
        if config["rank_sha256"] != data_hash(prediction):
            raise ValueError("frozen candidate prediction digest changed during grading")
        receipts[name] = {
            "elapsed_ns": monotonic_ns() - started, "output_sha256": data_hash(output_path),
            "rank_sha256": config["rank_sha256"], "roots": len(selected),
        }
        write_json(output / f"{name}.receipt.json", receipts[name])
    write_json(output / "identity.json", {
        "mode": mode, "part": partition, "rustc": checker.version, "receipts": receipts,
        "public_sha256": data_hash(public), "oracle_sha256": data_hash(oracle), "pool_sha256": data_hash(pools),
    })


def pooled(path_prefix, path_rest, name):
    rows = read_rows(path_prefix / f"{name}.jsonl") + read_rows(path_rest / f"{name}.jsonl")
    if len(rows) != 128 or len({row["id"] for row in rows}) != 128:
        raise ValueError("scoring partitions are incomplete or overlap")
    if any(sum(row["stratum"] == stratum for row in rows) != 64 for stratum in STRATA):
        raise ValueError("score denominator differs from registered development split")
    return rows


def weighted(rows, key):
    estimates = []
    for stratum in STRATA:
        group = [row[key] for row in rows if row["stratum"] == stratum]
        estimates.append(Fraction(sum(group), len(group)))
    return sum(estimates) / len(estimates)


def ridge_selection(prefix, rest):
    selected = {}
    for arm in ARMS:
        selected[arm] = max(GRID[arm], key=lambda ridge: (
            weighted(pooled(prefix, rest, config_name(arm, ridge)), "pass_at_1"), Fraction(ridge)
        ))
    return selected


def projection(directory, mode):
    identity = json.loads((directory / "identity.json").read_bytes())
    remaining = {
        name: (receipt["elapsed_ns"] * (128 - receipt["roots"]) / receipt["roots"]) / 1e9
        for name, receipt in identity["receipts"].items()
    }
    return {
        "unmeasured_roots_per_configuration": 128 - 2 * PREFIX_PER_STRATUM,
        "method": "Scale each configuration's complete balanced timed prefix by remaining roots.",
        "remaining_seconds": remaining, "remaining_total_seconds": sum(remaining.values()),
        "endpoint": mode, "identity_sha256": data_hash(directory / "identity.json"),
    }


def choose(metrics):
    simpler = {arm: ARMS[:ARMS.index(arm)] for arm in ("pairwise", "nonlinear")}
    accuracy, cost, contrasts = [], [], {}
    quality_keys = ("pass_at_1", "solved")
    cost_keys = ("capped_checks", "capped_elapsed_ns")

    def compare_quality(arm, control):
        return all(abs(metrics[arm][key] - metrics[control][key]) <= Fraction(1, 50) for key in quality_keys)

    def saving(arm, control, key):
        return 1 - metrics[arm][key] / metrics[control][key]

    for arm, required in (("pairwise", "unary"), ("nonlinear", "pairwise")):
        primary = min(simpler[arm], key=lambda name: (
            -metrics[name]["pass_at_1"], metrics[name]["capped_elapsed_ns"], ARMS.index(name)
        ))
        controls = tuple(dict.fromkeys((primary, required)))
        gain = min(metrics[arm]["pass_at_1"] - metrics[control]["pass_at_1"] for control in controls)
        consideration = {"primary": primary, "mechanistic": required, "minimum_accuracy_gain": float(gain)}
        contrasts[arm] = consideration
        if gain >= Fraction(1, 20):
            accuracy.append((arm, controls, gain))
        peers = [control for control in simpler[arm] if compare_quality(arm, control)]
        if not peers:
            continue
        cheapest = [min(peers, key=lambda name: (metrics[name][key], ARMS.index(name))) for key in cost_keys]
        expanded = tuple(dict.fromkeys((*controls, *cheapest)))
        minimum = min(saving(arm, control, key) for control in expanded for key in cost_keys)
        consideration.update(cost_controls=expanded, minimum_cost_saving=float(minimum))
        if minimum >= Fraction(1, 5) and all(compare_quality(arm, control) for control in expanded):
            cost.append((arm, expanded, minimum))
    if accuracy:
        ordered = sorted(accuracy, key=lambda row: (-row[2], metrics[row[0]]["capped_elapsed_ns"], ARMS.index(row[0])))
        return "accuracy", ordered[0], contrasts
    if cost:
        ordered = sorted(cost, key=lambda row: (-row[2], ARMS.index(row[0])))
        return "cost", ordered[0], contrasts
    return "none", None, contrasts


def selection(ranks, top_dirs, search_dirs):
    ridge = ridge_selection(*top_dirs)
    arms = {}
    contrasts_data = {}
    invalid = 0
    for arm in ARMS:
        name = config_name(arm, ridge[arm])
        top = pooled(*top_dirs, name)
        checked = pooled(*search_dirs, name)
        if {row["id"]: row["stratum"] for row in top} != {row["id"]: row["stratum"] for row in checked}:
            raise ValueError("search and standalone scoring populations differ")
        metrics = {"pass_at_1": weighted(top, "pass_at_1")}
        metrics.update({key: weighted(checked, key) for key in ("solved", "capped_checks", "capped_elapsed_ns")})
        contrasts_data[arm] = metrics
        rank_rows = read_rows(ranks / name / "rank/predictions.jsonl")
        arm_invalid = sum(row["status"] == "invalid_output" for row in rank_rows) + sum(
            row.get("rank_status") == "invalid_output" or row["reason"] == "startup_error" for row in checked
        )
        invalid += arm_invalid
        timings = ranks / name / "rank/timing.jsonl"
        latencies = sorted([row["elapsed_ns"] for row in read_rows(timings)]) if timings.is_file() else []
        arms[arm] = {
            **{key: float(value) for key, value in metrics.items()}, "ridge": ridge[arm],
            "fit": json.loads((ranks / name / "config.json").read_bytes()),
            "invalid_outputs": arm_invalid, "rank_timeouts": sum(row["status"] == "timeout" for row in rank_rows),
            "search_timeouts": sum(row["reason"] in ("deadline", "timeout", "startup_timeout") for row in checked),
            "rank_p50_ns": latencies[(len(latencies) - 1) // 2] if latencies else None,
            "rank_p95_ns": latencies[(len(latencies) * 95 + 99) // 100 - 1] if latencies else None,
            "standalone_compile_successes": sum(row["check"] is not None and row["check"]["compiled"] for row in top),
            "strata": {stratum: {
                "roots": sum(row["stratum"] == stratum for row in top),
                "pass_at_1": sum(row["pass_at_1"] for row in top if row["stratum"] == stratum) / 64,
                "solved": sum(row["solved"] for row in checked if row["stratum"] == stratum) / 64,
            } for stratum in STRATA},
        }
    endpoint, winner, contrasts = choose(contrasts_data)
    return {
        "decision": "pending_independent_and_resource_gates" if winner and not invalid else "stop_before_confirmation",
        "endpoint": endpoint if not invalid else "none", "arms": arms, "contrasts": contrasts,
        "nomination": {"arm": winner[0], "controls": winner[1], "minimum_gain": float(winner[2])}
        if winner and not invalid else None,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--boundary", type=Path, default=SCORER_DIR)
    commands = parser.add_subparsers(dest="mode", required=True)
    fit = commands.add_parser("fit-rank")
    for key in ("data", "binary", "output"):
        fit.add_argument(key, type=Path)
    for mode in ("top", "search"):
        stage = commands.add_parser(mode)
        for key in ("data", "ranks", "binary", "output"):
            stage.add_argument(key, type=Path)
        stage.add_argument("partition", choices=("prefix", "rest"))
        if mode == "search":
            stage.add_argument("top", type=Path, nargs=2)
    select = commands.add_parser("select")
    select.add_argument("ranks", type=Path)
    select.add_argument("output", type=Path)
    select.add_argument("--top", type=Path, nargs=2, required=True)
    select.add_argument("--search", type=Path, nargs=2, required=True)
    args = parser.parse_args()
    if args.mode == "select":
        write_json(args.output, selection(args.ranks, args.top, args.search))
        return
    runner, offline = load_boundary(args.boundary)
    if args.mode == "fit-rank":
        fit_rank(args.boundary, runner, args.data, args.binary, args.output)
        return
    if args.mode == "top":
        grid = configs()
    else:
        grid = list(ridge_selection(*args.top).items())
    grade(args.mode, Checker(offline), runner, args.data, args.ranks, args.binary, args.output, args.partition, grid)
    if args.partition == "prefix":
        write_json(args.output / "projection.json", projection(args.output, args.mode))


if __name__ == "__main__":
    main()
