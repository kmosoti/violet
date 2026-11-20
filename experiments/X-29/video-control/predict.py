"""Classify SSv2 clips with native V-JEPA 2 and its released attentive head."""

from hashlib import sha256
import json
from pathlib import Path
import resource
import sys
from time import monotonic_ns

import numpy as np
import torch
from transformers import AutoVideoProcessor, VJEPA2ForVideoClassification


INPUT = Path("/input")
CHECKPOINT = Path("/checkpoint")


def predict(model, processor, frames):
    tensors = processor(videos=frames, do_sample_frames=False, return_tensors="pt")
    pixels = tensors["pixel_values_videos"]
    if list(pixels.shape) != [1, 16, 3, 256, 256]:
        raise ValueError(f"unexpected preprocessed video shape: {list(pixels.shape)}")
    shape = None
    feature_digest = None

    def observe_encoder(_network, _inputs, output):
        nonlocal shape, feature_digest
        features = output.last_hidden_state.contiguous().detach()
        shape = list(features.shape)
        feature_digest = sha256(features.numpy().tobytes()).hexdigest()

    hook = model.vjepa2.register_forward_hook(observe_encoder)
    try:
        with torch.inference_mode():
            logits = model(**tensors).logits
    finally:
        hook.remove()
    if shape != [1, 2048, 1024] or list(logits.shape) != [1, 174] or not torch.isfinite(logits).all():
        raise ValueError("mismatched encoder feature shape or classifier")
    return {
        "pixel_shape": list(pixels.shape),
        "pixel_sha256": sha256(pixels.contiguous().numpy().tobytes()).hexdigest(),
        "feature_shape": shape,
        "feature_sha256": feature_digest,
        "logits_sha256": sha256(logits.contiguous().numpy().tobytes()).hexdigest(),
        "predicted": logits.topk(5).indices[0].tolist(),
    }


def main():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    model, loading = VJEPA2ForVideoClassification.from_pretrained(
        CHECKPOINT,
        local_files_only=True,
        trust_remote_code=False,
        dtype=torch.float32,
        attn_implementation="sdpa",
        output_loading_info=True,
    )
    if any(loading.values()):
        raise ValueError(f"published model and classification weights did not load exactly: {loading}")
    model.eval()
    processor = AutoVideoProcessor.from_pretrained(CHECKPOINT, local_files_only=True, trust_remote_code=False)
    print(json.dumps({"startup_peak_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}), file=sys.stderr)
    inputs = json.loads((INPUT / "clips.json").read_bytes())
    for index, row in enumerate(inputs):
        clip_id = f"clip-{index:02}"
        if row["id"] != clip_id or set(row) != {"id", "width", "height", "frames", "rgb_sha256"}:
            raise ValueError("candidate projection contains unexpected fields")
        raw = (INPUT / f"{clip_id}.rgb").read_bytes()
        if sha256(raw).hexdigest() != row["rgb_sha256"]:
            raise ValueError("decoded RGB input differs from the frozen manifest")
        frames = np.frombuffer(raw, dtype=np.uint8).copy().reshape(row["frames"], row["height"], row["width"], 3)
        repeated = np.repeat(frames[7:8], row["frames"], axis=0)
        modes = {"video": frames, "frame_7_repeated": repeated}
        for mode in modes if index % 2 == 0 else reversed(modes):
            start = monotonic_ns()
            result = predict(model, processor, modes[mode])
            result.update(
                id=clip_id,
                mode=mode,
                source_rgb_sha256=row["rgb_sha256"],
                elapsed_ns=monotonic_ns() - start,
                peak_rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
            )
            print(json.dumps(result, sort_keys=True), flush=True)


if __name__ == "__main__":
    main()
