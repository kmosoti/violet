#!/usr/bin/python3
"""Bounded GPU runner for Study X-37 (LoRA flywheel training + K=1/K=3 gate-guided inference)."""
from __future__ import annotations

from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
GPU_MANIFEST = Path(__file__).resolve().with_name("gpu.json")
X35_RUNS = Path("/data/violet/x35-runs")
X37_RUNS = Path("/data/violet/x37-runs")
MERGED_LORA_DIR = X37_RUNS / "qwen05b-flywheel-lora-merged"
TRAIN_FLYWHEEL_PATH = X37_RUNS / "train_flywheel.json"
NOMINATION_PATH = X37_RUNS / "confirm_nomination.json"
DEFAULT_GATE_BINARY = X37_RUNS / "bin/leonardo-lexical"
BDF = "00000000:01:00.0"
DMEM_KEY = f"nvidia/{BDF}/vidmem"

PINNED_PYTHONPATH = (
    "/home/kmosoti/.cache/violet/x31-gpu-cu126/site-packages:"
    "/data/violet/composite-v1/proposals/upstream/venv/lib/python3.12/site-packages"
)


def sha256_file(path: Path) -> str:
    with path.open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def current_cgroup_dir() -> Path | None:
    try:
        for line in Path("/proc/self/cgroup").read_text().splitlines():
            if line.startswith("0::/"):
                return Path("/sys/fs/cgroup") / line[4:]
    except OSError:
        return None
    return None


def sample_vram_bytes(cg_dir: Path | None) -> int:
    if cg_dir is not None:
        try:
            for line in (cg_dir / "dmem.current").read_text().splitlines():
                parts = line.split()
                if len(parts) == 2 and parts[0] == DMEM_KEY:
                    return int(parts[1])
        except OSError:
            pass
    return 0


def sample_proc_rss_bytes(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmHWM:"):
                return int(line.split()[1]) * 1024
    except OSError:
        pass
    return 0


def wait_vram_zero(cg_dir: Path | None, timeout_s: float = 5.0) -> int:
    deadline = time.monotonic() + timeout_s
    cur = sample_vram_bytes(cg_dir)
    while cur > 0 and time.monotonic() < deadline:
        time.sleep(0.05)
        cur = sample_vram_bytes(cg_dir)
    return cur


def http_json(url: str, payload: dict | None = None, timeout: float = 30.0) -> tuple[int, dict | str]:
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    headers = {"Content-Type": "application/json"} if data is not None else {}
    req = urllib.request.Request(url, data=data, headers=headers, method="POST" if data is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            try:
                return resp.status, json.loads(raw)
            except json.JSONDecodeError:
                return resp.status, raw
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", errors="replace")
    except Exception as e:
        return 0, str(e)


def wait_server_ready(proc: subprocess.Popen, health_url: str, timeout_s: float = 120.0) -> float:
    t0 = time.monotonic()
    deadline = t0 + timeout_s
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"mistralrs server exited early with code {proc.returncode}")
        code, _ = http_json(health_url, None, timeout=2.0)
        if code == 200:
            return (time.monotonic() - t0) * 1000.0
        time.sleep(0.15)
    raise TimeoutError(f"server did not become ready within {timeout_s}s at {health_url}")


def stop_proc_cleanly(proc: subprocess.Popen, cg_dir: Path | None) -> None:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5.0)
    wait_vram_zero(cg_dir, timeout_s=3.0)


