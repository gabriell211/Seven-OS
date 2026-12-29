#!/usr/bin/python3
"""Offline regression checks for the PSF installer. No host installation."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import Mock, patch

PROGRAM = Path(__file__).resolve().parents[1]/"package/seven-system-tools/files/seven-python-win"
app = runpy.run_path(str(PROGRAM))["run"].__globals__
Failure = app["Failure"]


class PythonInstaller(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.home = Path(work.name)
        self.sample = dict(name="Windows installer (64-bit)", filesize=app["SIZE"],
                           sha256_sum=app["SHA256"],
                           url="https://www.python.org/ftp/python/3.15.3/python-3.15.3-amd64.exe")
        env = patch.dict(app, BASE=self.home)
        env.start()
        self.addCleanup(env.stop)

    def test_free_space_on_disk_and_live_ramfs(self):
        with patch.object(app["shutil"], "disk_usage") as usage:
            usage.return_value = Mock(total=5 * 1024**3, free=1)
            with self.assertRaisesRegex(Failure, "Espaço insuficiente"):
                app["check_space"]()
            usage.return_value = Mock(total=0, free=0)
            with patch.object(Path, "read_text", return_value="MemAvailable: 1024 kB"):
                with self.assertRaisesRegex(Failure, "Memória insuficiente"):
                    app["check_space"]()
            with patch.object(Path, "read_text", return_value="MemAvailable: 4194304 kB"):
                app["check_space"]()

    def test_only_official_stable_patch_releases(self):
        for url in ("https://example.org/ftp/python/3.15.3/python-3.15.3-amd64.exe",
                    self.sample["url"].replace("amd64", "arm64"),
                    self.sample["url"].replace("3.15.3", "3.15.4rc1"),
                    self.sample["url"].replace("3.15.3", "3.15.2"),
                    self.sample["url"].replace("3.15.3", "3.16.1")):
            with self.assertRaises(Failure):
                app["release"]([dict(self.sample, url=url)])
        for rows in ([self.sample]*2, [dict(self.sample, sha256_sum="0"*64)]):
            with self.assertRaises(Failure):
                app["release"](rows)
        self.assertEqual(app["release"]([self.sample]), (app["VERSION"], app["SIZE"], app["SHA256"]))
        newer = dict(self.sample, url=self.sample["url"].replace("3.15.3", "3.15.10"))
        self.assertEqual(app["release"]([newer, self.sample])[0], "3.15.10")

    def test_incomplete_or_changed_download_never_runs(self):
        opener = Mock()
        for payload in (b"test", b"te", b"testx"):
            response = io.BytesIO(payload)
            response.url = self.sample["url"]
            response.status = 200
            response.headers = {}
            opener.open.return_value = response
            with patch.dict(app, check_space=Mock()), patch.object(app["web"], "build_opener", return_value=opener), \
                    patch.object(app["subprocess"], "run") as process, self.assertRaises(Failure):
                app["install"](self.home, app["VERSION"], 4, hashlib.sha256(b"safe").hexdigest())
            process.assert_not_called()
            self.assertFalse((self.home/"current").exists())
            (self.home/"python-amd64.exe").unlink()

    def test_calendar_only_changes_the_known_upstream_file(self):
        path = self.home/"drive_c/SevenPython/Lib/calendar.py"
        path.parent.mkdir(parents=True)
        custom = b"    standalone_month_abbr = _localized_month('%Ob')".ljust(33393)
        path.write_bytes(custom)
        app["wine_calendar"](self.home)
        self.assertEqual(path.read_bytes(), custom)
        self.assertFalse(path.with_name("calendar.py.psf").exists())

    def test_repair_missing_pip_offline_and_require_recheck(self):
        release = app["VERSION"]
        folder = self.home/release/"drive_c/SevenPython"
        for f in app["FILES"]:
            (folder/f).parent.mkdir(parents=True, exist_ok=True)
            if f != app["PIP"]:
                (folder/f).touch()
        with patch.dict(app, download=Mock(), check_space=Mock()), patch.object(app["subprocess"], "run") as process:
            process.return_value.returncode = 0
            with self.assertRaisesRegex(Failure, "configurar o pip"):
                app["install"](self.home, release, app["SIZE"], app["SHA256"])
            self.assertEqual(process.call_args.args[0], [app["RUNNER"], folder/"python.exe",
                             "-I", "-m", "ensurepip", "--upgrade", "--default-pip"])
            self.assertFalse((self.home/"current").exists())

            def install_pip(args, **kwargs):
                if "ensurepip" in args:
                    (folder/app["PIP"]).touch()
                return Mock(returncode=0)

            process.side_effect = install_pip
            app["install"](self.home, release, app["SIZE"], app["SHA256"])
            self.assertEqual(app["current"](), release)
            self.assertIn("-c", process.call_args.args[0])

    def test_installer_and_verification_must_both_succeed(self):
        release = app["VERSION"]
        folder = self.home/release/"drive_c/SevenPython"
        with patch.dict(app, download=Mock(), check_space=Mock()), patch.object(app["subprocess"], "run") as process:
            process.return_value.returncode = 0
            with self.assertRaises(Failure):
                app["install"](self.home, release, app["SIZE"], app["SHA256"])
            self.assertFalse((self.home/"current").exists())
            self.assertEqual(process.call_args.args[0][0], "/usr/bin/seven-winexec")
            self.assertIn("InstallAllUsers=0", process.call_args.args[0])
            for f in app["FILES"]:
                (folder/f).parent.mkdir(parents=True,exist_ok=True)
                (folder/f).touch()
            process.side_effect = [Mock(returncode=0), Mock(returncode=1)]
            with self.assertRaises(Failure):
                app["install"](self.home, release, app["SIZE"], app["SHA256"])
            self.assertFalse((self.home/"current").exists())
            process.side_effect = None
            app["install"](self.home, release, app["SIZE"], app["SHA256"])
            self.assertEqual(app["current"](), release)
            self.assertFalse(app["status"]()["updateAvailable"])
            (self.home/"latest").write_text("3.15.10")
            self.assertTrue(app["status"]()["updateAvailable"])
            self.assertFalse(app["environment"](folder).get("PYTHONPATH"))


if __name__ == "__main__":
    unittest.main()
