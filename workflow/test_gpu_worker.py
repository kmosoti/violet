import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import gpu_worker as gpu


class AdmissionTest(unittest.TestCase):
    def test_limit_requires_both_numeric_getter_fields(self):
        reply = "namespace: /sys/fs/cgroup/path\n soft limit: 0 MiB\n hard limit: 512 MiB"
        gpu.numeric_limits(reply, 512)
        for invalid in ("Unable to get memory limit: Not Supported", reply.replace("0 MiB", "1 MiB"),
                        reply.replace("512 MiB", "max"), reply.replace("512 MiB", "3584 MiB")):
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
            record = {"mode": "gpu", "toolkit": str(root), "hard_mib": 3584, "gate": None}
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
            for key in ("boot_id", "driver", "runner_sha256", "nvrtc_sha256", "helper_sha256", "status"):
                target.write_text(json.dumps({**proof, key: "different"}))
                with self.subTest(key=key), self.assertRaises(ValueError):
                    gpu.verify_gate(record, str(target))
            target.write_text("[]")
            with self.assertRaises(ValueError):
                gpu.verify_gate(record, str(target))
            target.write_text(json.dumps(proof))
            gpu.verify_gate(record, str(target))
            self.assertEqual(recheck.call_args.args[0][-1], "--check-existing")

    def test_model_candidate_binds_committed_campaign_config(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            campaign = root / "experiments/model-comparisons/runs/pilot"
            build = campaign / "build"
            build.mkdir(parents=True)
            config = campaign / "configs/frozen.json"
            config.parent.mkdir()
            config.write_text('{"seed":1}\n')
            binary = root / "violet-model-study"
            binary.write_bytes(b"candidate")
            toolkit = root / "cuda"
            component = toolkit / "lib64/libnvrtc.so"
            component.parent.mkdir(parents=True)
            component.write_bytes(b"runtime")
            manifest = build / "binary.sha256"
            manifest.write_text(f"{gpu.digest(binary)}  {binary.name}\n")
            components = build / "toolkit-components.sha256"
            components.write_text(f"{gpu.digest(component)}  lib64/libnvrtc.so\n")
            tracked = {f"HEAD:{p.relative_to(root)}": p.read_bytes() for p in (manifest, components, config)}
            record = dict(build_receipt=manifest, command=[binary, config], toolkit=toolkit,
                          gpu={"toolkit_version": "13.5"})
            with patch.object(gpu, "ROOT", root), patch.object(
                    gpu.subprocess, "check_output", side_effect=lambda argv, **_: tracked[argv[-1]]):
                gpu.admit_candidate(record)
                self.assertEqual(record["gpu"]["config_sha256"], gpu.digest(config))
                record["command"] = [binary, config, "--extra"]
                with self.assertRaisesRegex(ValueError, "matching invocation"):
                    gpu.admit_candidate(record)
                record["command"] = [binary, config]
                config.write_text('{"seed":2}\n')
                with self.assertRaisesRegex(ValueError, "differs from the committed version"):
                    gpu.admit_candidate(record)

    def test_vision_pilot_only_accepts_the_committed_fixed_operation(self):
        with TemporaryDirectory() as directory, patch.object(gpu, "ROOT", Path(directory)):
            manifest = gpu.vision_manifest("pilot")
            script = manifest.with_name("pilot.py")
            manifest.parent.mkdir(parents=True)
            manifest.touch()
            command = [str(Path(sys.executable).resolve()), "-I", "-B", str(script), "cuda"]
            record = dict(build_receipt=manifest, command=command, physical_cores=4, gpu={})
            with patch.object(gpu, "reviewed_bytes", return_value=b"committed") as reviewed:
                gpu.admit_candidate(record)
                self.assertEqual(record["gpu"]["profile"], "x31-smolvlm-development")
                self.assertIn("experiments/X-31/gpu/vision.py", record["gpu"]["source_sha256"])
                self.assertIn(manifest, [call.args[0] for call in reviewed.call_args_list])
                for change in (dict(command=[*command, "--extra"]), dict(physical_cores=3)):
                    with self.subTest(change=change), self.assertRaisesRegex(ValueError, "exact reviewed invocation"):
                        gpu.admit_candidate(record | change)

            film_manifest = gpu.vision_manifest("film")
            film_manifest.touch()
            film_command = [*command[:3], str(film_manifest.with_name("film.py")), "mit"]
            film = record | dict(build_receipt=film_manifest, command=film_command, gpu={})
            with patch.object(gpu, "reviewed_bytes", return_value=b"committed"):
                gpu.admit_candidate(film)
                self.assertEqual(film["gpu"]["profile"], "x31-smolvlm-film")
                self.assertEqual(film["gpu"]["film_slot"], "mit")
                with self.assertRaisesRegex(ValueError, "exact reviewed invocation"):
                    gpu.admit_candidate(film | dict(command=[*film_command[:-1], "held"]))

                temporal_command = [*film_command[:-1], "nextgqa-temporal"]
                temporal = film | dict(command=temporal_command, gpu={})
                gpu.admit_candidate(temporal)
                self.assertEqual(temporal["gpu"]["profile"], "x31-smolvlm-film")
                self.assertEqual(temporal["gpu"]["film_slot"], "nextgqa-temporal")
                self.assertEqual(temporal["gpu"]["experiment"], "x30-nextgqa-temporal-v1")
                self.assertEqual(temporal["gpu"]["vision_output"],
                                 "/data/violet/x30-nextgqa-intake/temporal-v1/gpu")
                for change in (dict(physical_cores=3), dict(command=[*temporal_command, "/tmp/input"]),
                               dict(build_receipt=manifest, command=[*command[:-1], "nextgqa-temporal"])):
                    with self.subTest(change=change), self.assertRaisesRegex(ValueError, "exact reviewed invocation"):
                        gpu.admit_candidate(temporal | change)


if __name__ == "__main__":
    unittest.main()
