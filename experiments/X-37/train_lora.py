#!/usr/bin/env python3
"""Pure-PyTorch Contrastive (Accept, ViolationReport) LoRA trainer for Study X-37.

Trains Qwen2.5-Coder-0.5B-Instruct strictly on disjoint Split::Train (N=512) inside
the 3,584 MiB kernel dmem cap (< 3,400 MiB explicit monitor guard), merges adapter
weights into BF16 safetensors for mistralrs-v0.9.5, and writes train_receipt.json.
"""
from __future__ import annotations

import gc
from hashlib import file_digest
import json
import math
import os
from pathlib import Path
import random
import shutil
import sys
import time

# Prepend pinned offline CUDA 12.6 + venv site-packages BEFORE importing torch so python -I works.
PINNED_SITE_PACKAGES = [
    "/home/kmosoti/.cache/violet/x31-gpu-cu126/site-packages",
    "/data/violet/composite-v1/proposals/upstream/venv/lib/python3.12/site-packages",
]
for _p in reversed(PINNED_SITE_PACKAGES):
    if _p not in sys.path:
        sys.path.insert(0, _p)

os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["TRANSFORMERS_OFFLINE"] = "1"
os.environ["TOKENIZERS_PARALLELISM"] = "false"
os.environ.setdefault("PYTORCH_CUDA_ALLOC_CONF", "expandable_segments:True,max_split_size_mb:128")

import torch
import torch.nn as nn
import torch.nn.functional as F
from safetensors import safe_open
from safetensors.torch import save_file
from transformers import AutoModelForCausalLM, AutoTokenizer

BDF = "00000000:01:00.0"
DMEM_KEY = f"nvidia/{BDF}/vidmem"
MIB = 1 << 20
VRAM_SOFT_CAP_BYTES = 3400 * MIB

BASE_MODEL_DIR = Path("/data/violet/models/qwen2.5-coder-0.5b-instruct")
EXPECTED_BASE_SHA256 = "f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44"
TARGET_PROJECTIONS = ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj")
AUX_FILES_TO_COPY = (
    "config.json",
    "generation_config.json",
    "tokenizer.json",
    "tokenizer_config.json",
    "vocab.json",
    "merges.txt",
)


def sha256_file(path: Path) -> str:
    with path.open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def current_cgroup_dir() -> Path | None:
    try:
        for line in Path("/proc/self/cgroup").read_text().splitlines():
            if line.startswith("0::/"):
                return Path("/sys/fs/cgroup") / line[4:]
    except OSError:
        return None
    return None


def sample_dmem_bytes(cg_dir: Path | None) -> int:
    if cg_dir is None:
        return 0
    try:
        for line in (cg_dir / "dmem.current").read_text().splitlines():
            parts = line.split()
            if len(parts) == 2 and parts[0] == DMEM_KEY:
                return int(parts[1])
    except OSError:
        pass
    return 0


class LoRALinear(nn.Module):
    """Pure-PyTorch LoRA adapter: frozen BF16 base Linear + FP32 low-rank A/B matrices."""

    def __init__(self, base: nn.Linear, r: int = 16, alpha: int = 32, dropout: float = 0.05):
        super().__init__()
        self.base = base
        for p in self.base.parameters():
            p.requires_grad_(False)
        self.r = r
        self.alpha = alpha
        self.scale = float(alpha) / float(r)
        self.drop = nn.Dropout(p=dropout)
        dev = base.weight.device
        self.lora_A = nn.Parameter(torch.empty((r, base.in_features), dtype=torch.float32, device=dev))
        self.lora_B = nn.Parameter(torch.zeros((base.out_features, r), dtype=torch.float32, device=dev))
        nn.init.kaiming_uniform_(self.lora_A, a=math.sqrt(5))

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        out = self.base(x)
        x_f = self.drop(x.float())
        delta = F.linear(F.linear(x_f, self.lora_A), self.lora_B) * self.scale
        return out + delta.to(out.dtype)

    @torch.no_grad()
    def merged_linear(self) -> nn.Linear:
        delta = (self.lora_B @ self.lora_A) * self.scale
        merged_w = (self.base.weight.detach().float() + delta).to(self.base.weight.dtype)
        new_lin = nn.Linear(
            self.base.in_features,
            self.base.out_features,
            bias=self.base.bias is not None,
            device=self.base.weight.device,
            dtype=self.base.weight.dtype,
        )
        new_lin.weight.copy_(merged_w)
        if self.base.bias is not None and new_lin.bias is not None:
            new_lin.bias.copy_(self.base.bias.detach())
        return new_lin


