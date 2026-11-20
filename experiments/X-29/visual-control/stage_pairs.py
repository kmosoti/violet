"""Freeze two source-disjoint public CoGenT image-only controls."""

from argparse import ArgumentParser
from collections import defaultdict
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
from zipfile import ZipFile

from stage_dev import IMAGE_ARCHIVE_SHA256, RELEASE, json_line, write_new


def pairs(questions, start, end):
    by_question = defaultdict(dict)
    for q in questions:
        idx = q["image_index"]
        if not start <= idx <= end:
            continue
        template = tuple(step["function"] for step in q["program"])
        group = by_question[(template, q["question"])]
        if idx not in group or q["question_index"] < group[idx]["question_index"]:
            group[idx] = q
    used_images = set()
    used_templates = set()
    selected = []
    for (template, text), group in sorted(by_question.items()):
        if template in used_templates:
            continue
        available = sorted(set(group).difference(used_images))
        different = [(a, b) for a, b in combinations(available, 2) if group[a]["answer"] != group[b]["answer"]]
        if not different:
            continue
        left, right = different[0]
        selected.append((template, text, (group[left], group[right])))
        used_images.update((left, right))
        used_templates.add(template)
        if len(selected) == 2:
            return selected
    raise ValueError("retired public range did not yield two unique matching templates")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("start", type=int)
    parser.add_argument("end", type=int)
    args = parser.parse_args()
    if args.start < 8 or args.end < args.start or (args.end - args.start) > 31:
        raise ValueError("retired public root range must contain 1–32 scenes after first-panel roots")
    archive = args.source / f"{RELEASE}.zip"
    sidecar = archive.with_suffix(".zip.sha256")
    if sidecar.read_text().split()[0] != IMAGE_ARCHIVE_SHA256:
        raise ValueError("expected prior-verified full image archive identity")
    full_output = args.output
    inputs = []
    keys = []
    public = []
    with ZipFile(archive) as original:
        question_bytes = original.read(f"{RELEASE}/questions/CLEVR_valA_questions.json")
        chosen = pairs(json.loads(question_bytes)["questions"], args.start, args.end)
        full_output.mkdir(mode=0o700)
        candidate = full_output / "input"
        candidate.mkdir()
        for index, (template, text, matched) in enumerate(chosen):
            images = []
            roots = []
            for q in matched:
                case_id = f"case-{len(inputs):02}"
                image = original.read(f"{RELEASE}/images/valA/{q['image_filename']}")
                if not image.startswith(b"\x89PNG\r\n\x1a\n"):
                    raise ValueError("original CoGenT image was expected")
                digest = sha256(image).hexdigest()
                write_new(candidate / f"{case_id}.png", image)
                inputs.append({"id": case_id, "question": text, "image_sha256": digest})
                keys.append({"id": case_id, "pair": index, "answer": q["answer"], "source_split": "valA"})
                images.append(digest)
                roots.append({"image_index": q["image_index"], "question_index": q["question_index"]})
            if len(set(images)) != 2:
                raise ValueError("control pair must use distinct original images")
            public.append({"pair": index, "template_functions": template, "roots": roots,
                           "question_sha256": sha256(text.encode()).hexdigest(), "image_sha256s": images})
    write_new(candidate / "cases.jsonl", b"".join(map(json_line, inputs)))
    write_new(full_output / "keys.jsonl", b"".join(map(json_line, keys)))
    write_new(full_output / "retire.json", json_line({
        "source_split": "valA",
        "retired_root_range": [args.start, args.end],
        "question_source_sha256": sha256(question_bytes).hexdigest(),
        "image_archive_sha256": IMAGE_ARCHIVE_SHA256,
        "pairs": public,
    }))


if __name__ == "__main__":
    main()
