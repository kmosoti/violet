"""Fixed-prefix causal likelihood under a local pretrained release."""

import json
import sys
from time import monotonic_ns

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer


def main():
    kind, weights = sys.argv[1:]
    torch.set_num_threads(6)
    torch.set_num_interop_threads(1)
    config = {"attn_implementation": "eager"} if kind == "gpt2" else {"use_mambapy": False}
    model = AutoModelForCausalLM.from_pretrained(
        weights, torch_dtype=torch.float32, local_files_only=True,
        trust_remote_code=False, **config,
    ).eval()
    tokenizer = AutoTokenizer.from_pretrained(
        weights, local_files_only=True, trust_remote_code=False,
    )
    bos = model.config.bos_token_id

    def measure(text, byte_limit):
        token_ids = tokenizer.encode(text, add_special_tokens=False)
        if tokenizer.decode(token_ids, clean_up_tokenization_spaces=False) != text:
            raise ValueError("model tokenizer did not round trip this UTF-8 prefix")
        teacher = torch.tensor([[bos, *token_ids[:-1]]], dtype=torch.long)
        if not 1 <= len(token_ids) <= 1024:
            raise ValueError("text exceeds the common token-position cap")
        start = monotonic_ns()
        logits = model(input_ids=teacher, use_cache=False).logits[0]
        forward_ns = monotonic_ns() - start
        targets = torch.tensor(token_ids, dtype=torch.long)
        token_nll = torch.nn.functional.cross_entropy(logits, targets, reduction="none")
        return {
            "byte_limit": byte_limit,
            "bytes": len(text.encode("utf-8")),
            "tokens": len(token_ids),
            "nll_nats": token_nll.sum(dtype=torch.float64).item(),
            "forward_ns": forward_ns,
        }

    with torch.inference_mode():
        model(input_ids=torch.tensor([[bos] * 32]), use_cache=False)
        for line in sys.stdin:
            row = json.loads(line)
            raw_bytes = row["case"]["text"].encode("utf-8")
            scores = [measure(raw_bytes[:n].decode("utf-8", errors="ignore"), n)
                      for n in (128, 512, 2048)]
            print(json.dumps({"id": row["id"], "prediction": {
                "kind": "text_likelihood_profile", "measurements": scores,
            }},
                             allow_nan=False), flush=True)


if __name__ == "__main__":
    main()
