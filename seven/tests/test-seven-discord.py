#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Test the per-user launcher with inert archives, no network or desktop."""
import io
import os
from pathlib import Path
import runpy
import tarfile
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-discord"
run = runpy.run_path(str(SCRIPT))["run"]
api = run.__globals__
Failure = api["Failure"]
URL = "https://stable.dl2.discordapp.net/distro/app/stable/linux/x64/{}/Discord.tar.gz"


class Response(io.BytesIO):
    status = 200

    def __init__(self, version, data=b""):
        super().__init__(data)
        self.url = URL.format(version)
        self.headers = {"Content-Length": str(len(data))}


class Launcher(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name) / "test"
        self.version = "1.0.178"
        self.downloads = []
        self.events = []
        self.cancel = None
        self.scan = 0
        self.files = [*api["FILES"], "postinst.sh", "discord.desktop"]
        self.start(patch.object(os, "getresuid", return_value=(1000,)*3))
        self.start(patch.dict(api, BASE=self.base, fetch=self.fetch, progress=self.trace))
        self.scan_call = self.start(patch.object(api["subprocess"], "run"))
        self.scan_call.return_value.returncode = 0

    def test_live_capacity_only_checked_for_install(self):
        with patch("shutil.disk_usage") as usage:
            usage.return_value.total = 0
            usage.return_value.free = 0
            run("status")
            usage.assert_not_called()
            old = Path.read_text
            with patch.object(Path, "read_text", lambda path, *a, **k:
                              "MemAvailable: 123 kB" if path == Path("/proc/meminfo") else old(path, *a, **k)):
                with self.assertRaisesRegex(Failure, "Memória insuficiente"):
                    run("install")
            self.assertEqual(self.downloads, [])
            with patch.object(Path, "read_text", lambda path, *a, **k:
                              "MemAvailable: 999999 kB" if path == Path("/proc/meminfo") else old(path, *a, **k)):
                self.assertTrue(run("install")["ok"])

    def start(self, mock):
        self.addCleanup(mock.stop)
        return mock.start()

    def trace(self, action, *args):
        result = progress(action, *args)
        if action in ("preparing", "download", "installing"):
            state = run("progress")
            self.events.append(state)
            if self.cancel == action and (action != "download" or state["received"]):
                if action == "installing":
                    with self.assertRaises(Failure):
                        run("cancel")
                else:
                    self.assertTrue(run("cancel")["ok"])
        return result

    def fetch(self, url, method):
        if method == "HEAD":
            return Response(self.version)
        self.assertEqual(url, URL.format(self.version))
        self.downloads.append(url)
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w:gz") as package:
            for name in self.files:
                member = tarfile.TarInfo("Discord/" + name)
                member.size = 4
                package.addfile(member, io.BytesIO(b"test"))
        return Response(self.version, raw.getvalue())

    def test_install_and_update(self):
        self.assertFalse(run("status")["installed"])
        self.assertTrue(run("install")["ok"])
        self.assertEqual(set(x.name for x in (self.base / "current").iterdir()), set(api["FILES"]))
        self.assertTrue(run("status")["installed"])
        self.assertFalse(run("status")["updateAvailable"])
        self.version = "1.0.180"
        self.assertTrue(run("refresh")["ok"])
        self.assertTrue(run("status")["updateAvailable"])
        self.assertTrue(run("update")["ok"])
        self.assertFalse(run("status")["updateAvailable"])
        self.assertEqual(api["current"](), self.version)
        self.assertEqual(self.scan_call.call_count, 2)
        self.version = "1.0.179"
        run("update")
        self.assertEqual(len(self.downloads), 2)
        self.assertEqual(api["current"](), "1.0.180")

    def test_cancel_before_switch(self):
        run("install")
        self.version = "1.0.179"
        self.cancel = "download"
        with self.assertRaisesRegex(Failure, "cancelado"):
            run("update")
        self.assertEqual(api["current"](), "1.0.178")
        self.assertEqual(run("progress")["phase"], "idle")
        with self.assertRaises(Failure):
            run("cancel")

    def test_progress_and_commit_boundary(self):
        self.cancel = "installing"
        run("install")
        sizes = [s for s in self.events if s["phase"] == "download"]
        self.assertGreater(sizes[0]["total"], 0)
        self.assertEqual(sizes[0]["received"], 0)
        self.assertEqual(sizes[-1]["received"], sizes[0]["total"])
        self.assertFalse(self.events[-1]["cancellable"])

    def test_scan_failure(self):
        self.scan_call.return_value.returncode = 2
        with self.assertRaisesRegex(Failure, "Seven Guard"):
            run("install")
        self.assertFalse(run("status")["installed"])

    def test_pin_and_archive_contract(self):
        self.version = api["BASELINE"]
        with self.assertRaisesRegex(Failure, "integridade"):
            run("install")
        self.version = "1.0.178"
        self.files.append("unknown")
        with self.assertRaises(ValueError):
            run("install")
        self.assertFalse(run("status")["installed"])

    def test_uid_and_channel(self):
        with patch.object(os, "getresuid", return_value=(0,)*3), self.assertRaises(Failure):
            run("install")
        self.version = "0.9.1"
        with self.assertRaises(Failure):
            run("install")
        for wrong in ("http://discord.com", "https://example.invalid", URL.format("1.0.178") + "/other"):
            with self.assertRaises(Failure):
                api["Official"]().redirect_request(api["http"].Request(api["LATEST"]), None, 302, "", {}, wrong)


progress = api["progress"]
if __name__ == "__main__":
    unittest.main(verbosity=2)
