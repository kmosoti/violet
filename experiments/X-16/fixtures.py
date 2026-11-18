#!/usr/bin/env python3
"""Release the finite public repair projections and separate grader artifacts."""

import argparse
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import random
import re

DOMAIN = tuple(product(range(-4, 5), repeat=2))
RANGE = range(-(2**31), 2**31)
ARITHMETIC = ("+", "-", "*")
FIXED_ARITHMETIC = (*ARITHMETIC, "min", "max")
COMPARISONS = ("<", "<=", "==", "!=", ">=", ">")
VALUES = ("x", "x", "x", "y", "y", "y", "-3", "-2", "-1", "0", "0", "1", "2", "3")
SITES = {"matched": (3, 4), "shift": (5, 6)}
DEV_STREAM = b"x16-v1/dev/2026-11-18"
ID_DOMAIN = b"violet/X-16/v1/case-id\0"
ORDER_DOMAIN = b"violet/X-16/v1/fit-order\0"
FIT_SEEDS = (11, 29, 47, 67, 89)


def canonical_bytes(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(canonical_bytes(value)).hexdigest()


def write_json(path, value):
    with path.open("x", encoding="utf-8") as stream:
        stream.write(canonical_bytes(value).decode() + "\n")
    path.chmod(0o400)


def write_rows(path, rows):
    with path.open("xb") as stream:
        for row in rows:
            stream.write(canonical_bytes(row) + b"\n")
    path.chmod(0o400)


def read_rows(path):
    with path.open("rb") as stream:
        return [json.loads(line) for line in stream]


def assignment_ids(width):
    return [format(value, f"0{width}b") for value in range(1 << width)]


def pool_manifest(request):
    case = request["case"]
    public = bytes.fromhex(digest(case))
    pool = assignment_ids(len(case["choices"]))
    tie_order = sorted(pool, key=lambda bits: (sha256(public + bits.encode("ascii")).digest(), bits))
    return {"id": request["id"], "projection_sha256": public.hex(), "pool": pool, "tie_order": tie_order}


def fit_order(ids, seed):
    prefix = ORDER_DOMAIN + seed.to_bytes(8, "little")
    return sorted(ids, key=lambda opaque: (sha256(prefix + opaque.encode("ascii")).digest(), opaque))


def atom(token):
    if token in ("x", "y"):
        return {"node": token}
    return {"node": "literal", "value": int(token)}


def fixed(token):
    return {"fixed": token}


def hole(index):
    return {"slot": index}


def binary(op, left, right):
    return {"node": "binary", "op": op, "left": left, "right": right}


def branch(op, left, right, then, otherwise):
    return {
        "node": "branch", "test": {"op": op, "left": left, "right": right},
        "then": then, "else": otherwise,
    }


def symbol(op):
    if "fixed" in op:
        return op["fixed"]
    return "{" + str(op["slot"]) + "}"


def template(node):
    match node["node"]:
        case "x" | "y":
            return node["node"]
        case "literal":
            return str(node["value"])
        case "value_slot":
            return symbol(node)
        case "binary":
            left, right = template(node["left"]), template(node["right"])
            op = symbol(node["op"])
            if op in ("min", "max"):
                return f"i32::{op}({left}, {right})"
            return f"({left} {op} {right})"
        case "branch":
            test = node["test"]
            condition = f"{template(test['left'])} {symbol(test['op'])} {template(test['right'])}"
            return f"(if {condition} {{ {template(node['then'])} }} else {{ {template(node['else'])} }})"
    raise ValueError(f"unknown expression node {node['node']!r}")


def render(case, bits):
    # Trusted compile path: substitute only legal tokens for each verified template slot.
    choices = case["choices"]
    if not 3 <= len(choices) <= 6 or len(bits) != len(choices) or set(bits) - {"0", "1"}:
        raise ValueError("invalid assignment")
    if any(len(pair) != 2 for pair in choices):
        raise ValueError("expected exactly two choices at each hole")
    validate_tokens(case["ast"], choices)
    rendered_template = template(case["ast"])
    if rendered_template != case["template"]:
        raise ValueError("public template and typed AST disagree")
    slots = re.findall(r"\{(\d+)\}", rendered_template)
    if sorted(map(int, slots)) != list(range(len(choices))):
        raise ValueError("template needs one occurrence of each declared slot")
    return re.sub(
        r"\{(\d+)\}",
        lambda match: choices[int(match[1])][int(bits[int(match[1])])],
        rendered_template,
    )


def validate_tokens(node, choices):
    def accepted(op, legal):
        if set(op) == {"fixed"}:
            options = [op["fixed"]]
        elif set(op) == {"slot"} and type(op["slot"]) is int and 0 <= op["slot"] < len(choices):
            options = choices[op["slot"]]
            if legal == FIXED_ARITHMETIC:
                legal = ARITHMETIC
        else:
            raise ValueError("invalid operator definition")
        if not all(option in legal for option in options):
            raise ValueError("operator has incompatible tokens")

    match node["node"]:
        case "x" | "y":
            return
        case "literal":
            if type(node["value"]) is not int or node["value"] not in RANGE:
                raise ValueError("invalid i32 literal")
        case "value_slot":
            slot = node["slot"]
            if type(slot) is not int or not 0 <= slot < len(choices):
                raise ValueError("invalid value slot")
            for token in choices[slot]:
                if token not in ("x", "y") and (
                    not re.fullmatch(r"0|-?[1-9][0-9]{0,9}", token) or int(token) not in RANGE
                ):
                    raise ValueError("invalid value slot token")
        case "binary":
            accepted(node["op"], FIXED_ARITHMETIC)
            validate_tokens(node["left"], choices)
            validate_tokens(node["right"], choices)
        case "branch":
            test = node["test"]
            accepted(test["op"], COMPARISONS)
            for expression in (test["left"], test["right"], node["then"], node["else"]):
                validate_tokens(expression, choices)
        case _:
            raise ValueError("unknown expression node")


def rng_for(key, purpose):
    return random.Random(int.from_bytes(sha256(key + b"\0" + purpose).digest()))


def random_atom(rng):
    return atom(rng.choice(VALUES))


def expression(rng, operators, may_branch):
    if operators == 0:
        return random_atom(rng)
    if may_branch and operators >= 3 and rng.randrange(5) == 0:
        true_size = rng.randrange(operators - 1)
        return branch(
            fixed(rng.choice(COMPARISONS)), random_atom(rng), random_atom(rng),
            expression(rng, true_size, False),
            expression(rng, operators - true_size - 1, False),
        )
    left_size = rng.randrange(operators)
    return binary(
        fixed(rng.choice(FIXED_ARITHMETIC)),
        expression(rng, left_size, may_branch),
        expression(rng, operators - left_size - 1, may_branch),
    )


def make_root(rng, stratum):
    if stratum == "matched":
        return expression(rng, rng.randrange(5, 9), True)
    inner = branch(
        fixed(rng.choice(COMPARISONS)), random_atom(rng), random_atom(rng),
        expression(rng, rng.randrange(2, 4), False),
        expression(rng, rng.randrange(2, 4), False),
    )
    outside = expression(rng, rng.randrange(2, 4), False)
    arms = [inner, outside]
    rng.shuffle(arms)
    return branch(
        fixed(rng.choice(COMPARISONS)),
        expression(rng, rng.randrange(0, 3), False),
        random_atom(rng),
        *arms,
    )


def site_paths(node, path=()):
    kind = node["node"]
    if kind in ("x", "y", "literal"):
        return [(path, False, "value", template(node))]
    if kind == "binary":
        op = node["op"]["fixed"]
        here = [(path, True, "arithmetic", op)] if op in ARITHMETIC else []
        return here + site_paths(node["left"], (*path, "left")) + site_paths(node["right"], (*path, "right"))
    test = node["test"]
    return (
        [((*path, "test"), True, "comparison", test["op"]["fixed"])]
        + site_paths(test["left"], (*path, "test", "left"))
        + site_paths(test["right"], (*path, "test", "right"))
        + site_paths(node["then"], (*path, "then"))
        + site_paths(node["else"], (*path, "else"))
    )


def project(rng, root, stratum):
    sites = site_paths(root)
    count = rng.choice(SITES[stratum])
    if stratum == "shift":
        # Each edited comparison can change which edits in its descendant branches execute.
        must_have = [site for site in sites if site[2] == "comparison"]
        for side in ("then", "else"):
            must_have.append(rng.choice([
                site for site in sites if site[0][0] == side and site[2] != "comparison"
            ]))
        chosen = must_have + rng.sample([site for site in sites if site not in must_have], count - len(must_have))
    else:
        chosen = rng.sample(sites, count)
    rng.shuffle(chosen)
    masked = deepcopy(root)
    choices, original = [], []
    for index, (path, operator, kind, true_token) in enumerate(chosen):
        alternatives = {"comparison": COMPARISONS, "arithmetic": ARITHMETIC, "value": VALUES}[kind]
        alternate = rng.choice(sorted(set(alternatives) - {true_token}))
        tokens = [true_token, alternate]
        rng.shuffle(tokens)
        choices.append(tokens)
        original.append(str(tokens.index(true_token)))
        location = masked
        for key in path:
            location = location[key]
        if operator:
            location["op"] = hole(index)
        else:
            location.clear()
            location.update(node="value_slot", slot=index)
    return masked, choices, "".join(original)


def choice(node, choices, bits):
    if "fixed" in node:
        return node["fixed"]
    slot = node["slot"]
    return choices[slot][int(bits[slot])]


def evaluate(node, choices, bits, x, y):
    match node["node"]:
        case "x":
            return x
        case "y":
            return y
        case "literal":
            return node["value"]
        case "value_slot":
            token = choice(node, choices, bits)
            return x if token == "x" else y if token == "y" else int(token)
        case "binary":
            left, right = (evaluate(node[side], choices, bits, x, y) for side in ("left", "right"))
            match choice(node["op"], choices, bits):
                case "+":
                    result = left + right
                case "-":
                    result = left - right
                case "*":
                    result = left * right
                case "min":
                    result = min(left, right)
                case "max":
                    result = max(left, right)
            if result not in RANGE:
                raise OverflowError("in-domain i32 arithmetic must be bounded")
            return result
        case "branch":
            test = node["test"]
            a, b = (evaluate(test[side], choices, bits, x, y) for side in ("left", "right"))
            op = choice(test["op"], choices, bits)
            result = {
                "<": a < b, "<=": a <= b, "==": a == b, "!=": a != b,
                ">=": a >= b, ">": a > b,
            }[op]
            # Enforce the bounded-intermediates invariant even on unselected branches.
            yes = evaluate(node["then"], choices, bits, x, y)
            no = evaluate(node["else"], choices, bits, x, y)
            return yes if result else no
    raise ValueError(f"unknown expression node {node['node']!r}")


def truth_table(ast, choices=(), bits=""):
    return tuple(evaluate(ast, choices, bits, x, y) for x, y in DOMAIN)


def shape(node, choices=None):
    def operator(op):
        if "slot" in op:
            return "hole:" + ",".join(sorted(choices[op["slot"]]))
        return {
            "+": "sum", "-": "sum", "*": "product", "min": "extremum", "max": "extremum",
            "<": "order", "<=": "order", ">": "order", ">=": "order", "==": "equality", "!=": "equality",
        }[op["fixed"]]

    def leaf(name):
        return "var" if name in ("x", "y") else "literal"

    match node["node"]:
        case "x" | "y" | "literal":
            return leaf(node["node"])
        case "value_slot":
            return "hole:" + ",".join(sorted(leaf(token) for token in choices[node["slot"]]))
        case "binary":
            children = sorted(shape(node[side], choices) for side in ("left", "right"))
            return "(" + "|".join([operator(node["op"]), *children]) + ")"
        case "branch":
            test = node["test"]
            inputs = sorted(shape(test[side], choices) for side in ("left", "right"))
            outputs = sorted(shape(node[side], choices) for side in ("then", "else"))
            return "(if|" + "|".join([operator(test["op"]), *inputs, *outputs]) + ")"
    raise ValueError(f"unknown expression node {node['node']!r}")


def examples_from(indices, outputs):
    return [{"x": DOMAIN[index][0], "y": DOMAIN[index][1], "value": outputs[index]} for index in indices]


def make_case(ast, choices, examples):
    return {"ast": ast, "choices": choices, "public_examples": examples, "template": template(ast)}


def golden(path):
    nodes = [
        binary(hole(2), binary(hole(1), binary(hole(0), atom("x"), atom("y")), atom("2")), atom("1")),
        binary(hole(1), binary(hole(0), atom("x"), atom("0")), binary(hole(2), atom("y"), atom("0"))),
        binary(fixed("+"), binary(
            fixed("*"), binary(fixed("*"), {"node": "value_slot", "slot": 0}, atom("x")),
            binary(hole(1), atom("x"), atom("0")),
        ), binary(hole(2), atom("y"), atom("0"))),
    ]
    source = json.loads(path.read_bytes())["repair"]
    ids = ["unique-correct-assignment", "equivalent-assignments", "public-cases-miss-wrong-patch"]
    if [row["id"] for row in source] != ids:
        raise ValueError("frozen golden source layout changed")
    requests, keys = [], []
    for index, (row, ast) in enumerate(zip(source, nodes, strict=True)):
        case = make_case(ast, row["choices"], row["public_examples"])
        identifier = sha256(ID_DOMAIN + b"golden\0" + index.to_bytes(2)).hexdigest()[:24]
        expected = {
            ids[0]: lambda x, y: (x + y) * 2 + 1,
            ids[1]: lambda x, y: x + y,
            ids[2]: lambda x, y: x**3 + y,
        }[row["id"]]
        output = tuple(expected(x, y) for x, y in DOMAIN)
        valid = [bits for bits in assignment_ids(3) if truth_table(ast, row["choices"], bits) == output]
        if valid != row["valid_bits"]:
            raise ValueError(f"translated AST disagrees with Luna/Terra for {row['id']}")
        for example in row["public_examples"]:
            if example["value"] != expected(example["x"], example["y"]):
                raise ValueError("golden public example mismatch")
        witness = row["wrong_witness"]
        if witness is not None:
            x, y = witness["x"], witness["y"]
            actual = evaluate(ast, row["choices"], witness["bits"], x, y)
            if expected(x, y) != witness["expected"] or actual != witness["actual"] or actual == expected(x, y):
                raise ValueError("golden negative witness mismatch")
        request = {"id": identifier, "case": case}
        requests.append(request)
        keys.append({
            "id": identifier, "case": case, "stratum": "golden", "fixture_id": row["id"],
            "valid_bits": valid, "original_bits": valid[0], "expected": output,
        })
    return requests, keys


def release_block(key, name, strata, seen):
    requests, oracle, identities = [], [], []
    counts = {}
    for stratum, total in strata:
        namespace = name.encode() + b"/" + stratum.encode()
        program_rng = rng_for(key, namespace + b"/program")
        edit_rng = rng_for(key, namespace + b"/choices")
        example_rng = rng_for(key, namespace + b"/example-index")
        id_rng = rng_for(key, namespace + b"/id")
        exclusions = dict(root=0, projection=0, behavior=0, overflow=0)
        easy, ambiguous, all_valid = 0, 0, 0
        accepted = 0
        while accepted < total:
            if sum(exclusions.values()) + accepted > 100 * total:
                raise ValueError(f"{name}/{stratum} exhausted independent generation")
            indices = example_rng.sample(range(len(DOMAIN)), 4)
            opaque = sha256(ID_DOMAIN + id_rng.getrandbits(128).to_bytes(16)).hexdigest()[:24]
            root = make_root(program_rng, stratum)
            masked, choices, original = project(edit_rng, root, stratum)
            root_key, projection_key = digest(shape(root)), digest(shape(masked, choices))
            if root_key in seen["root"]:
                exclusions["root"] += 1
                continue
            if projection_key in seen["projection"]:
                exclusions["projection"] += 1
                continue
            try:
                expected = truth_table(root)
                pool = {bits: truth_table(masked, choices, bits) for bits in assignment_ids(len(choices))}
            except OverflowError:
                exclusions["overflow"] += 1
                continue
            behavior_key = digest(sorted(set(pool.values())))
            if behavior_key in seen["behavior"]:
                exclusions["behavior"] += 1
                continue
            valid = [bits for bits, output in pool.items() if output == expected]
            if original not in valid:
                raise ValueError("projection removed original assignment")
            case = make_case(masked, choices, examples_from(indices, expected))
            requests.append({"id": opaque, "case": case})
            oracle.append({
                "id": opaque, "case": case, "stratum": stratum, "expected": expected,
                "original_bits": original, "valid_bits": valid,
            })
            identities.append({
                "id": opaque, "stratum": stratum, "root": root_key,
                "projection": projection_key, "behavior": behavior_key,
            })
            for category, value in (("root", root_key), ("projection", projection_key), ("behavior", behavior_key)):
                seen[category].add(value)
            accepted += 1
            easy += len(valid) == 1
            ambiguous += len(valid) > 1
            all_valid += len(valid) == len(pool)
        counts[stratum] = {
            "roots": accepted, "exclusions": exclusions, "unique_valid": easy,
            "ambiguous": ambiguous, "all_valid": all_valid,
        }
    order = list(range(len(requests)))
    rng_for(key, name.encode() + b"/registered-order").shuffle(order)
    return (
        [requests[index] for index in order],
        [oracle[index] for index in order],
        [identities[index] for index in order],
        counts,
    )


def save_block(output, key, name, strata, seen):
    cases, oracle, identities, counts = release_block(key, name, strata, seen)
    write_rows(output / f"{name}-public.jsonl", cases)
    write_rows(output / f"{name}-pools.jsonl", map(pool_manifest, cases))
    write_rows(output / f"{name}-identities.jsonl", identities)
    write_rows(output / f"{name}-oracle.jsonl", oracle)
    order = [row["id"] for row in cases]
    if name == "train":
        write_rows(output / "train-labels.jsonl", (
            {"request": request, "valid_bits": label["valid_bits"]}
            for request, label in zip(cases, oracle, strict=True)
        ))
        matrix = {str(seed): fit_order(order, seed) for seed in FIT_SEEDS}
        write_json(output / "train-fit-order.json", {
            "orders": matrix, "orders_sha256": digest(matrix),
            "order_sha256": {seed: digest(ids) for seed, ids in matrix.items()},
        })
    return {"counts": counts, "order_sha256": digest(order)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    development = commands.add_parser("development")
    development.add_argument("golden_expected", type=Path)
    development.add_argument("output", type=Path)
    confirmation = commands.add_parser("confirmation")
    confirmation.add_argument("key_file", type=Path)
    confirmation.add_argument("development_dir", type=Path)
    confirmation.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(mode=0o700)
    seen = {category: set() for category in ("root", "projection", "behavior")}
    if args.command == "development":
        cases, oracle = golden(args.golden_expected)
        write_rows(args.output / "golden-public.jsonl", cases)
        write_rows(args.output / "golden-pools.jsonl", map(pool_manifest, cases))
        write_rows(args.output / "golden-oracle.jsonl", oracle)
        summary = {
            "golden_source_sha256": sha256(args.golden_expected.read_bytes()).hexdigest(),
            "train": save_block(args.output, DEV_STREAM, "train", [("matched", 512)], seen),
            "dev": save_block(args.output, DEV_STREAM, "dev", [("matched", 64), ("shift", 64)], seen),
        }
        (args.output / "empty-train.jsonl").touch(mode=0o400, exist_ok=False)
    else:
        for name in ("train", "dev"):
            for row in read_rows(args.development_dir / f"{name}-identities.jsonl"):
                for category, values in seen.items():
                    if row[category] in values:
                        raise ValueError(f"duplicate admitted {category} grouping")
                    values.add(row[category])
        key = args.key_file.read_bytes()
        if len(key) < 32:
            raise ValueError("confirmation key needs at least 32 independently sampled bytes")
        summary = {"confirmation": save_block(
            args.output, key, "confirmation", [("matched", 128), ("shift", 128)], seen,
        )}
    summary["artifact_sha256"] = {
        path.name: sha256(path.read_bytes()).hexdigest()
        for path in sorted(args.output.iterdir())
    }
    write_json(args.output / "release.json", summary)


if __name__ == "__main__":
    main()