class LiveRustGate:
    """Persistent JSONL client to the compiled Rust `leonardo-lexical gate-check-single --jsonl`."""

    def __init__(self, binary: Path):
        if not binary.is_file():
            raise FileNotFoundError(f"compiled leonardo-lexical binary not found at {binary}")
        self.binary = binary
        self.binary_sha256 = sha256_file(binary)
        self.proc = subprocess.Popen(
            [str(binary), "gate-check-single", "--jsonl"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )

    def check(self, case: dict, raw_output: str, model_id: str, latency_ms: float) -> tuple[dict, float]:
        req = {
            "case": {
                "cluster_id": case["cluster_id"],
                "split": case["split"],
                "domain_context": case["domain_context"],
                "source_prose": case["source_prose"],
                "spec_frame_digest": case["spec_frame_digest"],
            },
            "raw_output": raw_output,
            "model_id": model_id,
            "decoding_mode": "constrained",
            "latency_ms": latency_ms,
        }
        t0 = time.monotonic()
        assert self.proc.stdin is not None and self.proc.stdout is not None
        self.proc.stdin.write(json.dumps(req) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        gate_ms = (time.monotonic() - t0) * 1000.0
        if not line:
            err = self.proc.stderr.read() if self.proc.stderr else ""
            raise RuntimeError(f"leonardo-lexical gate-check-single exited unexpectedly: {err}")
        return json.loads(line), gate_ms

    def close(self) -> None:
        if self.proc.stdin:
            try:
                self.proc.stdin.close()
            except OSError:
                pass
        if self.proc.poll() is None:
            try:
                self.proc.wait(timeout=3.0)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=3.0)


def run_train_lora_slot(reg: dict, out_dir: Path, cg_dir: Path | None) -> dict:
    trainer_py = Path(reg["trainer_python"])
    trainer_script = ROOT / reg["trainer_script"]
    expected_flywheel_sha = reg["train_flywheel_sha256"]
    if not TRAIN_FLYWHEEL_PATH.is_file():
        raise FileNotFoundError(f"missing train flywheel dataset: {TRAIN_FLYWHEEL_PATH}")
    actual_sha = sha256_file(TRAIN_FLYWHEEL_PATH)
    if actual_sha != expected_flywheel_sha:
        raise ValueError(f"train_flywheel.json sha256 mismatch: {actual_sha} != {expected_flywheel_sha}")

    train_receipt_path = out_dir / "train_receipt.json"
    log_path = out_dir / "train_lora.log"
    env = os.environ.copy()
    env["PYTHONPATH"] = PINNED_PYTHONPATH
    # Avoid CUDA 13.5 toolkit LD_LIBRARY_PATH colliding with torch 2.8.0+cu126 bundled nvidia wheels.
    env["LD_LIBRARY_PATH"] = "/usr/lib64"
    env["HF_HUB_OFFLINE"] = "1"
    env["TRANSFORMERS_OFFLINE"] = "1"

    cmd = [
        str(trainer_py),
        "-I",
        "-B",
        str(trainer_script),
        str(TRAIN_FLYWHEEL_PATH),
        expected_flywheel_sha,
        str(MERGED_LORA_DIR),
        str(train_receipt_path),
    ]
    peak_vram = 0
    peak_rss = 0
    t0 = time.monotonic()
    with log_path.open("wb") as log_f:
        proc = subprocess.Popen(cmd, env=env, stdout=log_f, stderr=subprocess.STDOUT)
        try:
            while proc.poll() is None:
                peak_vram = max(peak_vram, sample_vram_bytes(cg_dir))
                peak_rss = max(peak_rss, sample_proc_rss_bytes(proc.pid))
                time.sleep(0.15)
            rc = proc.wait()
        finally:
            if proc.poll() is None:
                stop_proc_cleanly(proc, cg_dir)
    final_vram = wait_vram_zero(cg_dir, timeout_s=5.0)
    if rc != 0:
        tail = log_path.read_text(errors="replace")[-2000:]
        raise RuntimeError(f"train_lora.py failed with exit {rc}:\n{tail}")
    if final_vram != 0:
        raise RuntimeError(f"train_lora child retained VRAM after exit: {final_vram} bytes")

    train_receipt = json.loads(train_receipt_path.read_text())
    return {
        "schema": "violet-x37-gpu-slot-receipt-v1",
        "slot": "train-lora",
        "split": "train",
        "train_flywheel_sha256": actual_sha,
        "train_receipt_path": str(train_receipt_path),
        "train_receipt_sha256": sha256_file(train_receipt_path),
        "merged_dir": str(MERGED_LORA_DIR),
        "merged_weights_sha256": train_receipt["merged_output"]["weights_sha256"],
        "peak_vram_bytes": max(peak_vram, train_receipt["vram"]["peak_dmem_bytes"]),
        "peak_ram_bytes": peak_rss,
        "final_vram_bytes": final_vram,
        "wall_seconds": round(time.monotonic() - t0, 2),
    }


def run_inference_arm(
    arm_id: str,
    model_dir: Path,
    gguf_file: Path | None,
    engine_bin: Path,
    gate_bin: Path,
    prompts_data: dict,
    k_ticks: int,
    out_dir: Path,
    cg_dir: Path | None,
) -> dict:
    split = prompts_data["split"]
    sys_prompt = prompts_data["system_prompt"]
    cir_schema = prompts_data["cir_json_schema"]
    cases = prompts_data["cases"]

    port = pick_free_port()
    peak_vram = 0
    peak_rss = 0
    log_path = out_dir / f"{arm_id}.server.log"

    env = os.environ.copy()
    env["HF_HUB_OFFLINE"] = "1"
    env["TRANSFORMERS_OFFLINE"] = "1"

    tmp_toml = None
    tmp_gguf_dir = None
    serve_dir = model_dir
    if gguf_file is not None:
        tmp_gguf_dir = Path(tempfile.mkdtemp(prefix="x37-gguf-"))
        (tmp_gguf_dir / gguf_file.name).symlink_to(gguf_file)
        serve_dir = tmp_gguf_dir

    kv_tokens = 3072 if k_ticks > 1 else 2048
    toml_lines = [
        'command = "serve"',
        "[server]",
        'host = "127.0.0.1"',
        f"port = {port}",
        "no_ui = true",
        "[runtime]",
        "max_seqs = 1",
        "prefix_cache_n = 0",
        "[paged_attn]",
        'mode = "auto"',
        f'kv_cache = "{kv_tokens}tokens"',
        "[[models]]",
        f'model_id = "{serve_dir}"',
    ]
    if gguf_file is not None:
        toml_lines.append(f"max_model_len = {kv_tokens}")
        toml_lines.append("[models.format]")
        toml_lines.append(f'quantized_file = "{gguf_file.name}"')
    tmp_f = tempfile.NamedTemporaryFile("w", suffix=".toml", delete=False)
    tmp_f.write("\n".join(toml_lines) + "\n")
    tmp_f.close()
    tmp_toml = Path(tmp_f.name)

    cmd = [
        str(engine_bin),
        "--seed", "42",
        "--token-source", "none",
        "from-config",
        "--file", str(tmp_toml),
    ]
    health_url = f"http://127.0.0.1:{port}/v1/models"

    def update_peaks(pid: int) -> None:
        nonlocal peak_vram, peak_rss
        peak_vram = max(peak_vram, sample_vram_bytes(cg_dir))
        peak_rss = max(peak_rss, sample_proc_rss_bytes(pid))

    gate = LiveRustGate(gate_bin) if k_ticks > 1 else None
    gate_sha = gate.binary_sha256 if gate is not None else None

    with log_path.open("wb") as log_f:
        proc = subprocess.Popen(cmd, env=env, stdout=log_f, stderr=subprocess.STDOUT)
        try:
            cold_load_ms = wait_server_ready(proc, health_url, timeout_s=120.0)
            update_peaks(proc.pid)

            served_model = arm_id
            code, info = http_json(health_url, None, timeout=5.0)
            if code == 200 and isinstance(info, dict) and info.get("data"):
                served_model = info["data"][0]["id"]

            # Warmup request (excluded from warm cluster latencies)
            constrained_style = "response_format"
            warm_req = {
                "model": served_model,
                "messages": [
                    {"role": "system", "content": "Output valid JSON."},
                    {"role": "user", "content": "Return status abstain_ambiguous with empty lists."},
                ],
                "temperature": 0.0,
                "max_tokens": 32,
                "seed": 42,
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {"name": "cir_proposal", "schema": cir_schema},
                },
            }
            code, _ = http_json(f"http://127.0.0.1:{port}/v1/chat/completions", warm_req, timeout=30.0)
            if code != 200:
                warm_req.pop("response_format", None)
                warm_req["grammar"] = {"type": "json_schema", "value": cir_schema}
                code2, _ = http_json(f"http://127.0.0.1:{port}/v1/chat/completions", warm_req, timeout=30.0)
                if code2 == 200:
                    constrained_style = "grammar"
                else:
                    raise RuntimeError(f"mistralrs constrained warmup failed: {code} / {code2}")
            update_peaks(proc.pid)

            drafts = []
            ticks_histogram = {str(t): 0 for t in range(1, k_ticks + 1)}
            repairs_attempted = 0
            repairs_admitted = 0

            for case in cases:
                messages = [
                    {"role": "system", "content": sys_prompt},
                    {"role": "user", "content": case["user_prompt"]},
                ]
                tick_traces = []
                cum_gen_ms = 0.0
                cum_inter_gate_ms = 0.0
                total_ptok = 0
                total_ctok = 0
                final_raw = ""
                final_err = None
                last_nonempty_raw = ""
                t_case_start = time.monotonic()

                for tick in range(1, k_ticks + 1):
                    payload = {
                        "model": served_model,
                        "messages": messages,
                        "temperature": 0.0,
                        "max_tokens": 180,
                        "seed": 42,
                    }
                    if constrained_style == "response_format":
                        payload["response_format"] = {
                            "type": "json_schema",
                            "json_schema": {"name": "cir_proposal", "schema": cir_schema},
                        }
                    else:
                        payload["grammar"] = {"type": "json_schema", "value": cir_schema}

                    t0 = time.monotonic()
                    code, resp = http_json(f"http://127.0.0.1:{port}/v1/chat/completions", payload, timeout=25.0)
                    gen_ms = (time.monotonic() - t0) * 1000.0
                    update_peaks(proc.pid)

                    raw_out = ""
                    ptok = None
                    ctok = None
                    err = None
                    if code == 200 and isinstance(resp, dict):
                        choices = resp.get("choices") or []
                        if choices:
                            raw_out = (choices[0].get("message") or {}).get("content") or ""
                        usage = resp.get("usage") or {}
                        ptok = usage.get("prompt_tokens")
                        ctok = usage.get("completion_tokens")
                        if isinstance(ptok, int):
                            total_ptok += ptok
                        if isinstance(ctok, int):
                            total_ctok += ctok
                    else:
                        err = f"http_{code}: {str(resp)[:240]}"

                    cum_gen_ms += gen_ms
                    if raw_out:
                        last_nonempty_raw = raw_out

                    if k_ticks == 1:
                        final_raw = raw_out
                        final_err = err
                        ticks_histogram["1"] += 1
                        break

                    # Live Rust Z3+Varisat Separating-Witness gate check between ticks!
                    assert gate is not None
                    if err is None:
                        gate_resp, gate_ms = gate.check(case, raw_out, arm_id, gen_ms)
                        repair_prompt = gate_resp.pop("repair_user_prompt", "")
                        vrep = gate_resp
                    else:
                        gate_ms = 0.0
                        repair_prompt = ""
                        vrep = None

                    tick_traces.append({
                        "tick": tick,
                        "raw_output": raw_out,
                        "latency_ms": round(gen_ms, 3),
                        "gate_latency_ms": round(gate_ms, 3),
                        "prompt_tokens": ptok,
                        "completion_tokens": ctok,
                        "error": err,
                        "violation_report": vrep,
                    })

                    elapsed_ms = (time.monotonic() - t_case_start) * 1000.0
                    admitted = bool(vrep and vrep.get("admitted"))
                    abstained = bool(vrep and vrep.get("status") == "abstained_by_model")
                    if admitted or abstained or tick == k_ticks or elapsed_ms >= 8000.0:
                        if err is not None and last_nonempty_raw:
                            final_raw = last_nonempty_raw
                            final_err = None
                        else:
                            final_raw = raw_out
                            final_err = err
                        ticks_histogram[str(tick)] += 1
                        if tick > 1 and admitted:
                            repairs_admitted += 1
                        break

                    # Deliberate further on concrete ViolationReport feedback!
                    repairs_attempted += 1
                    cum_inter_gate_ms += gate_ms
                    messages.append({"role": "assistant", "content": raw_out})
                    messages.append({"role": "user", "content": repair_prompt})

                draft_entry = {
                    "cluster_id": case["cluster_id"],
                    "model_id": arm_id,
                    "decoding_mode": "constrained",
                    "raw_output": final_raw,
                    "latency_ms": round(cum_gen_ms + cum_inter_gate_ms, 3),
                    "prompt_tokens": total_ptok or None,
                    "completion_tokens": total_ctok or None,
                    "error": final_err,
                }
                if k_ticks > 1:
                    draft_entry["ticks"] = tick_traces
                drafts.append(draft_entry)

            out_file = out_dir / f"drafts_{arm_id}_constrained_k{k_ticks}.json"
            draft_doc = {
                "schema": "violet-x37-frozen-drafts-v1",
                "split": split,
                "model_id": arm_id,
                "decoding_mode": "constrained",
                "k_ticks": k_ticks,
                "drafts": drafts,
            }
            raw_bytes = (json.dumps(draft_doc, indent=2) + "\n").encode("utf-8")
            out_file.write_bytes(raw_bytes)
            return {
                "arm_id": arm_id,
                "split": split,
                "k_ticks": k_ticks,
                "constrained_style": constrained_style,
                "gate_binary_sha256": gate_sha,
                "cold_load_ms": round(cold_load_ms, 2),
                "peak_vram_bytes": peak_vram,
                "peak_ram_bytes": peak_rss,
                "ticks_histogram": ticks_histogram,
                "repairs_attempted": repairs_attempted,
                "repairs_admitted": repairs_admitted,
                "drafts_path": str(out_file),
                "drafts_sha256": sha256(raw_bytes).hexdigest(),
                "count": len(drafts),
                "errors": sum(1 for d in drafts if d["error"] is not None),
                "mean_latency_ms": round(sum(d["latency_ms"] for d in drafts) / len(drafts), 3),
            }
        finally:
            if gate is not None:
                gate.close()
            stop_proc_cleanly(proc, cg_dir)
            if tmp_toml is not None and tmp_toml.exists():
                try:
                    tmp_toml.unlink()
                except OSError:
                    pass
            if tmp_gguf_dir is not None and tmp_gguf_dir.exists():
                shutil.rmtree(tmp_gguf_dir, ignore_errors=True)


