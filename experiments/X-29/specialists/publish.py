"""Publish one scoped specialist module at a time and retain canonical Fabric evidence."""

from argparse import ArgumentParser
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess

from evidence import ARCHIVE, ROOT, binding, load


def canonical(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()


def publish(module, record, attempts, campaign, wait):
    resources = {}
    for name in record.get("x29_attempts", []):
        item = attempts.get(name)
        if item is not None:
            resources[name] = {key: item[key] for key in ("status", "worker", "elapsed_seconds",
                               "memory_peak_bytes", "physical_cores", "source_revision")}
    payload = {"schema": "violet.x29.specialist.module.v1", "study": "X-29",
               "module": module, "evidence": record, "worker_observations": resources}
    slug = re.sub(r"[^a-z0-9.-]+", "-", module.lower())
    content = sha256(canonical(payload)).hexdigest()
    payload["record_id"] = f"x29-native-specialist-{slug}-{content[:20]}"
    encoded = canonical(payload)
    if len(encoded) > 28 * 1024:
        raise ValueError(f"Fabric module needs a scoped summary: {module}")
    archive = ARCHIVE / "module-publication"
    archive.mkdir(mode=0o700, exist_ok=True)
    path = archive / f'{payload["record_id"]}.json'
    if path.is_file():
        if path.read_bytes() != encoded + b"\n":
            raise ValueError(f"immutable module publication payload drifted: {module}")
    else:
        with path.open("xb") as f:
            f.write(encoded + b"\n")
    invocation = [str(ROOT / "experiments/composite/fabric/report"), str(campaign), str(path),
                  "--query-timeout", str(wait)]
    try:
        result = subprocess.run(invocation, capture_output=True, check=False, timeout=wait + 45)
        transcript = result.stdout + result.stderr
    except subprocess.TimeoutExpired as error:
        result = None
        transcript = (error.output or b"") + (error.stderr or b"") + b"\nreporter exceeded its deadline\n"
    observed = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
    log = archive / f'{payload["record_id"]}.{observed}.log'
    with log.open("xb") as f:
        f.write(transcript)
    summary = {"record_id": payload["record_id"], "content_sha256": content,
               "payload": binding(path), "bytes": len(encoded), "reporter_log": binding(log)}
    if result is not None and result.returncode == 1:
        conflict = b"conflict" in transcript or b"already belongs" in transcript
        summary.update(status="conflict" if conflict else "rejected", query_visible=False)
        return summary
    if result is None or result.returncode not in (0, 2):
        summary.update(status="unavailable", query_visible=False)
        return summary
    readback = json.loads(result.stdout)
    if readback["record_sha256"] != sha256(encoded).hexdigest() or readback["record_id"] != payload["record_id"]:
        raise ValueError(f"Fabric reporter returned a different immutable payload: {module}")
    receipt = Path(readback["receipt_path"])
    if load(receipt) != readback or receipt.parent != campaign / "fabric-receipts":
        raise ValueError(f"Fabric reporter receipt differs from on-disk receipt: {module}")
    summary.update({key: readback[key] for key in ("report_id", "record_sha256", "query_visible")})
    summary["receipt"] = binding(receipt)
    if readback["query_visible"]:
        summary.update(status="reported", canonical_id=readback["canonical_id"], source_id=readback["source_id"])
    else:
        summary.update(status="pending_query", pending_reason=readback.get("pending_reason"))
    return summary


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("modules", type=Path)
    parser.add_argument("attempts", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--module", action="append")
    parser.add_argument("--campaign", type=Path, default=ARCHIVE.parent / "telemetry")
    parser.add_argument("--query-timeout", type=int, default=4)
    args = parser.parse_args()
    os.umask(0o077)
    modules = load(args.modules)["modules"]
    attempts = load(args.attempts)["attempts"]
    selected = args.module or list(modules)
    published = {}
    for name in selected:
        published[name] = publish(name, modules[name], attempts, args.campaign.resolve(), args.query_timeout)
        print(name, published[name]["status"], published[name].get("report_id", ""), flush=True)
    with args.output.open("x") as f:
        json.dump({"schema": "violet-x29-specialist-publication-v1", "modules": published}, f, indent=2)
        f.write("\n")
    if any(not item["query_visible"] for item in published.values()):
        raise SystemExit(2)


if __name__ == "__main__":
    main()
