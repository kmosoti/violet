"""Qualify the public ScienceWorld and LongMemEval H3 interfaces."""

from argparse import ArgumentParser
from hashlib import sha256
import importlib.metadata
import json
from pathlib import Path
import subprocess
from time import monotonic

LONGMEM_SHA = "d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442"
SCIENCEWORLD_REVISION = "e8216d6044e8e39be9fcb185e3b2dfb602584b52"
REQUEST_CAP = 32 * 1024
STATE_WINDOW = 4 * 1024
INSTRUCTION_RESERVE = 1024


def encoded(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def digest(path):
    with path.open("rb") as stream:
        return sha256_stream(stream)


def sha256_stream(stream):
    identifier = sha256()
    while block := stream.read(1024 * 1024):
        identifier.update(block)
    return identifier.hexdigest()


def write(path, value):
    with path.open("xb") as stream:
        stream.write(encoded(value) + b"\n")
    path.chmod(0o400)


def longmem_records(row):
    dates = row["haystack_dates"]
    sessions = row["haystack_sessions"]
    if len(dates) != len(sessions) or dates != sorted(dates):
        raise ValueError("LongMemEval history is out of chronological order")
    for session, (timestamp, turns) in enumerate(zip(dates, sessions, strict=True)):
        for turn, raw in enumerate(turns):
            if raw["role"] not in ("user", "assistant") or not isinstance(raw["content"], str):
                raise ValueError("unrecognized public turn")
            # Native IDs include source-type spelling. Use a stable opaque ID
            # so a reader cannot infer whether a turn came from an evidence session.
            opaque = sha256(encoded((row["question_id"], session, turn))).hexdigest()[:20]
            yield {
                "session": session,
                "turn": turn,
                "timestamp": timestamp,
                "role": raw["role"],
                "source_id": opaque,
                "content": raw["content"],
            }


def pages(records):
    flat_size = structured_size = 2  # enclosing JSON array
    page = []
    limit = REQUEST_CAP - STATE_WINDOW - INSTRUCTION_RESERVE
    for event in records:
        flat = len(encoded(tuple(event.values())))
        structured = len(encoded(event))
        if page and max(flat_size + flat + 1, structured_size + structured + 1) > limit:
            yield page
            page = []
            flat_size = structured_size = 2
        if max(flat, structured) + 2 > limit:
            raise ValueError("one public turn exceeds the frozen unsplit turn size")
        flat_size += flat + bool(page)
        structured_size += structured + bool(page)
        page.append(event)
    if page:
        yield page


def longmem(args):
    digest_observed = digest(args.artifact)
    if digest_observed != LONGMEM_SHA:
        raise ValueError("LongMemEval does not match the pinned cleaned S artifact")
    wanted = args.ids.read_text().splitlines()
    if not wanted or "" in wanted or len(set(wanted)) != len(wanted):
        raise ValueError("expected unique development IDs and no answer data")
    with args.artifact.open("rb") as stream:
        source = {row["question_id"]: row for row in json.load(stream) if row["question_id"] in wanted}
    if set(source) != set(wanted):
        raise ValueError("unknown development ID")
    summaries = []
    args.output.mkdir(mode=0o700)
    for index, public_id in enumerate(wanted):
        root = source[public_id]
        original = list(longmem_records(root))
        structured = list(pages(original))
        flat = [[tuple(turn.values()) for turn in page] for page in structured]
        restored = [dict(zip(turn, row, strict=True))
                    for page, flat_page in zip(structured, flat, strict=True)
                    for turn, row in zip(page, flat_page, strict=True)]
        if restored != original:
            raise ValueError("projection changed chronology or original content")
        directory = args.output / f"root-{index:03}"
        directory.mkdir(mode=0o700)
        write(directory / "structured.json", structured)
        write(directory / "flat.json", flat)
        write(directory / "query.json", {"question": root["question"]})
        summaries.append({
            "root": directory.name,
            "turns": len(original),
            "pages": len(structured),
            "canonical_sha256": sha256(encoded(original)).hexdigest(),
            "max_page_bytes": max(len(encoded(page))
                                  for shape in (structured, flat) for page in shape),
        })
    write(args.output / "admission.json", {
        "source_sha256": digest_observed,
        "ordered_ids_sha256": digest(args.ids),
        "query_calls": len(summaries),
        "ingestion_calls_per_arm": sum(item["pages"] for item in summaries),
        "request_cap_bytes": REQUEST_CAP,
        "state_window_reserve_bytes": STATE_WINDOW,
        "instruction_reserve_bytes": INSTRUCTION_RESERVE,
        "roots": summaries,
    })


def scienceworld(args):
    from scienceworld import ScienceWorldEnv
    import scienceworld.scienceworld as wrapper

    args.output.mkdir(mode=0o700)
    trace = []
    actions = args.actions.read_text().splitlines()
    if not actions or len(actions) > 50:
        raise ValueError("supply one to fifty predeclared public action strings")
    if any(not action or len(action.encode()) > 8 * 1024 for action in actions):
        raise ValueError("invalid submitted action size")
    start = monotonic()
    env = ScienceWorldEnv(serverPath=str(args.jar.resolve()), envStepLimit=51)
    try:
        env.load(args.task, args.variation, "", generateGoldPath=False)
        initial, _ = env.reset()
        public_task = env.get_task_description()
        write(args.output / "initial.json", {"task": public_task, "observation": initial})
        for action in actions:
            if monotonic() - start >= 1200:
                break
            observation, reward, done, info = env.step(action)
            trace.append({
                "action": action,
                "observation": observation,
                "reward": reward,
                "simulator_score": info["score"],
                "simulator_stop": done,
            })
            if done:
                break
        env.load(args.task, args.variation, "", generateGoldPath=False)
        restored, _ = env.reset()
        write(args.output / "trace.json", trace)
        write(args.output / "runtime.json", {
            "charter_source_revision": SCIENCEWORLD_REVISION,
            "wrapper_sha256": digest(Path(wrapper.__file__)),
            "runtime_distribution": importlib.metadata.version("scienceworld"),
            "java_version": subprocess.run(["java", "-version"], check=True, capture_output=True,
                                           text=True, timeout=10).stderr.splitlines(),
            "jar_sha256": digest(args.jar),
            "action_source_sha256": digest(args.actions),
            "task": args.task,
            "variation": args.variation,
            "simplifications": "",
            "actions_submitted": len(trace),
            "reset_initial_observation_exact": restored == initial,
            "elapsed_seconds": monotonic() - start,
        })
    finally:
        env.close()


def main():
    parser = ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(required=True)
    lm = subparsers.add_parser("longmem")
    lm.add_argument("artifact", type=Path)
    lm.add_argument("ids", type=Path)
    lm.add_argument("output", type=Path)
    lm.set_defaults(run=longmem)
    sw = subparsers.add_parser("scienceworld")
    sw.add_argument("jar", type=Path)
    sw.add_argument("task")
    sw.add_argument("variation", type=int)
    sw.add_argument("actions", type=Path)
    sw.add_argument("output", type=Path)
    sw.set_defaults(run=scienceworld)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
