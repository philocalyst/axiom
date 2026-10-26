"""Recovery and refusal behavior, using a disposable repository with deleted evidence."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/evidence.py"


class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repo = Path(self.directory.name) / "repo"
        self.repo.mkdir()
        self.git("init", "--quiet")
        self.payload = b"historical evidence\x00" * 120_000
        archive = self.repo / "proof.tar.gz"
        archive.write_bytes(self.payload)
        self.git("add", "proof.tar.gz")
        self.commit()
        self.row = {
            "path": "proof.tar.gz",
            "blob": self.git("rev-parse", "HEAD:proof.tar.gz"),
            "commit": self.git("rev-parse", "HEAD"),
            "bytes": len(self.payload),
            "sha256": hashlib.sha256(self.payload).hexdigest(),
        }
        self.git("rm", "--quiet", "proof.tar.gz")
        self.commit()
        (self.repo / "scripts").mkdir()
        (self.repo / "docs").mkdir()
        shutil.copyfile(SCRIPT, self.repo / "scripts/evidence.py")
        self.write_manifest()
        self.destination = Path(self.directory.name) / "exports"

    def git(self, *args):
        return subprocess.check_output(
            ["git", "-C", str(self.repo), *args], text=True,
        ).strip()

    def commit(self):
        self.git("-c", "user.name=Evidence Test", "-c", "user.email=test@example.invalid",
                 "commit", "--quiet", "-m", "fixture")

    def write_manifest(self, name="proof.tar.gz"):
        (self.repo / "docs/evidence.json").write_text(json.dumps({name: self.row}))

    def cli(self, *args, succeeds=True):
        result = subprocess.run(
            [sys.executable, str(self.repo / "scripts/evidence.py"), *map(str, args)],
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0 if succeeds else 1, result.stderr)
        return result

    def test_deleted_archive_recovers_and_verifies_exact_bytes(self):
        self.assertFalse((self.repo / "proof.tar.gz").exists())
        self.assertIn(str(len(self.payload)), self.cli("list").stdout)
        self.cli("verify")
        self.cli("export", "proof.tar.gz", "--dest", self.destination)
        self.assertEqual((self.destination / "proof.tar.gz").read_bytes(), self.payload)
        self.cli("verify", "proof.tar.gz", "--dest", self.destination)
        (self.destination / "proof.tar.gz").write_bytes(b"damaged")
        self.assertIn("mismatch", self.cli("verify", "--dest", self.destination,
                                         succeeds=False).stderr)

    def test_export_never_replaces_existing_file_or_symlink(self):
        self.destination.mkdir()
        target = self.destination / "proof.tar.gz"
        target.write_bytes(b"preserve me")
        self.cli("export", target.name, "--dest", self.destination, succeeds=False)
        self.assertEqual(target.read_bytes(), b"preserve me")
        target.unlink()
        original = self.repo / "frozen"
        original.write_bytes(b"frozen")
        target.symlink_to(original)
        self.cli("export", target.name, "--dest", self.destination, succeeds=False)
        self.assertTrue(target.is_symlink())
        self.assertEqual(original.read_bytes(), b"frozen")
        self.assertEqual(list(self.destination.iterdir()), [target])

    def test_missing_history_and_corruption_leave_no_export(self):
        self.row["blob"] = "f" * 40
        self.write_manifest()
        result = self.cli("export", "proof.tar.gz", "--dest", self.destination,
                          succeeds=False)
        self.assertIn("fetch the missing history", result.stderr)
        self.assertEqual(list(self.destination.iterdir()), [])
        self.row["blob"] = self.git("rev-parse", self.row["commit"] + ":proof.tar.gz")
        self.row["sha256"] = "0" * 64
        self.write_manifest()
        self.assertIn("mismatch", self.cli("export", "proof.tar.gz", "--dest",
                                         self.destination, succeeds=False).stderr)
        self.assertEqual(list(self.destination.iterdir()), [])

    def test_manifest_cannot_inject_git_option_or_export_path(self):
        self.row["blob"] = "--help"
        self.write_manifest()
        self.assertIn("invalid blob", self.cli("verify", succeeds=False).stderr)
        self.row["blob"] = "f" * 40
        self.write_manifest("../escape.tar.gz")
        self.assertIn("invalid archive filename", self.cli("list", succeeds=False).stderr)


if __name__ == "__main__":
    unittest.main()
