#!/usr/bin/env python3
"""Tests without block devices. Keys and trial entries are disposable."""
import io
import json
import hashlib
import pathlib
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

P = pathlib.Path
script = P(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-update"
api = runpy.run_path(str(script))
env = api["perform"].__globals__


class UpdateTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = P(tmp.name)
        self.entries = self.base / "loader/entries"
        self.entries.mkdir(parents=True)
        (self.base / "EFI/Seven").mkdir(parents=True)
        (self.entries / "seven-00000001-a.conf").write_bytes(api["entry"](1, "A"))
        # Never call sync on the host in unit tests.
        m = patch.object(api["os"], "sync")
        m.start()
        self.addCleanup(m.stop)

    def test_install_and_confirm(self):
        api["activate"](self.base, self.entries, "B", 2, b"new")
        staged = self.entries / "seven-00000002-b+3.conf"
        self.assertEqual(staged.read_bytes(), api["entry"](2, "B"))
        for counter in ["2-1", "1-2", "0-3"]:
            trial = self.entries / f"seven-00000002-b+{counter}.conf"
            staged.rename(trial)
            staged = trial
            self.assertEqual(api["records"](self.entries)["B"][2], counter[0])
        api["promote"](self.entries, "B", 2, staged)
        rec = api["records"](self.entries)
        self.assertEqual((rec["A"][0], rec["B"][0], rec["B"][2]), (1, 2, None))

    def test_revert_keeps_known_good_slot(self):
        (self.entries / "seven-00000002-b.conf").write_bytes(api["entry"](2, "B"))
        (self.base / "EFI/Seven/seven-A.cer").write_bytes(b"cert")
        with patch.dict(env, RUN=self.base, trusted_signer=lambda *args: (None, None), current=lambda: "B", devices=lambda _: (self.base, None),
                        mounted=api["contextlib"].nullcontext, run=lambda *args: ""):
            api["perform"]("reverter")
        rec = api["records"](self.entries)
        self.assertEqual((rec["B"][2], rec["A"][0], rec["A"][2]), (None, 3, "3"))

    def test_interrupted_install(self):
        with patch.dict(env, publish=lambda *args: (_ for _ in ()).throw(OSError("disco cheio"))):
            with self.assertRaises(OSError):
                api["activate"](self.base, self.entries, "B", 2, b"fake")
        self.assertEqual(set(api["records"](self.entries)), {"A"})

    def test_failed_unmount_does_not_remove_contents(self):
        def fail(*args):
            if args[0] == "umount":
                raise OSError("ocupado")
        with patch.dict(env, RUN=self.base, run=fail), self.assertRaises(OSError):
            with api["mounted"]("unidade") as root:
                marker = root / "sentinela"
                marker.write_bytes(b"test")
        self.assertEqual(marker.read_bytes(), b"test")

    def test_ambiguous_or_inconsistent(self):
        entry = self.entries / "seven-00000004-b.conf"
        entry.write_bytes(api["entry"](2, "B"))
        with self.assertRaises(ValueError):
            api["records"](self.entries)
        entry.unlink()
        (self.entries / "seven-00000002-a+3.conf").write_bytes(api["entry"](2, "A"))
        with self.assertRaises(ValueError):
            api["records"](self.entries)

    def test_truncation_and_modified_content(self):
        expected = hashlib.sha256(b"original").hexdigest()
        for data in [b"origina", b"origina!"]:
            with self.assertRaises(ValueError):
                api["transfer"](io.BytesIO(data), 8, expected)
        target = io.BytesIO()
        api["transfer"](io.BytesIO(b"originalpadding"), 8, expected, target)
        self.assertEqual(target.getvalue(), b"original")

    def test_firmware_enrollment(self):
        import struct
        import uuid
        cert = b"sample"
        guid = uuid.UUID("a5c059a1-94e4-4aa7-87b5-ab155c2bf072").bytes_le
        header = struct.pack("<16sIII", guid, 44+len(cert), 0, 16+len(cert))
        db = bytes(4) + header + bytes(16) + cert
        self.assertTrue(api["enrolled"](db, cert))
        for replacement in [db[:-1], db+b"x", bytes(len(db)), db.replace(guid, bytes(16))]:
            self.assertFalse(api["enrolled"](replacement, cert))
        self.assertFalse(api["enrolled"](db, cert[:-1]))

    def test_signature_and_bounds(self):
        tmp = self.base / "tmp"
        tmp.mkdir()
        private, public = self.base / "test.pem", self.base / "key.pub"
        def ssl(*args):
            subprocess.run(["openssl", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True)
        ssl("genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", private)
        ssl("pkey", "-in", private, "-pubout", "-out", public)
        manifest = self.base / "seven-update.json"
        def sign():
            ssl("dgst", "-sha256", "-sign", private, "-out", self.base / "seven-update.sig", manifest)
        (self.base / "seven-db.cer").write_bytes(b"cert")
        with patch.dict(env, trusted_signer=lambda *a, **kw: (public, None)):
            for size in (0, 4096, 8193, api["CAPACITY"] + 4096):
                manifest.write_text(json.dumps(dict(format="seven-ab-1", bytes=size, sha256="0" * 64)))
                sign()
                with self.assertRaisesRegex(ValueError, "Manifesto"):
                    api["verified"](self.base, "B", tmp)
            manifest.write_bytes(b"{}")
            with self.assertRaises(subprocess.CalledProcessError):
                api["verified"](self.base, "B", tmp)


if __name__ == "__main__":
    unittest.main(verbosity=2)
