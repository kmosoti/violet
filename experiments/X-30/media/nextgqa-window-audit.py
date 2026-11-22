#!/usr/bin/env python3
"""Measure localization limits of fixed observation windows on official validation labels."""

import argparse
from collections import Counter
import csv
from decimal import Decimal
from fractions import Fraction
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path


INPUTS = {
    "questions": "ac5a1eb1d6dee9cd84ab7f9c94ab345b2404646f24b79ac182cd2aa9e2d424c1",
    "locations": "4feb23e53102cb2d4779e857ff8f9fd9b552fc38435621406b2ed9b0bf76204b",
}
GRID_MS = (1000, 2000, 4000, 5000, 8000, 16000, 30000)
SCHEDULES = {f"{width // 1000}s_grid": ((width, width),) for width in GRID_MS}
SCHEDULES.update({"8s_half_stride": ((8000, 4000),),
                  "16s_half_stride": ((16000, 8000),),
                  "4s_16s_grids": ((4000, 4000), (16000, 16000))})


def milliseconds(seconds):
    converted = seconds * 1000
    if converted != int(converted):
        raise ValueError("Annotation time cannot be represented in integer milliseconds")
    return int(converted)


def pairs(duration, schedule):
    return sorted({(start, min(duration, start + width))
                   for width, hop in schedule for start in range(0, duration, hop)})


def hits(window, reference):
    start, end = window
    iop = iou = False
    for left, right in reference:
        overlap = max(0, min(end, right) - max(start, left))
        iop |= 2 * overlap >= end - start
        iou |= 2 * overlap >= (end - start) + (right - left) - overlap
    return iop, iou


def trusted(path, role):
    data = path.read_bytes()
    if sha256(data).hexdigest() != INPUTS[role]:
        raise ValueError(f"Unexpected official validation {role} bytes")
    return data


def roster(questions, locations):
    cases = {}
    rejected = 0
    seen = set()
    for question in csv.DictReader(StringIO(questions.decode("utf-8"))):
        video_id, question_id = question["video_id"], question["qid"]
        video = locations[video_id]
        identity = (video_id, question_id)
        if identity in seen:
            raise ValueError("Duplicate benchmark question")
        seen.add(identity)
        duration = milliseconds(video["duration"])
        reference = [tuple(map(milliseconds, pair)) for pair in video["location"][question_id]]
        unique_choice = sum(question["answer"] == question[f"a{i}"] for i in range(5)) == 1
        if unique_choice and reference and all(0 <= left < right <= duration for left, right in reference):
            cases.setdefault(video_id, (duration, []))[1].append(reference)
        else:
            rejected += 1
    labeled = {(video, qid) for video, item in locations.items() for qid in item["location"]}
    if len(seen) != 3358 or seen != labeled or rejected != 3 or len(cases) != 567:
        raise ValueError("Validation roster does not match independently verified coverage")
    return cases, rejected


def evaluate(cases, schedule):
    counts = Counter()
    expected = {"iop": Fraction(), "iou": Fraction()}
    for duration, questions in cases.values():
        windows = pairs(duration, schedule) if schedule else [(0, duration)]
        count = len(windows)
        counts["windows"] += count
        for reference in questions:
            iop, iou = map(sum, zip(*(hits(window, reference) for window in windows), strict=True))
            counts["any_iop"] += bool(iop)
            counts["any_iou"] += bool(iou)
            expected["iop"] += Fraction(iop, count)
            expected["iou"] += Fraction(iou, count)
    return {**counts, "uniform_window_expected_hits":
            {name: [value.numerator, value.denominator] for name, value in expected.items()}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("questions", type=Path)
    parser.add_argument("locations", type=Path)
    parser.add_argument("result", type=Path)
    args = parser.parse_args()
    questions = trusted(args.questions, "questions")
    locations = json.loads(trusted(args.locations, "locations"), parse_float=Decimal)
    cases, rejected = roster(questions, locations)
    schedules = {"full_video": (), **SCHEDULES}
    result = {"schema": "violet-nextgqa-validation-window-audit-v1",
              "input_sha256": INPUTS, "videos": len(cases),
              "eligible": sum(len(questions) for _, questions in cases.values()),
              "excluded": rejected,
              "schedules": {name: {"width_and_stride_ms": schedule, **evaluate(cases, schedule)}
                            for name, schedule in schedules.items()}}
    if (result["schedules"]["full_video"]["any_iop"],
            result["schedules"]["full_video"]["any_iou"]) != (356, 356):
        raise ValueError("Whole-video check differs from independent native overlap audit")
    with args.result.open("x") as stream:
        json.dump(result, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(f"Audited {result['eligible']} validation questions on {len(schedules)} schedules.")


if __name__ == "__main__":
    main()
