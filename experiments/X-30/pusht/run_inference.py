"""Expose to the released LeWM only the published model and a case input stream."""
import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SURVEY = HERE.parents[1] / "intelligence-modules" / "latents"
ATLAS = HERE.parents[1] / "capability-atlas" / "latent"
sys.path.insert(0, str(SURVEY))
from run_offline import LEWM, REGISTRY, mount_extra, sandbox, weights


def run_model():
    model = weights("lewm-pusht")
    upstream = REGISTRY / "implementations" / LEWM
    mounts = [(HERE / "predict.py", "/adapter/predict.py"),
              (ATLAS / "world.py", "/adapter/world.py"),
              (SURVEY / "infer_pusht.py", "/adapter/infer_pusht.py"),
              (model / "weights.pt", "/weights"), (model / "config.json", "/config.json"),
              (upstream / "module.py", "/adapter/lewm_module.py"),
              (upstream / "jepa.py", "/adapter/lewm_jepa.py"),
              (REGISTRY / "runtime/cram-extras/einops", "/extra/einops")]
    mounts += mount_extra("PIL") + mount_extra("pillow")
    return sandbox(["/adapter/predict.py"], mounts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stream", nargs=3, type=Path, metavar=("INPUT", "OUTPUT", "DIAGNOSTICS"))
    args = parser.parse_args()
    if args.stream is None:
        return run_model()
    case, prediction, diagnostics = args.stream
    with case.open() as source, prediction.open("x") as output, diagnostics.open("x") as logs:
        return subprocess.run([sys.executable, "-B", __file__], stdin=source,
                              stdout=output, stderr=logs, check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