def resolve_arm_assets(arm_id: str, reg: dict, expected_merged_sha: str | None = None) -> tuple[Path, Path | None, int, str]:
    if arm_id == "qwen15b-k3":
        m_info = reg["manifests"]["qwen2.5-coder-1.5b-instruct-q4_k_m"]
        m_path = ROOT / m_info["path"]
        if sha256_file(m_path) != m_info["sha256"]:
            raise ValueError(f"manifest digest mismatch for {m_path}")
        manifest = json.loads(m_path.read_text())
        local_dir = Path(manifest["local_dir"]).resolve()
        gguf_path = local_dir / manifest["primary_weight"]["file"]
        w_sha = sha256_file(gguf_path)
        if w_sha != manifest["primary_weight"]["sha256"]:
            raise ValueError(f"GGUF digest mismatch for {gguf_path}")
        return local_dir, gguf_path, 3, w_sha
    if arm_id in ("qwen05b-lora-k1", "qwen05b-lora-k3"):
        k = 1 if arm_id.endswith("-k1") else 3
        weights_path = MERGED_LORA_DIR / "model.safetensors"
        tr_path = MERGED_LORA_DIR / "train_receipt.json"
        if not weights_path.is_file() or not tr_path.is_file():
            raise FileNotFoundError(f"merged LoRA checkpoint missing in {MERGED_LORA_DIR}")
        tr = json.loads(tr_path.read_text())
        w_sha = sha256_file(weights_path)
        if w_sha != tr["merged_output"]["weights_sha256"]:
            raise ValueError("merged LoRA weights digest differs from train_receipt.json")
        if expected_merged_sha and w_sha != expected_merged_sha:
            raise ValueError("merged LoRA weights digest differs from confirm_nomination.json")
        return MERGED_LORA_DIR, None, k, w_sha
    raise ValueError(f"unsupported X-37 arm_id: {arm_id}")


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: invoke_gpu.py <slot> <output_dir>", file=sys.stderr)
        return 2
    slot = sys.argv[1]
    out_dir = Path(sys.argv[2]).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    reg = json.loads(GPU_MANIFEST.read_text())
    if slot not in reg["slots"]:
        raise ValueError(f"unsupported X-37 GPU slot: {slot}")
    cg_dir = current_cgroup_dir()

    if slot == "train-lora":
        receipt = run_train_lora_slot(reg, out_dir, cg_dir)
        (out_dir / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
        print(json.dumps(receipt, indent=2))
        return 0

    eng_info = reg["engines"]["mistralrs-v0.9.5"]
    engine_bin = Path(eng_info["binary"])
    if sha256_file(engine_bin) != eng_info["sha256"]:
        raise ValueError(f"mistralrs engine digest mismatch for {engine_bin}")

    gate_info = reg["engines"].get("leonardo-lexical")
    if gate_info is not None:
        gate_bin = Path(gate_info["binary"])
        if sha256_file(gate_bin) != gate_info["sha256"]:
            raise ValueError(f"leonardo-lexical gate binary digest mismatch for {gate_bin}")
    else:
        gate_bin = DEFAULT_GATE_BINARY

    expected_merged_sha = None
    if slot == "confirm":
        if not NOMINATION_PATH.is_file():
            raise ValueError(f"missing pre-confirm nomination file: {NOMINATION_PATH}")
        nom = json.loads(NOMINATION_PATH.read_text())
        arm_id = nom["nominated_arm"]
        expected_merged_sha = nom.get("merged_weights_sha256")
        split = "confirm"
    else:
        split = "dev"
        arm_id = slot.removeprefix("dev-")

    prompts_path = X35_RUNS / f"prompts_{split}.json"
    prompts_raw = prompts_path.read_bytes()
    prompts_sha = sha256(prompts_raw).hexdigest()
    if prompts_sha != reg["prompts_sha256"][split]:
        raise ValueError(f"prompts_{split}.json sha256 mismatch: {prompts_sha}")
    prompts_data = json.loads(prompts_raw)

    model_dir, gguf_file, k_ticks, weights_sha = resolve_arm_assets(arm_id, reg, expected_merged_sha)
    run_res = run_inference_arm(
        arm_id=arm_id,
        model_dir=model_dir,
        gguf_file=gguf_file,
        engine_bin=engine_bin,
        gate_bin=gate_bin,
        prompts_data=prompts_data,
        k_ticks=k_ticks,
        out_dir=out_dir,
        cg_dir=cg_dir,
    )
    run_res["weights_sha256"] = weights_sha

    receipt = {
        "schema": "violet-x37-gpu-slot-receipt-v1",
        "slot": slot,
        "split": split,
        "prompts_sha256": prompts_sha,
        "run": run_res,
    }
    (out_dir / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
