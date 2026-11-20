"""Run the unmodified Hugging Face architectures on the common visible packets."""
import json
import time
from pathlib import Path
import numpy as np
import torch
from transformers import AutoModelForSeq2SeqLM

torch.set_num_threads(4)
torch.set_num_interop_threads(1)
start = time.monotonic()
model = AutoModelForSeq2SeqLM.from_pretrained("/model", local_files_only=True, torch_dtype=torch.float32).eval()
load_seconds = time.monotonic() - start
labels, logits, timings = [], [], []
with torch.inference_mode():
    for item in json.loads(Path("/inputs/requests.json").read_text()):
        start = time.monotonic()
        result = model(input_ids=torch.tensor([item["input_ids"]]),
                       decoder_input_ids=torch.tensor([item["decoder_input_ids"]]), use_cache=False)
        logits.append(result.logits[0].float().numpy().copy())
        timings.append(time.monotonic() - start)
        labels.append(item["row"])
np.save("/out/logits.npy", np.stack(logits), allow_pickle=False)
Path("/out/run.json").write_text(json.dumps(dict(rows=labels, seconds=timings, load_seconds=load_seconds,
    parameters=sum(t.numel() for t in model.parameters()), dtype=str(next(model.parameters()).dtype))))
