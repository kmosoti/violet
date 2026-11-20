"""Run the source's numerical graphs and expose their raw gradients."""

import ast
import json
from pathlib import Path
import platform

import numpy as np
import tensorflow as tf


def gradients(task, reference):
    path = Path(task + ".py")
    source = path.read_text()
    if task == "hardcoded":
        stale = "'gradients_autodiff': gradients_autodiff,"
        if source.count(stale) != 1:
            raise ValueError("author output alias differs from the pinned example")
        source = source.replace(stale, "'gradients_autodiff': gradients_BPTT,")
    program = ast.parse(source, filename=str(path))
    filtered = []
    for node in program.body:
        if isinstance(node, ast.Import) and any(name.name.startswith("matplotlib") for name in node.names):
            continue
        if isinstance(node, ast.ImportFrom) and node.module.endswith(".tools"):
            continue
        filtered.append(node)
        if isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == "np_tensors" for target in node.targets
        ):
            break
    program.body = filtered
    np.random.seed(1337)
    tf.reset_default_graph()
    tf.set_random_seed(1337)
    state = {"__name__": "__main__", "__file__": str(path)}
    exec(compile(program, str(path), "exec"), state)
    result = state["np_tensors"]
    state["sess"].close()
    return {"proposed": result["gradients_eprop"].tolist(), "reference": result[reference].tolist()}


def main():
    run = {
        "python": platform.python_version(),
        "tensorflow": tf.__version__,
        "factorization": gradients("factorization", "gradients_BPTT"),
        "symmetric": gradients("hardcoded", "gradients_autodiff"),
    }
    print(json.dumps(run, allow_nan=False))


if __name__ == "__main__":
    main()
