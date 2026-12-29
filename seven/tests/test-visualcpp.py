#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Exercise real prefix selection with inert payloads, no network or Wine."""
from contextlib import redirect_stdout
import hashlib
import io
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

FILES = Path(__file__).resolve().parents[1] / "package/seven-win/files"
main = runpy.run_path(str(FILES / "seven-visualcpp"))["main"]
api = main.__globals__


class Response(io.BytesIO):
    def __init__(self, url, body):
        super().__init__(body)
        self.url = url
        self.status = 200
        self.headers = {"Content-Length": str(len(body))}


class VisualCpp(unittest.TestCase):
    def start(self, mock):
        self.addCleanup(mock.stop)
        return mock.start()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.apps = self.root / "apps"
        self.apps.mkdir()
        self.target = self.root / "Editor e ação.EXE"
        self.target.write_bytes(b"inert")
        self.scan = self.root / "scanner"
        self.scan.touch(mode=0o700)
        self.launcher = self.root / "seven-winexec"
        self.launcher.write_text((FILES / "seven-winexec").read_text().replace(
            "/etc/seven/seven-windows.conf", str(self.root / "absent")))
        self.start(patch.dict(os.environ, {"HOME": str(self.root), "PATH": "/usr/bin:/bin",
                                          "SEVEN_WINDOWS_PREFIX_ROOT": str(self.apps),
                                          "SEVEN_WINDOWS_PREFIX": "/unrelated",
                                          "WINEPREFIX": "/unrelated"}, clear=True))
        self.start(patch("os.getuid", return_value=1000))
        self.start(patch("os.geteuid", return_value=1000))
        self.usage = self.start(patch("shutil.disk_usage"))
        self.usage.return_value = SimpleNamespace(total=8 << 30, free=4 << 30)
        self.body = b"inert\n" * 65536
        self.pins = {a: (len(self.body), hashlib.sha256(self.body).hexdigest())
                     for a in ("x86", "x64")}
        self.start(patch.dict(api, SCAN=str(self.scan), PACKAGES=self.pins))
        self.client = self.start(patch.object(api["http"], "build_opener")).return_value
        self.client.open.side_effect = lambda url, timeout: Response(url, self.body)
        self.real_run = subprocess.run
        self.start(patch.object(subprocess, "run", side_effect=self.child))
        self.scan_code = self.installer_code = 0
        self.tamper = False

    def child(self, cmd, **kw):
        self.calls.append(cmd[1])
        if cmd[1] == "--prefix":
            self.assertEqual(cmd, [api["WINEXEC"], "--prefix", str(self.target)])
            self.assertNotIn("SEVEN_WINDOWS_PREFIX", kw["env"])
            self.assertNotIn("WINEPREFIX", kw["env"])
            proc = self.real_run(["/bin/sh", str(self.launcher), *cmd[1:]], **kw)
            self.prefix = os.fsdecode(proc.stdout).rstrip("\n")
            return proc
        self.temp = Path(cmd[2])
        self.assertEqual(self.temp.read_bytes(), self.body)
        self.assertEqual(self.temp.parent.stat().st_mode & 0o777, 0o700)
        self.assertEqual(self.temp.name, f"VC_redist.{self.arch}.exe")
        if cmd[1] == "--check":
            self.assertEqual(cmd[0], str(self.scan))
            self.assertNotIn("100", self.output.getvalue().splitlines())
            self.scanned = self.temp
            if self.tamper:
                self.temp.unlink()
                self.temp.write_bytes(b"changed")
            return subprocess.CompletedProcess(cmd, self.scan_code)
        self.assertEqual(cmd, [api["WINEXEC"], "--x11", str(self.scanned)])
        self.assertEqual(kw["env"]["SEVEN_WINDOWS_PREFIX"], self.prefix)
        self.assertEqual(Path(kw["cwd"]), self.temp.parent)
        self.assertEqual(kw["stdout"], subprocess.DEVNULL)
        self.assertTrue(self.output.getvalue().endswith("100\n"))
        return subprocess.CompletedProcess(cmd, self.installer_code)

    def attempt(self, arch="x86", success=False, args=None):
        self.calls, self.temp, self.arch = [], None, arch
        self.output = io.StringIO()
        with redirect_stdout(self.output):
            code = main([arch, str(self.target)] if args is None else args)
        lines = self.output.getvalue().splitlines()
        self.assertEqual(code == 0, success, lines)
        if not success:
            self.assertFalse(lines.pop().isdigit())
            if not self.installer_code:
                self.assertNotIn("--x11", self.calls)
                self.assertNotIn("100", lines)
        numbers = list(map(int, lines))
        self.assertEqual(numbers, sorted(set(numbers)))
        self.assertTrue(all(0 <= n <= 100 for n in numbers))
        if success:
            self.assertEqual(self.calls, ["--prefix", "--check", "--x11"])
            self.assertEqual((numbers[0], numbers[-1]), (0, 100))
            digest = self.pins[arch][1].upper()
            self.assertEqual(self.client.open.call_args.args[0],
                             api["BASE"] + digest + f"/VC_redist.{arch}.exe")
        if self.temp:
            self.assertFalse(self.temp.parent.exists())

    def test_prefix_per_program_without_starting_target(self):
        self.attempt("x86", success=True)
        first = self.prefix
        self.target = self.root / "setup (2).MsI"
        self.target.touch()
        self.attempt("x64", success=True)
        self.assertNotEqual(self.prefix, first)
        self.assertFalse(Path(self.prefix).exists())
        existing = self.apps / "Already installed"
        self.target = existing / "drive_c/Program Files/Editor.exe"
        self.target.parent.mkdir(parents=True)
        self.target.touch()
        (existing / "system.reg").touch()
        self.usage.return_value.free = 300 << 20
        self.attempt("x64", success=True)
        self.assertEqual(Path(self.prefix), existing)

    def test_invalid_target_and_root_never_download(self):
        for args in ([], ["arm", str(self.target)], ["x64", "relative.exe"],
                     ["x86", "/missing/program.msi"], ["x86", str(self.scan)],
                     ["x64", str(self.target), "/quiet"]):
            self.attempt(args=args)
        with patch("os.geteuid", return_value=0):
            self.attempt()
        self.client.open.assert_not_called()

    def test_wrong_size_digest_status_and_origin(self):
        def changed(url, timeout):
            response = Response(url, data)
            response.headers = {}
            if field:
                setattr(response, field, value)
            return response
        self.client.open.side_effect = changed
        for data, field, value in ((self.body[:-1], None, None), (self.body + b"x", None, None),
                                   (b"z" + self.body[1:], None, None),
                                   (self.body, "url", "https://other.invalid/"),
                                   (self.body, "status", 206),
                                   (self.body, "headers", {"Content-Length": "1"})):
            self.attempt()
            self.assertEqual(self.calls, ["--prefix"])
        with self.assertRaises(api["Failure"]):
            api["NoRedirect"]().redirect_request(None, None, 302, "", {}, "https://other.invalid/")
        self.client.open.side_effect = TimeoutError()
        self.attempt()

    def test_fail_closed_on_guard_or_file_change(self):
        for self.scan_code in (1, 2, -9):
            self.attempt()
        self.scan_code, self.tamper = 0, True
        self.attempt()
        self.scan.unlink()
        self.client.open.reset_mock()
        self.attempt()
        self.client.open.assert_not_called()

    def test_space_and_live_memory_before_download(self):
        self.usage.return_value.free = 128 << 20
        self.attempt()
        self.usage.return_value.total = 0
        with patch.object(Path, "read_text", return_value="MemAvailable: 10000 kB"):
            self.attempt()
        self.client.open.assert_not_called()

    def test_interactive_setup_failure(self):
        self.installer_code = 1
        self.attempt()
        self.assertEqual(self.calls[-1], "--x11")


if __name__ == "__main__":
    unittest.main()
