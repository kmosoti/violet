"""Run one independent yes/no choice per public causal prompt in the model sandbox."""

from hashlib import sha256
import json
from pathlib import Path
import signal
import sys
from time import monotonic_ns

from qwen_bridge import Qwen
import torch

LABELS = ("No", "Yes")


def expire(*_args):
    raise TimeoutError("decision deadline elapsed")


@torch.inference_mode()
def main():
    signal.signal(signal.SIGALRM, expire)
    started = monotonic_ns()
    qwen = Qwen(Path("/checkpoint"))
    token_ids = [qwen.tokenizer.encode(label, add_special_tokens=False) for label in LABELS]
    if any(len(ids) != 1 for ids in token_ids) or token_ids[0] == token_ids[1]:
        raise ValueError("the frozen responses must correspond to distinctive single tokens")
    options = [ids[0] for ids in token_ids]
    print(json.dumps({"load_ns": monotonic_ns() - started, "token_ids": options,
                      "threads": torch.get_num_threads(), "torch": torch.__version__}), flush=True)
    for line in sys.stdin:
        prompt = json.loads(line)
        if type(prompt) is not str or len(prompt.encode()) > 32768:
            raise ValueError("unexpected model prompt")
        started = monotonic_ns()
        answer = "error:timeout"
        tokens, logits = [], None
        try:
            signal.alarm(120)
            tokens = qwen.tokenizer.apply_chat_template([{"role": "user", "content": prompt}], tokenize=True, add_generation_prompt=True)
            if not 0 < len(tokens) < qwen.model.config.max_position_embeddings:
                answer = "error:context"
            else:
                hidden = qwen.model.model(input_ids=torch.tensor([tokens]), use_cache=False)
                logits = (qwen.model.lm_head.weight[options] @ hidden.last_hidden_state[0, -1]).tolist()
                answer = LABELS[max(range(len(logits)), key=logits.__getitem__)].lower()
            if monotonic_ns() - started >= 120_000_000_000:
                answer = "error:timeout"
        except TimeoutError:
            pass
        finally:
            signal.alarm(0)
        print(json.dumps({"direct": answer, "logits": logits, "tokens": len(tokens),
                          "prompt_sha256": sha256(prompt.encode()).hexdigest(),
                          "elapsed_ns": monotonic_ns() - started}, allow_nan=False), flush=True)


if __name__ == "__main__":
    main()
