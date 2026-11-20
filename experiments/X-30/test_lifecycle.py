"""Regression checks for the boundaries of recoverable scratch cleanup."""

import json
from pathlib import Path
import tempfile
import unittest

from lifecycle import directory, digest_file, reconcile, retire, save_new


class ScratchRetirementTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir="/data/tmp")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for name in ("attempts", "scratch", "trash"):
            directory(self.root / name)

    def make_attempt(self, name, terminal):
        attempt = directory(self.root / "attempts" / name)
        scratch = directory(self.root / "scratch" / name)
        (scratch / "frame").write_bytes(b"temporary")
        save_new(attempt / "launch.json", {"scratch": f"scratch/{name}", "reserved_seconds": 30})
        output = attempt / "output"
        output.write_bytes(b"preserved")
        if terminal:
            save_new(attempt / "terminal.json",
                     {"attempt": name, "charged_seconds": 5, "files": {"output": digest_file(output)}})
        return attempt, scratch

    def test_preflight_only_moves_closed_attempt_scratch(self):
        closed, old = self.make_attempt("closed", True)
        _running, live = self.make_attempt("running", False)
        self.assertEqual(35, reconcile(self.root))
        self.assertFalse(old.exists())
        self.assertTrue(live.is_dir())
        self.assertEqual(b"temporary", (self.root / "trash/closed/frame").read_bytes())
        self.assertEqual(b"preserved", (closed / "output").read_bytes())

    def test_mismatched_manifest_cannot_retire_another_attempt(self):
        closed, scratch = self.make_attempt("closed", True)
        (closed / "launch.json").write_text(json.dumps({"scratch": "scratch/other"}))
        with self.assertRaises(ValueError):
            retire(self.root, closed)
        self.assertTrue(scratch.is_dir())

    def test_corrupted_archive_preserves_scratch(self):
        closed, scratch = self.make_attempt("closed", True)
        (closed / "output").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            retire(self.root, closed)
        self.assertTrue(scratch.is_dir())

    def test_symlink_scratch_cannot_retire_source(self):
        closed, scratch = self.make_attempt("closed", True)
        source = self.root / "unrelated-source"
        scratch.rename(source)
        scratch.symlink_to(source, target_is_directory=True)
        with self.assertRaises(ValueError):
            retire(self.root, closed)
        self.assertEqual(b"temporary", (source / "frame").read_bytes())


if __name__ == "__main__":
    unittest.main()
