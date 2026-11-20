"""Run the frozen video and single-frame control conditions in the offline sandbox."""

from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryFile
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "visual-control"))
from launch import LIBS, PILLOW, RUNTIME, digest, sandbox_argv, write_new


MODEL_REVISION = "4aa02df83918538fc21cfaf576382fa20e489a80"
WEIGHTS_SHA256 = "35aeab96e8513d9cc60ee08c1642dd121c86452c926ce3599b3317896a320396"
TORCHVISION_SHA256 = "ae459d4509d3b837b978dc6c66106601f916b6d2cda75c137e3f5f48324ce1da"
ASSETS = ("config.json", "model.safetensors", "video_preprocessor_config.json")
DEPENDENCIES = Path("/data/violet/x29-runs/dynamics/assets/xlstm/deps")
DEPS = ("transformers", "transformers-4.57.6.dist-info", "tokenizers", "tokenizers-0.22.2.dist-info")
IDS = [f"clip-{index:02}" for index in range(4)]
MODES = ("video", "frame_7_repeated")
BYTE_LIMIT = 128 * 1024


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("commit")
    args = parser.parse_args()
    git_revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if git_revision != args.commit:
        raise ValueError("runner differs from immutable requested commit")
    subprocess.run(["git", "diff", "--exit-code", git_revision, "--", str(HERE)], check=True)
    release_file = args.bundle / "model-manifest.json"
    release = json.loads(release_file.read_bytes())
    checkpoint = args.bundle / "model"
    hashes = {row["path"]: row["sha256"] for row in release["files"]}
    if release["revision"] != MODEL_REVISION or hashes["model.safetensors"] != WEIGHTS_SHA256:
        raise ValueError("unexpected V-JEPA 2 checkpoint identity")
    if any(digest(checkpoint / name) != hashes[name] for name in ASSETS):
        raise ValueError("checkpoint assets differ from registry")
    torchvision = args.bundle / "runtime/torchvision"
    wheel = torchvision.parent / "torchvision-0.23.0+cpu-cp312-cp312-manylinux_2_28_x86_64.whl"
    if digest(wheel) != TORCHVISION_SHA256:
        raise ValueError("torchvision wheel differs from the pinned CPU registry")
    records = args.inputs / "clips.json"
    clips = json.loads(records.read_bytes())
    if [row["id"] for row in clips] != IDS:
        raise ValueError("expected four ordered validation clips")
    args.output.mkdir(mode=0o700)
    mounts = [
        (RUNTIME / "python/cpython-3.12-linux-x86_64-gnu", "/runtime/python"),
        (RUNTIME / "venv/lib/python3.12/site-packages", "/runtime/packages"),
        (HERE / "predict.py", "/candidate/predict.py"),
        (records, "/input/clips.json"),
        (torchvision, "/runtime/torchvision"),
    ]
    mounts.extend((PILLOW / name, f"/runtime/pillow/{name}")
                  for name in ("PIL", "pillow.libs", "pillow-12.2.0.dist-info"))
    mounts.extend((DEPENDENCIES / name, f"/runtime/deps/{name}") for name in DEPS)
    mounts.extend((checkpoint / name, f"/checkpoint/{name}") for name in ASSETS)
    mounts.extend((args.inputs / f"{clip_id}.rgb", f"/input/{clip_id}.rgb") for clip_id in IDS)
    mounts.extend((Path("/usr/lib64") / name, f"/lib64/{name}") for name in LIBS)
    env = {
        "PYTHONPATH": "/runtime/deps:/runtime/torchvision:/runtime/packages:/runtime/pillow",
        "HOME": "/out",
        "HF_HOME": "/out",
        "HF_HUB_OFFLINE": "1",
        "TRANSFORMERS_OFFLINE": "1",
        "HF_HUB_DISABLE_TELEMETRY": "1",
        "PYTHONNOUSERSITE": "1",
        "TOKENIZERS_PARALLELISM": "false",
        "CUDA_VISIBLE_DEVICES": "",
        "OMP_NUM_THREADS": "4",
        "MKL_NUM_THREADS": "4",
    }
    command = ["/runtime/python/bin/python3.12", "-B", "-s", "/candidate/predict.py"]
    sandbox = sandbox_argv(command, mounts, environment=env, dev_null=True)
    sandbox[1:1] = ["--dev-bind", "/dev/urandom", "/dev/urandom"]
    start = monotonic_ns()
    with TemporaryFile() as stdout, TemporaryFile() as stderr:
        try:
            status = subprocess.run(sandbox, env={}, stdout=stdout, stderr=stderr, timeout=420).returncode
        except subprocess.TimeoutExpired:
            status = 124
        elapsed = monotonic_ns() - start
        stdout.seek(0)
        stderr.seek(0)
        output = stdout.read(BYTE_LIMIT + 1)
        diagnostic = stderr.read(BYTE_LIMIT)
    write_new(args.output / "stderr.log", diagnostic)
    write_new(args.output / "candidate.stdout", output)
    if len(output) > BYTE_LIMIT:
        status = 90
    malformed = None
    if status == 0:
        try:
            rows = [json.loads(line) for line in output.splitlines()]
            seen = {(row["id"], row["mode"]) for row in rows}
            expected = {(clip["id"], mode) for clip in clips for mode in MODES}
            if seen != expected or len(rows) != len(seen):
                raise ValueError("prediction frame disagrees with the frozen clips and arms")
            hashes = {clip["id"]: clip["rgb_sha256"] for clip in clips}
            for row in rows:
                if row["source_rgb_sha256"] != hashes[row["id"]]:
                    raise ValueError("candidate did not read the same source clip")
                predicted = row["predicted"]
                if len(set(predicted)) != 5 or len(predicted) != 5 or any(type(i) is not int or not 0 <= i < 174 for i in predicted):
                    raise ValueError("invalid predicted class list")
        except (KeyError, TypeError, ValueError) as error:
            malformed = str(error)
            status = 91
    evidence = {
        "source_revision": git_revision,
        "model_revision": MODEL_REVISION,
        "weights_sha256": WEIGHTS_SHA256,
        "model_manifest_sha256": digest(release_file),
        "dataset_sha256": digest(records),
        "candidate_sha256": digest(HERE / "predict.py"),
        "torchvision_wheel_sha256": TORCHVISION_SHA256,
        "torch_record_sha256": digest(RUNTIME / "venv/lib/python3.12/site-packages/torch-2.8.0+cpu.dist-info/RECORD"),
        "transformers_record_sha256": digest(DEPENDENCIES / "transformers-4.57.6.dist-info/RECORD"),
        "command_wall_ns": elapsed,
        "candidate_exit": status,
        "malformed": malformed,
    }
    if status == 0:
        write_new(args.output / "predictions.jsonl", output)
        evidence["prediction_sha256"] = digest(args.output / "predictions.jsonl")
    write_new(args.output / "inference.json", (json.dumps(evidence, indent=2) + "\n").encode())
    if status:
        sys.stderr.write(diagnostic.decode(errors="replace"))
    return status


if __name__ == "__main__":
    raise SystemExit(main())
