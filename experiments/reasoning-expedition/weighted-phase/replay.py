"""Check recorded completed work separately from time-limited search."""
from argparse import ArgumentParser
import json
from pathlib import Path

from run import HERE, offline, pin, require, score_graph, trial, wire


def replay(root, binary, receipt_sha):
    receipt = json.loads(pin(root / "evaluate/receipt.json", receipt_sha, 16 * 1024))
    protocol = json.loads(pin(HERE / "protocol.json", receipt["protocol_sha256"], 16 * 1024))
    pin(binary, receipt["candidate_sha256"], 16 * 1024 * 1024)
    contents = pin(root / "evaluate/rows.jsonl", receipt["rows_sha256"], 1024 * 1024)
    custody = root / "custody"
    graphs = json.loads(pin(custody / "evaluate-graph-list.json", receipt["graph_list_sha256"], 16 * 1024))
    names = sorted(graphs)
    selected_names = (names[0], names[-1])
    first_seed = protocol["stages"]["evaluate"]["seeds"][0]
    rows = [row for row in map(json.loads, contents.splitlines())
            if row["graph"] in selected_names and row["seed"] == first_seed]
    expected = {(name, arm) for name in selected_names for arm in protocol["arms"]}
    require(len(rows) == len(expected) and {(row["graph"], row["arm"]) for row in rows} == expected,
            "incomplete replay selection")
    output = []
    for row in rows:
        name = row["graph"]
        path = custody / "evaluate" / name
        meta = graphs[name]
        graph = score_graph(pin(path, meta["sha256"], 64 * 1024), meta)
        response = trial(binary, path, graph,
                         (row["arm"], row["variant"], row["seed"], 4_000_000_000, row["steps"]),
                         4_000_000_000)
        keys = ("assignment", "score", "steps")
        require(all(response[key] == row[key] for key in keys),
                f'completed work did not replay for {name} {row["arm"]}')
        output.append({key: row[key] for key in ("graph", "arm", "seed", "variant", *keys)})
    result = {"schema": "violet-dense-signed-cut-replay-v1", "evaluation_receipt_sha256": receipt_sha,
              "rows": output}
    offline.write_new(root / "replay.json", wire(result))
    print(f"Replayed {len(output)} assignments, scores and step counts.")


if __name__ == "__main__":
    args = ArgumentParser(description=__doc__)
    args.add_argument("root", type=Path)
    args.add_argument("binary", type=Path)
    args.add_argument("receipt_sha")
    a = args.parse_args()
    replay(a.root, a.binary, a.receipt_sha)
