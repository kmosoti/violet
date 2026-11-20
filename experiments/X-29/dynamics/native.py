"""Invoke pinned upstream CPU models against their input-only projections."""

import base64
from contextlib import redirect_stdout
import json
from pathlib import Path
import sys

import numpy as np
import torch


def ctm():
    from PIL import Image
    from models.ctm import ContinuousThoughtMachine
    from safetensors.torch import load_model

    with redirect_stdout(sys.stderr):
        model = ContinuousThoughtMachine(**json.loads(Path("/weights/config.json").read_text()))
        model.eval()
        iterations = model.iterations
        model.iterations = 1
        model(torch.zeros(1, 3, 99, 99))
        model.iterations = iterations
        load_model(model, "/weights/model.safetensors", strict=True, device="cpu")
    results = []
    for case in range(8):
        with Image.open(f"/input/{case}.png") as image:
            pixels = torch.from_numpy(np.array(image, dtype=np.float32))
        pixels = pixels.permute(2, 0, 1)[None] * (2 / 255) - 1
        scores, certainty, _ = model(pixels)
        best = int(certainty[0, 1].argmax())
        classes = scores[0].reshape(100, 5, 75).argmax(dim=1)
        results.append({"id": case, "most_certain_tick": best + 1,
                        "full": classes[:, best].tolist(), "first": classes[:, 0].tolist()})
    return results


def rwkv():
    from transformers import RwkvConfig, RwkvForCausalLM

    config = RwkvConfig.from_json_file("/weights/config.json")
    model = RwkvForCausalLM(config).eval()
    weights = torch.load("/weights/pytorch_model.bin", map_location="cpu",
                         mmap=True, weights_only=True)
    model.load_state_dict(weights, strict=True)
    del weights
    results = []
    for case in json.loads(Path("/input.json").read_text()):
        tokens = torch.tensor([case["tokens"]], dtype=torch.long)
        prefix, suffix = tokens[:, :64], tokens[:, 64:]
        cached = model(prefix, use_cache=True).state
        carried = model(suffix, state=cached, use_cache=True).logits[0, -1]
        model(prefix, use_cache=True)
        reset = model(suffix, use_cache=True).logits[0, -1]
        unchunked = model(tokens, use_cache=True).logits[0, -1]
        if not torch.isfinite(torch.stack((carried, reset, unchunked))).all():
            raise ValueError(f"Non-finite RWKV logits in case {case['id']}")
        vectors = {"carry": carried, "reset": reset, "unchunked": unchunked}
        results.append({"id": case["id"],
                        "logits": {name: base64.b64encode(logits.numpy().astype("<f4").tobytes()).decode()
                                   for name, logits in vectors.items()}})
    return results


def cfc():
    from torch_cfc import CfcCell, LTCCell

    model = CfcCell(1, 1, {
        "minimal": True,
        "backbone_activation": "tanh",
        "backbone_units": 1,
        "backbone_layers": 1,
    }).double().eval()
    for param in model.parameters():
        param.zero_()
    model.ff1.bias.fill_(0.5)
    model.A.fill_(0.75)
    model.w_tau.fill_(1.5)

    solvers = [LTCCell(1, 1, ode_unfolds=unfolds, epsilon=0).double().eval()
               for unfolds in (6, 96)]
    for solver in solvers:
        for param in solver.parameters():
            param.zero_()
        for parameter, value in (("vleak", 0.75), ("cm", 0.5), ("gleak", 1)):
            solver._params[parameter].fill_(value)

    durations = json.loads(Path("/input.json").read_text())
    initial = torch.full((len(durations), 1), 0.375, dtype=torch.float64)
    input_values = torch.zeros_like(initial)
    elapsed = torch.tensor(durations, dtype=torch.float64)
    outputs = {
        "cfc": model(input_values, initial, elapsed).flatten().tolist(),
        "fixed": model(input_values, initial, torch.ones_like(elapsed)).flatten().tolist(),
    }
    for unfolds, solver in zip((6, 96), solvers, strict=True):
        outputs[f"ltc{unfolds}"] = solver(input_values, initial, elapsed - 1).flatten().tolist()
    return [{"duration": duration, **{name: values[index] for name, values in outputs.items()}}
            for index, duration in enumerate(durations)]


def main():
    torch.manual_seed(0)
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    cases = {"ctm": ctm, "rwkv": rwkv, "cfc": cfc}
    with torch.no_grad():
        print(json.dumps(cases[sys.argv[1]](), separators=(",", ":"), allow_nan=False))


if __name__ == "__main__":
    main()
