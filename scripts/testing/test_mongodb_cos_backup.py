"""Exercise the backup entry points with temporary files and an in-memory COS client."""
import contextlib
import gzip
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import Mock, patch


SOURCE = Path(__file__).resolve().parents[2] / "backend/deploy/backup-mongodb-cos.py"


class MongoBackupTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.client = Mock()
        cos = Mock()
        cos.CosS3Client.return_value = self.client
        spec = importlib.util.spec_from_file_location("mongodb_backup", SOURCE)
        self.script = importlib.util.module_from_spec(spec)
        with patch.dict(sys.modules, {"qcloud_cos": cos, "qcloud_cos.cos_exception": Mock()}):
            spec.loader.exec_module(self.script)
        self.script.HOME_DIR = self.root
        self.cfg = {"bucket": "example-backup-1234567890", "region": "ap-shanghai"}
        self.configure(enabled=False, databases=["HubBackend"])
        self.write_private("credentials.json", '{"SecretId":"mock","SecretKey":"mock"}')
        self.uploaded = []
        self.client.put_object.side_effect = self.put_object

    def configure(self, **options):
        self.write_private("target.json", json.dumps({**self.cfg, **options}))

    def write_private(self, name, data):
        path = self.root / name
        path.write_text(data)
        path.chmod(0o600)

    def put_object(self, **args):
        self.assertIs(args["EnableMD5"], True)
        self.assertEqual(args["ForbidOverwrite"], "true")
        self.uploaded.append(args["Body"].read())
        return {"ETag": "mock-etag"}

    def test_legacy_and_staged_modes_cannot_be_confused(self):
        plan = self.script.backup_plan
        self.assertEqual(plan(self.cfg, "legacy"), ("HubBackend", "MaaBackend"))
        with self.assertRaises(ValueError):
            plan(self.cfg, "--run")
        with self.assertRaises(ValueError):
            plan(self.cfg, "--drill-stdin")
        with patch.object(self.script, "dump_encrypted") as dump:
            with self.assertRaises(ValueError):
                self.script.backup()
            with self.assertRaises(RuntimeError):
                self.script.backup("--run")
            dump.assert_not_called()
        self.client.put_object.assert_not_called()

    def test_explicit_scope_and_private_database_config_are_required(self):
        for databases in ([], ["admin"], ["MaaBackend"], ["other", "OTHER"], ["../file"], "HubBackend"):
            with self.subTest(databases=databases), self.assertRaises(ValueError):
                self.script.backup_plan({**self.cfg, "enabled": True, "databases": databases}, "--run")
        self.configure(enabled=True, databases=["HubBackend"])
        self.write_private("mongo.yml", "synthetic")
        (self.root / "mongo.yml").chmod(0o644)
        with patch.object(subprocess, "Popen") as popen, self.assertRaises(RuntimeError):
            self.script.backup("--run")
        popen.assert_not_called()
        self.client.put_object.assert_not_called()

    def test_only_selected_databases_reach_the_archive_and_missing_receipt_preserves_success(self):
        self.configure(enabled=True, databases=["HubBackend", "Accounts"])

        def fake_dump(name, work, legacy):
            self.assertFalse(legacy)
            path = work / f"{name}.archive.gz.cms"
            path.write_bytes(b"encrypted")
            return path

        with patch.object(self.script, "dump_encrypted", fake_dump), contextlib.redirect_stdout(io.StringIO()):
            self.script.backup("--run")
            saved = self.root / "last-success.json"
            receipt = json.loads(saved.read_text())
            self.assertNotIn("/drills/", receipt["key"])
            self.assertEqual(receipt["sha256"], hashlib.sha256(self.uploaded[0]).hexdigest())
            with tarfile.open(fileobj=io.BytesIO(self.uploaded[0])) as archive:
                self.assertEqual(archive.getnames(), ["HubBackend.archive.gz.cms", "Accounts.archive.gz.cms"])
            self.client.put_object.side_effect = lambda **kwargs: {}
            with self.assertRaises(RuntimeError):
                self.script.backup("--run")
            self.assertEqual(json.loads(saved.read_text()), receipt)

    def test_dedicated_dump_uses_config_without_credentials_in_arguments_and_aborts_on_failure(self):
        self.configure(enabled=True, databases=["HubBackend"])
        self.write_private("mongo.yml", "password: example-only")
        process = Mock(stdout=io.BytesIO(b"partial"))
        process.wait.return_value = 1
        with patch.object(subprocess, "Popen", return_value=process) as popen, \
                patch.object(self.script, "encrypt"), self.assertRaises(RuntimeError):
            self.script.backup("--run")
        args = popen.call_args.args[0]
        self.assertEqual(args[args.index("--config") + 1], str(self.root / "mongo.yml"))
        self.assertEqual(args[args.index("--db") + 1], "HubBackend")
        self.assertNotIn("--uri", args)
        self.assertNotIn("example-only", " ".join(args))
        self.client.put_object.assert_not_called()
        self.assertFalse((self.root / "last-success.json").exists())

    def test_drill_roundtrip_preserves_bytes_and_does_not_touch_production(self):
        private = self.root / "mock.pem"
        public = self.root / "backup-recipient.pem"
        subprocess.run(["openssl", "req", "-newkey", "rsa:2048", "-nodes", "-x509", "-days", "1",
                        "-subj", "/CN=Example", "-keyout", private, "-out", public],
                       check=True, stderr=subprocess.DEVNULL)
        sample = gzip.compress(b"synthetic data only")
        self.write_private("last-success.json", "unchanged")
        read_fd, write_fd = os.pipe()
        with os.fdopen(write_fd, "wb") as pipe:
            pipe.write(sample)
        with os.fdopen(read_fd, "rb") as pipe, patch.object(sys, "stdin", buffer=pipe, isatty=lambda: False), \
                patch.object(self.script, "dump_encrypted") as dump, contextlib.redirect_stdout(io.StringIO()):
            self.script.backup("--drill-stdin")
            dump.assert_not_called()
        receipt = json.loads((self.root / "last-drill.json").read_text())
        self.assertTrue(receipt["key"].startswith("yuanhub/mongodb/drills/"))
        self.assertEqual((self.root / "last-success.json").read_text(), "unchanged")
        with tarfile.open(fileobj=io.BytesIO(self.uploaded[0])) as archive:
            self.assertEqual(archive.getnames(), ["synthetic.archive.gz.cms"])
            encrypted = archive.extractfile(archive.getmembers()[0]).read()
        restored = subprocess.run(["openssl", "cms", "-decrypt", "-binary", "-inform", "DER", "-inkey", private],
                                  input=encrypted, stdout=subprocess.PIPE, check=True)
        self.assertEqual(restored.stdout, sample)


if __name__ == "__main__":
    unittest.main()
