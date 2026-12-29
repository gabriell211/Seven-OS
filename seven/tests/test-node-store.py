#!/usr/bin/python3
"""Exercise the official Node.js channel without downloading or running network code."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import Mock, patch

PROGRAM = Path(__file__).resolve().parents[1]/"package/seven-system-tools/files/seven-nodejs"
node = runpy.run_path(str(PROGRAM))["run"].__globals__
Failure = node["Failure"]


class Manifest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.base = Path(work.name)
        self.stage = self.base/"stage"
        self.stage.mkdir()
        self.versions = [{"version": "v" + release, "lts": lts, "npm": "11", "files": ["linux-x64"]}
                         for release, lts in (("26.15.1", "Lithium"), ("26.16.1", "Lithium"),
                                              ("26.18.1", False), ("27.1.3", "Other"))]
        self.sums = b"0"*64 + b"  node-v26.16.1-linux-x64.tar.xz\n"
        ctx = patch.dict(node, BASE=self.base, small=self.metadata)
        ctx.start()
        self.addCleanup(ctx.stop)
        process = patch.object(node["subprocess"], "run", return_value=Mock(returncode=0))
        self.process = process.start()
        self.addCleanup(process.stop)

    def metadata(self, url, limit):
        self.assertTrue(url.startswith("https://nodejs.org/dist/"))
        if url.endswith("index.json"):
            return json.dumps(self.versions).encode()
        return b"signature" if url.endswith(".sig") else self.sums

    def test_free_space_on_disk_and_live_ramfs(self):
        with patch.object(node["shutil"], "disk_usage") as usage:
            usage.return_value = Mock(total=5 * 1024**3, free=1)
            with self.assertRaisesRegex(Failure, "Espaço insuficiente"):
                node["check_space"]()
            usage.return_value = Mock(total=0, free=0)
            with patch.object(Path, "read_text", return_value="MemAvailable: 1024 kB"):
                with self.assertRaisesRegex(Failure, "Memória insuficiente"):
                    node["check_space"]()
            with patch.object(Path, "read_text", return_value="MemAvailable: 4194304 kB"):
                node["check_space"]()

    def test_channel_is_one_lts_and_verifies_manifest_first(self):
        name, url, digest = node["latest"](self.stage)
        self.assertEqual(name, "26.16.1")
        self.assertEqual(url, "https://nodejs.org/dist/v26.16.1/node-v26.16.1-linux-x64.tar.xz")
        self.assertEqual(digest, "0"*64)
        self.assertEqual(self.process.call_args.args[0][:3], ["/usr/bin/sqv", "--keyring", str(node["KEYS"])])

    def test_invalid_signature_and_duplicate_sum_never_publish(self):
        self.process.return_value.returncode = 1
        with self.assertRaises(Failure):
            node["latest"](self.stage)
        self.process.return_value.returncode = 0
        self.sums *= 2
        with self.assertRaises(Failure):
            node["latest"](self.stage)
        self.assertFalse((self.base/"latest").exists())

    def test_reject_old_or_unsigned_channels(self):
        for rows in ([], [self.versions[-1]], [self.versions[2]],
                     [dict(self.versions[0], version="v26.1.0")]):
            self.versions = rows
            with self.assertRaises(Failure):
                node["latest"](self.stage)
        self.process.assert_not_called()

    def test_cancel_does_not_commit_an_update(self):
        with (self.base/"lock").open("a") as lock:
            node["fcntl"].flock(lock, node["fcntl"].LOCK_EX)
            node["progress"]("preparing")
            node["progress"]("download", 2, 9)
            self.assertTrue(node["progress"]("cancel")["ok"])
            with self.assertRaises(Failure):
                node["progress"]("installing", 9, 9)
        self.assertFalse((self.base/"current").exists())

    def test_signed_hash_and_guard_must_both_pass(self):
        def response(url):
            content = io.BytesIO(b"test")
            content.headers = {"Content-Length": "4"}
            return content
        with patch.dict(node, fetch=response, check_space=Mock()):
            self.process.return_value.returncode = 1
            for digest in ("0"*64, hashlib.sha256(b"test").hexdigest()):
                with tempfile.TemporaryDirectory(dir=self.base) as stage:
                    with self.assertRaises(Failure):
                        node["download"](Path(stage), "26.16.1", "url", digest)
            self.process.assert_called_once()
            self.assertEqual(self.process.call_args.args[0][:2], [node["SCAN"], "--check"])
        self.assertFalse((self.base/"current").exists())


if __name__ == "__main__":
    unittest.main()