def inject_lora(model: nn.Module, r: int, alpha: int, dropout: float) -> list[nn.Parameter]:
    for p in model.parameters():
        p.requires_grad_(False)
    replaced = 0
    for _, module in list(model.named_modules()):
        for child_name, child in list(module.named_children()):
            if child_name in TARGET_PROJECTIONS and isinstance(child, nn.Linear):
                setattr(module, child_name, LoRALinear(child, r=r, alpha=alpha, dropout=dropout))
                replaced += 1
    if replaced == 0:
        raise RuntimeError("no target linear projections matched for LoRA injection")
    return [p for p in model.parameters() if p.requires_grad]


def merge_and_unwrap_lora(model: nn.Module) -> int:
    merged = 0
    for _, module in list(model.named_modules()):
        for child_name, child in list(module.named_children()):
            if isinstance(child, LoRALinear):
                setattr(module, child_name, child.merged_linear())
                merged += 1
    return merged


def encode_turn(tok, prefix_msgs: list[dict], reply_text: str) -> tuple[list[int], int]:
    prefix_str = tok.apply_chat_template(prefix_msgs, tokenize=False, add_generation_prompt=True)
    prefix_ids = tok.encode(prefix_str, add_special_tokens=False)
    reply_ids = tok.encode(reply_text, add_special_tokens=False) + [tok.eos_token_id]
    return prefix_ids + reply_ids, len(prefix_ids)


def sequence_mean_logprob(model: nn.Module, input_ids: list[int], resp_start: int, device: torch.device) -> torch.Tensor:
    ids = torch.tensor([input_ids], dtype=torch.long, device=device)
    out = model(input_ids=ids, use_cache=False)
    # Slice ONLY the assistant target logits before casting to FP32 (keeps peak VRAM < 2 GiB).
    logits = out.logits[0, resp_start - 1 : -1, :].float()
    targets = ids[0, resp_start:]
    nll = F.cross_entropy(logits, targets, reduction="mean")
    return -nll


def build_training_records(dataset: dict, tok) -> tuple[list[dict], list[dict]]:
    sys_prompt = dataset["system_prompt"]
    pairs_by_cid: dict[str, list[dict]] = {}
    repairs_by_cid: dict[str, list[dict]] = {}
    for pair in dataset["contrastive_pairs"]:
        cid = pair["cluster_id"]
        pairs_by_cid.setdefault(cid, []).append(pair)
        if pair.get("is_gate_repair") and pair.get("repair_user_prompt"):
            repairs_by_cid.setdefault(cid, []).append(pair)

    single_records = []
    for ex in dataset["accept_examples"]:
        cid = ex["cluster_id"]
        prefix = [
            {"role": "system", "content": sys_prompt},
            {"role": "user", "content": ex["user_prompt"]},
        ]
        pos_ids, resp_start = encode_turn(tok, prefix, ex["target_json"])
        neg_encoded = []
        for p in pairs_by_cid.get(cid, []):
            neg_ids, neg_start = encode_turn(tok, prefix, p["rejected_json"])
            neg_encoded.append((neg_ids, neg_start, p["negative_kind"]))
        single_records.append({
            "cluster_id": cid,
            "kind": "single_shot",
            "pos_ids": pos_ids,
            "pos_start": resp_start,
            "negs": neg_encoded,
        })

    repair_records = []
    for cid, plist in sorted(repairs_by_cid.items()):
        # Take up to 1 repair record per cluster per pass, storing all variants to cycle across epochs.
        variants = []
        for p in plist:
            prefix = [
                {"role": "system", "content": sys_prompt},
                {"role": "user", "content": p["user_prompt"]},
                {"role": "assistant", "content": p["rejected_json"]},
                {"role": "user", "content": p["repair_user_prompt"]},
            ]
            pos_ids, pos_start = encode_turn(tok, prefix, p["target_json"])
            neg_ids, neg_start = encode_turn(tok, prefix, p["rejected_json"])
            variants.append((pos_ids, pos_start, neg_ids, neg_start, p["negative_kind"]))
        if variants:
            repair_records.append({"cluster_id": cid, "kind": "gate_repair", "variants": variants})

    return single_records, repair_records


