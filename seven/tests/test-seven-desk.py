#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Seven Desk store contracts using inert fixtures, no network or desktop."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-desk"
run = runpy.run_path(str(SCRIPT))["run"]
api = run.__globals__
Failure = api["Failure"]
progress = api["progress"]
DATA = b"\x7fELF\x02\x01\x01\x00AI\x02" + bytes(7) + b"\x3e\x00" + bytes(262144)
DIGEST = hashlib.sha256(DATA).hexdigest()


class Response(io.BytesIO):
    def __init__(self, data):
        super().__init__(data)
        self.headers = {"Content-Length": str(len(data))}


class Desk(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name) / "test"
        self.cancel = None
        self.calls, self.events = [], []
        self.prepare("1.5.10")
        self.start(patch.object(os, "getresuid", return_value=(1000,) * 3))
        self.start(patch.dict(api, BASE=self.base, fetch=self.fetch, progress=self.trace))
        self.scan = self.start(patch.object(api["subprocess"], "run"))
        self.scan.return_value.returncode = 0
        self.scan.return_value.stdout = b'{"ok":true,"code":0}'
        self.start_app = self.start(patch.object(api["subprocess"], "Popen"))
        self.start_app.return_value.wait.return_value = 0

    def start(self, mock):
        self.addCleanup(mock.stop)
        return mock.start()

    def prepare(self, name, data=DATA, channel="prerelease"):
        self.data = data
        self.filename = f"sevendesk-{name}-x86_64.AppImage"
        self.folder = api["ORIGIN"] + ("preview/" if channel == "prerelease" else "") + "v" + name + "/"
        self.slot = dict(version="v" + name, channel=channel, size=len(data), filename=self.filename)
        self.index = dict(source=api["ORIGIN"], devices={"linux": {"x64": self.slot}})
        self.file = dict(name=self.filename, size=len(data), sha256=hashlib.sha256(data).hexdigest())
        self.release = dict(version="v" + name, files=[self.file])

    def fetch(self, url):
        self.calls.append(url)
        if url == api["INDEX"]:
            return Response(json.dumps(self.index).encode())
        if url == self.folder + "manifest.json":
            return Response(json.dumps(self.release).encode())
        self.assertEqual(url, self.folder + self.filename)
        return Response(self.data)

    def trace(self, action, *args):
        result = progress(action, *args)
        if action in ("preparing", "download", "installing"):
            state = run("progress")
            self.assertEqual(state["id"], "seven-desk")
            self.events.append(state)
            if self.cancel == action and (action != "download" or state["received"]):
                if action == "installing":
                    with self.assertRaises(Failure):
                        run("cancel")
                else:
                    self.assertTrue(run("cancel")["ok"])
        return result

    def test_install_refresh_update_and_no_downgrade(self):
        self.assertFalse(run("status")["installed"])
        self.assertEqual(run("progress")["phase"], "idle")
        self.assertFalse(self.calls)
        self.assertTrue(run("install")["ok"])
        self.assertTrue(run("status")["installed"])
        self.assertEqual((self.base / self.filename).stat().st_mode & 0o777, 0o500)
        self.assertEqual(self.scan.call_args.args[0][:3], ["/usr/bin/seven-scan", "--json", "--check"])
        self.assertEqual(self.scan.call_count, 1)
        self.start_app.assert_not_called()
        old = self.base / self.filename
        self.prepare("1.6.0", channel="stable")
        run("refresh")
        self.assertTrue(run("status")["updateAvailable"])
        run("update")
        self.assertFalse(old.exists())
        self.assertFalse(run("status")["updateAvailable"])
        self.prepare("1.5.11")
        run("update")
        self.assertEqual(api["current"]()["version"], "1.6.0")
        self.assertEqual(self.scan.call_count, 2)
        self.start_app.assert_not_called()

    def test_wait_for_engine_only_during_startup(self):
        result = api["subprocess"].CompletedProcess
        self.scan.side_effect = [result([], 2, b'{"ok":false,"code":2,"starting":true}'),
                                 result([], 0, b'{"ok":true,"code":0}')]
        with patch("time.sleep"):
            self.assertTrue(run("install")["ok"])
        self.assertEqual(self.scan.call_count, 2)

    def test_no_release_without_an_explicit_clean_result(self):
        for code, body in ((0, b"bad"), (0, b"{}"), (1, b'{"code":1,"ok":false}'),
                           (2, b'{"code":2,"ok":false}')):
            self.scan.return_value.returncode = code
            self.scan.return_value.stdout = body
            with self.assertRaisesRegex(Failure, "Seven Guard"):
                run("install")
            self.assertIsNone(api["current"]())
        self.assertEqual(self.scan.call_count, 4)

    def test_cancel_at_boundaries(self):
        self.cancel = "preparing"
        with self.assertRaisesRegex(Failure, "cancelado"):
            run("install")
        self.cancel = "installing"
        run("install")
        states = [s for s in self.events if s["phase"] == "download"]
        self.assertEqual(states[0]["received"], 0)
        self.assertEqual(states[-1]["received"], len(DATA))
        self.assertTrue(all(s["total"] == len(DATA) for s in states))
        self.assertFalse(self.events[-1]["cancellable"])
        self.cancel = "download"
        self.prepare("1.5.11")
        with self.assertRaisesRegex(Failure, "cancelado"):
            run("update")
        self.assertEqual(api["current"]()["version"], "1.5.10")
        self.assertEqual(run("progress")["phase"], "idle")
        with self.assertRaises(Failure):
            run("cancel")

    def test_failed_update_preserves_previous_app(self):
        run("install")
        self.prepare("1.5.11")
        self.data = DATA[:-1] + b"x"
        with self.assertRaisesRegex(Failure, "integridade"):
            run("update")
        self.assertEqual(self.scan.call_count, 1)
        self.data = DATA
        self.scan.return_value.returncode = 2
        with self.assertRaisesRegex(Failure, "Seven Guard"):
            run("update")
        self.assertEqual(api["current"]()["version"], "1.5.10")
        self.assertFalse((self.base / self.filename).exists())
        self.start_app.assert_not_called()

    def test_pin_size_and_native_image(self):
        self.prepare(api["BASELINE"])
        with self.assertRaisesRegex(Failure, "integridade"):
            run("install")
        self.prepare("1.5.11", data=bytes(256))
        with self.assertRaisesRegex(Failure, "compatível"):
            run("install")
        self.prepare("1.5.11")
        self.slot["size"] = self.file["size"] = api["MAX"] + 1
        with self.assertRaises(Failure):
            run("install")
        self.prepare("1.5.11")
        self.data = DATA[:-1]
        with self.assertRaises(ValueError):
            run("install")
        self.assertFalse(run("status")["installed"])
        self.scan.assert_not_called()

    def test_strict_sources(self):
        for key, value in [("version", "v1.5.8"), ("version", "v1.05.10"), ("version", "v1.5.12/../../evil"),
                           ("filename", "https://example.invalid/desk"), ("channel", "../"), ("size", True)]:
            self.prepare("1.5.10")
            self.slot[key] = value
            with self.assertRaises((Failure, ValueError)):
                run("install")
        self.prepare("1.5.10")
        self.release["files"].append(self.file.copy())
        with self.assertRaises(ValueError):
            run("install")
        self.index["source"] = "https://example.invalid/"
        with self.assertRaises(ValueError):
            run("install")
        with self.assertRaises(Failure):
            api["Official"]().redirect_request(None, None, 302, "", {}, "https://example.invalid/")
        self.scan.assert_not_called()

    def test_user_only_launch_and_integrity(self):
        with patch.object(os, "getresuid", return_value=(0,) * 3), self.assertRaises(Failure):
            run("install")
        with self.assertRaises(Failure):
            run("launch")
        run("install")
        self.calls.clear()
        self.assertTrue(run("launch")["ok"])
        self.assertEqual(self.start_app.call_args.args[0], ["/usr/libexec/seven-win-x11", "--native",
                         str(self.base / self.filename), "--appimage-extract-and-run"])
        self.assertFalse(self.calls)
        app = self.base / self.filename
        app.chmod(0o700)
        app.write_bytes(DATA[:-1] + b"x")
        with self.assertRaisesRegex(Failure, "integridade"):
            run("launch")
        self.assertEqual(self.start_app.call_count, 1)

    def test_live_capacity(self):
        with patch("shutil.disk_usage") as usage:
            usage.return_value.total = 0
            old = Path.read_text
            with patch.object(Path, "read_text", lambda path, *a, **k:
                              "MemAvailable: 10 kB" if path == Path("/proc/meminfo") else old(path, *a, **k)):
                with self.assertRaisesRegex(Failure, "Memória insuficiente"):
                    run("install")
        self.scan.assert_not_called()


if __name__ == "__main__":
    unittest.main(verbosity=2)
