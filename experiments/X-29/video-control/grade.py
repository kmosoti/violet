"""Measure two frozen class predictions per validation clip."""

from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from statistics import median


ARMS = {"video", "frame_7_repeated"}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("predictions", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    keys_raw = args.inputs.read_bytes()
    predictions_raw = args.predictions.read_bytes()
    keys = {row["id"]: row["label"] for row in json.loads(keys_raw)}
    rows = [json.loads(line) for line in predictions_raw.splitlines()]
    expected = {(key, arm) for key in keys for arm in ARMS}
    by_pair = {(row["id"], row["mode"]): row for row in rows}
    if len(keys) != 4 or expected != by_pair.keys() or len(by_pair) != len(rows):
        raise ValueError("four clips with two paired predictions are required")
    counts = {arm: Counter(clips=len(keys), top1=0, top5=0) for arm in ARMS}
    time = {arm: [] for arm in ARMS}
    for (key, arm), row in by_pair.items():
        predicted = row["predicted"]
        counts[arm]["top1"] += predicted[0] == keys[key]
        counts[arm]["top5"] += keys[key] in predicted
        time[arm].append(row["elapsed_ns"] / 1e9)
    summary = {
        "counts": counts,
        "worker_decision_wall_s_by_arm": {arm: [min(s), median(s), max(s)] for arm, s in time.items()},
        "peak_rss_kib": max(row["peak_rss_kib"] for row in rows),
        "different_encoder_feature_pairs": sum(by_pair[key, "video"]["feature_sha256"] !=
                                                 by_pair[key, "frame_7_repeated"]["feature_sha256"] for key in keys),
        "different_top1_prediction_pairs": sum(by_pair[key, "video"]["predicted"][0] !=
                                               by_pair[key, "frame_7_repeated"]["predicted"][0] for key in keys),
        "keys_sha256": sha256(keys_raw).hexdigest(),
        "predictions_sha256": sha256(predictions_raw).hexdigest(),
    }
    with args.output.open("x") as outfile:
        json.dump(summary, outfile, sort_keys=True, indent=2)
        outfile.write("\n")


if __name__ == "__main__":
    main()
