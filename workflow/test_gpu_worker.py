import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import gpu_worker as gpu


class AdmissionTest(unittest.TestCase):
    def test_limit_requires_both_numeric_getter_fields(self):
        reply = "namespace: /sys/fs/cgroup/path\n soft limit: 0 MiB\n hard limit: 512 MiB"
        gpu.numeric_limits(reply, 512)
        for invalid in ("Unable to get memory limit: Not Supported", reply.replace("0 MiB", "1 MiB"),
                        reply.replace("512 MiB", "max"), reply.replace("512 MiB", "1792 MiB")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                gpu.numeric_limits(invalid, 512)

    def test_missing_device_charge_never_counts_as_zero(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            node = root / "dmem.current"
            node.write_text("nvidia/other/vidmem 0\n")
            with self.assertRaises(ValueError):
                gpu.charge(root)
            node.write_text(gpu.KEY + " 0\n")
            self.assertEqual(gpu.charge(root), 0)
            node.unlink()
            with self.assertRaises(FileNotFoundError):
                gpu.charge(root)

    def test_missing_gate_rejected_before_privileged_setter(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("bin/nvcc", "lib64/libnvrtc.so"):
                target = root / name
                target.parent.mkdir()
                target.touch()
            (root / "version.json").write_text('{"cuda":{"version":"13.5.0"}}')
            record = {"mode": "gpu", "toolkit": str(root), "hard_mib": 1792, "gate": None}
            with patch("gpu_worker.identify", return_value={"uuid": "test"}), patch("gpu_worker.configure") as setter:
                with self.assertRaisesRegex(ValueError, "verified X-00 gate"):
                    gpu.execute(record, root, root / "worker.json", root / "cancel", None)
                setter.assert_not_called()

    def test_even_recomputed_proof_is_tied_to_live_boot_and_toolkit(self):
        fields = ("uuid", "bdf", "driver", "hard_mib", "helper_sha256", "observer_sha256",
                  "probe_binary_sha256", "cubin_sha256", "toolkit_version", "nvrtc_sha256")
        record = dict.fromkeys(("boot_id", "kernel", "cgroup", "policy_sha256", "runner_sha256"), "live")
        info = dict.fromkeys(fields, "test")
        proof = dict(record, **info, status="qualified")
        record["gpu"] = info
        with TemporaryDirectory() as directory, patch("gpu_worker.command") as recheck:
            target = Path(directory) / "gate.json"
            for key in ("boot_id", "runner_sha256", "nvrtc_sha256", "helper_sha256", "status"):
                target.write_text(json.dumps({**proof, key: "different"}))
                with self.subTest(key=key), self.assertRaises(ValueError):
                    gpu.verify_gate(record, str(target))
            target.write_text(json.dumps(proof))
            gpu.verify_gate(record, str(target))
            self.assertEqual(recheck.call_args.args[0][-1], "--check-existing")


if __name__ == "__main__":
    unittest.main()