def main() -> int:
    if len(sys.argv) != 5:
        print(
            "usage: train_lora.py <train_flywheel.json> <expected_sha256> <merged_out_dir> <receipt_out.json>",
            file=sys.stderr,
        )
        return 2

    flywheel_path = Path(sys.argv[1]).resolve()
    expected_flywheel_sha = sys.argv[2]
    merged_dir = Path(sys.argv[3]).resolve()
    receipt_path = Path(sys.argv[4]).resolve()

    t_start = time.monotonic()
    actual_flywheel_sha = sha256_file(flywheel_path)
    if actual_flywheel_sha != expected_flywheel_sha:
        raise ValueError(f"train_flywheel.json sha256 mismatch: {actual_flywheel_sha} != {expected_flywheel_sha}")

    base_weights_path = BASE_MODEL_DIR / "model.safetensors"
    actual_base_sha = sha256_file(base_weights_path)
    if actual_base_sha != EXPECTED_BASE_SHA256:
        raise ValueError(f"base weights sha256 mismatch: {actual_base_sha} != {EXPECTED_BASE_SHA256}")

    if not torch.cuda.is_available():
        raise RuntimeError(f"CUDA not available in torch {torch.__version__}")
    cuda_device_name = torch.cuda.get_device_name(0)

    # Deterministic seeding
    seed = 42
    random.seed(seed)
    torch.manual_seed(seed)
    torch.cuda.manual_seed_all(seed)

    cg_dir = current_cgroup_dir()
    peak_dmem_bytes = sample_dmem_bytes(cg_dir)

    def check_vram() -> int:
        nonlocal peak_dmem_bytes
        cur = sample_dmem_bytes(cg_dir)
        peak_dmem_bytes = max(peak_dmem_bytes, cur)
        if cur > VRAM_SOFT_CAP_BYTES:
            raise MemoryError(
                f"dmem VRAM exceeded 3,400 MiB safety monitor cap: {cur / MIB:.1f} MiB"
            )
        return cur

    dataset = json.loads(flywheel_path.read_text())
    if dataset.get("schema") != "violet-x37-train-flywheel-v1" or dataset.get("split") != "train":
        raise ValueError("unexpected train_flywheel.json schema or split")
    audit = dataset["overlap_audit"]
    if (
        audit["train_count"] != 512
        or audit["id_overlap_dev"] != 0
        or audit["id_overlap_confirm"] != 0
        or audit["prose_overlap_dev"] != 0
        or audit["prose_overlap_confirm"] != 0
    ):
        raise ValueError(f"train flywheel overlap audit failed: {audit}")

    # Record original safetensors key set before loading.
    with safe_open(str(base_weights_path), framework="pt") as sf:
        orig_weight_keys = list(sf.keys())

    tok = AutoTokenizer.from_pretrained(str(BASE_MODEL_DIR), local_files_only=True)
    single_records, repair_records = build_training_records(dataset, tok)

    device = torch.device("cuda:0")
    model = AutoModelForCausalLM.from_pretrained(
        str(BASE_MODEL_DIR),
        local_files_only=True,
        torch_dtype=torch.bfloat16,
        attn_implementation="sdpa",
    ).to(device)
    model.config.use_cache = False
    model.gradient_checkpointing_enable(gradient_checkpointing_kwargs={"use_reentrant": False})
    model.enable_input_require_grads()

    lora_r, lora_alpha, lora_dropout = 16, 32, 0.05
    trainable_params = inject_lora(model, r=lora_r, alpha=lora_alpha, dropout=lora_dropout)
    trainable_count = sum(p.numel() for p in trainable_params)
    check_vram()

    epochs = 4
    grad_accum = 8
    max_repairs_per_epoch = 256
    lr = 2.5e-4
    min_lr = 1e-5
    weight_decay = 0.01
    contrast_weight = 0.35
    margin_beta = 2.0
    margin_gamma = 0.5

    steps_per_epoch = math.ceil((len(single_records) + min(max_repairs_per_epoch, len(repair_records))) / grad_accum)
    total_opt_steps = steps_per_epoch * epochs
    warmup_steps = max(4, int(0.05 * total_opt_steps))

    optimizer = torch.optim.AdamW(trainable_params, lr=lr, weight_decay=weight_decay)

    def set_lr(step: int) -> float:
        if step < warmup_steps:
            cur_lr = lr * float(step + 1) / float(warmup_steps)
        else:
            progress = min(1.0, float(step - warmup_steps) / float(max(1, total_opt_steps - warmup_steps)))
            cur_lr = min_lr + 0.5 * (lr - min_lr) * (1.0 + math.cos(math.pi * progress))
        for pg in optimizer.param_groups:
            pg["lr"] = cur_lr
        return cur_lr

    model.train()
    rng = random.Random(seed)
    opt_step = 0
    epoch_logs = []

    for ep in range(epochs):
        ep_t0 = time.monotonic()
        # Build deterministic per-epoch schedule: all 512 single-shot + 256 stratified repairs.
        schedule: list[tuple[str, list[int], int, list[int] | None, int]] = []
        for rec in single_records:
            negs = rec["negs"]
            if negs:
                n_ids, n_start, _ = negs[ep % len(negs)]
                schedule.append(("single", rec["pos_ids"], rec["pos_start"], n_ids, n_start))
            else:
                schedule.append(("single", rec["pos_ids"], rec["pos_start"], None, 0))

        rep_shuffled = list(repair_records)
        rng.shuffle(rep_shuffled)
        for rec in rep_shuffled[:max_repairs_per_epoch]:
            vs = rec["variants"]
            p_ids, p_start, n_ids, n_start, _ = vs[ep % len(vs)]
            schedule.append(("repair", p_ids, p_start, n_ids, n_start))
        rng.shuffle(schedule)

        optimizer.zero_grad(set_to_none=True)
        ep_sft_sum = 0.0
        ep_margin_sum = 0.0
        ep_margin_hits = 0
        ep_margin_cnt = 0
        accum_cnt = 0

        for idx, (_kind, p_ids, p_start, n_ids, n_start) in enumerate(schedule):
            s_pos = sequence_mean_logprob(model, p_ids, p_start, device)
            sft_loss = -s_pos
            if n_ids is not None:
                s_neg = sequence_mean_logprob(model, n_ids, n_start, device)
                margin_loss = -F.logsigmoid(margin_beta * (s_pos - s_neg - margin_gamma))
                loss = sft_loss + contrast_weight * margin_loss
                ep_margin_sum += float(margin_loss.detach().item())
                ep_margin_hits += int(float(s_pos.detach().item()) > float(s_neg.detach().item()))
                ep_margin_cnt += 1
            else:
                loss = sft_loss
            ep_sft_sum += float(sft_loss.detach().item())

            remaining = len(schedule) - (idx - accum_cnt)
            denom = float(min(grad_accum, remaining))
            (loss / denom).backward()
            accum_cnt += 1

            if accum_cnt == grad_accum or idx == len(schedule) - 1:
                torch.nn.utils.clip_grad_norm_(trainable_params, max_norm=1.0)
                set_lr(opt_step)
                optimizer.step()
                optimizer.zero_grad(set_to_none=True)
                opt_step += 1
                accum_cnt = 0
                check_vram()

        ep_sec = time.monotonic() - ep_t0
        log_row = {
            "epoch": ep + 1,
            "examples": len(schedule),
            "mean_sft_loss": round(ep_sft_sum / len(schedule), 5),
            "mean_margin_loss": round(ep_margin_sum / max(1, ep_margin_cnt), 5),
            "contrastive_pair_acc": round(ep_margin_hits / max(1, ep_margin_cnt), 5),
            "elapsed_s": round(ep_sec, 2),
            "peak_dmem_mib": round(peak_dmem_bytes / MIB, 2),
        }
        epoch_logs.append(log_row)
        print(f"[x37 train] {json.dumps(log_row)}", flush=True)

    peak_cuda_alloc = int(torch.cuda.max_memory_allocated(device))
    peak_cuda_reserved = int(torch.cuda.max_memory_reserved(device))
    check_vram()

    # Move to CPU FIRST and release all CUDA memory before merging LoRA into base BF16 weights.
    model.eval()
    model_cpu = model.to("cpu")
    del model, optimizer, trainable_params
    gc.collect()
    torch.cuda.empty_cache()
    torch.cuda.synchronize()
    merged_layers = merge_and_unwrap_lora(model_cpu)

    state = model_cpu.state_dict()
    save_tensors = {}
    for k in orig_weight_keys:
        if k not in state:
            raise KeyError(f"merged state_dict missing original weight key: {k}")
        save_tensors[k] = state[k].detach().to(dtype=torch.bfloat16, device="cpu").contiguous().clone()

    if merged_dir.exists():
        shutil.rmtree(merged_dir)
    merged_dir.mkdir(parents=True, exist_ok=True)
    merged_weights_path = merged_dir / "model.safetensors"
    save_file(save_tensors, str(merged_weights_path), metadata={"format": "pt"})

    for aux in AUX_FILES_TO_COPY:
        src = BASE_MODEL_DIR / aux
        if src.is_file():
            shutil.copy2(src, merged_dir / aux)

    del model_cpu, state, save_tensors
    gc.collect()

    merged_weights_sha = sha256_file(merged_weights_path)
    merged_weights_bytes = merged_weights_path.stat().st_size

    receipt = {
        "schema": "violet-x37-lora-train-receipt-v1",
        "torch_version": torch.__version__,
        "cuda_device": cuda_device_name,
        "base_model_dir": str(BASE_MODEL_DIR),
        "base_weights_sha256": actual_base_sha,
        "train_flywheel_path": str(flywheel_path),
        "train_flywheel_sha256": actual_flywheel_sha,
        "overlap_audit": audit,
        "hyperparameters": {
            "lora_r": lora_r,
            "lora_alpha": lora_alpha,
            "lora_dropout": lora_dropout,
            "target_projections": list(TARGET_PROJECTIONS),
            "merged_linear_count": merged_layers,
            "trainable_params": trainable_count,
            "epochs": epochs,
            "grad_accum": grad_accum,
            "max_repairs_per_epoch": max_repairs_per_epoch,
            "lr": lr,
            "min_lr": min_lr,
            "weight_decay": weight_decay,
            "contrast_weight": contrast_weight,
            "margin_beta": margin_beta,
            "margin_gamma": margin_gamma,
            "seed": seed,
            "total_optimizer_steps": opt_step,
        },
        "epoch_logs": epoch_logs,
        "vram": {
            "peak_cuda_allocated_bytes": peak_cuda_alloc,
            "peak_cuda_reserved_bytes": peak_cuda_reserved,
            "peak_dmem_bytes": peak_dmem_bytes,
            "peak_dmem_mib": round(peak_dmem_bytes / MIB, 2),
            "soft_cap_mib": VRAM_SOFT_CAP_BYTES // MIB,
        },
        "merged_output": {
            "dir": str(merged_dir),
            "weights_file": str(merged_weights_path),
            "weights_bytes": merged_weights_bytes,
            "weights_sha256": merged_weights_sha,
            "tensor_count": len(orig_weight_keys),
        },
        "wall_seconds": round(time.monotonic() - t_start, 2),
    }
    receipt_path.parent.mkdir(parents=True, exist_ok=True)
    raw_receipt = json.dumps(receipt, indent=2) + "\n"
    receipt_path.write_text(raw_receipt)
    (merged_dir / "train_receipt.json").write_text(raw_receipt)
    print(f"[x37 train] COMPLETE merged_sha256={merged_weights_sha} peak_dmem={peak_dmem_bytes / MIB:.1f} MiB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
