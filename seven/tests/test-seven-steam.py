#!/usr/bin/env python3
"""Offline checks. No downloads, systemctl, privileged operations or real profile."""
import hashlib
import io
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch


FILES = Path(__file__).resolve().parents[1] / "package/seven-steam/files"
launcher = runpy.run_path(str(FILES / "seven-steam"))
prepare = runpy.run_path(str(FILES / "seven-steam-prepare"))


class SteamTests(unittest.TestCase):
    def test_download_requires_exact_pinned_bytes(self):
        payload = b"test image"
        download = prepare["download"]
        with tempfile.TemporaryDirectory() as tmp, patch.dict(
                download.__globals__, SIZE=len(payload), SHA256=hashlib.sha256(payload).hexdigest()):
            for index, data in enumerate([payload, payload[:-1], payload + b"!", b"X" + payload[1:]]):
                response = io.BytesIO(data)
                response.geturl = lambda: prepare["URL"]
                dest = Path(tmp) / str(index)
                with patch("urllib.request.urlopen", return_value=response) as opened:
                    if index:
                        with self.assertRaises(ValueError):
                            download(dest)
                    else:
                        download(dest)
                        self.assertEqual(payload, dest.read_bytes())
                    self.assertTrue(opened.call_args.args[0].startswith("https://"))

    def test_rejects_root_and_live(self):
        with patch("os.geteuid", return_value=0):
            self.assertEqual(launcher["status"]()[0], 2)
        with patch("os.geteuid", return_value=1000), patch("os.getegid", return_value=1000):
            for flag in ("seven.live=1", "seven.recovery=1"):
                with patch.object(Path, "read_text", return_value=flag):
                    self.assertIn("disco", launcher["status"]()[1])

    def test_unprepared_and_ready(self):
        status = launcher["status"]
        with tempfile.TemporaryDirectory() as tmp, patch.dict(status.__globals__, ROOT=Path(tmp)), \
                patch("os.geteuid", return_value=1000), patch("os.getegid", return_value=1000), \
                patch.object(Path, "read_text", return_value=""), patch("os.access", return_value=True), \
                patch.object(Path, "exists", return_value=True), patch("shutil.disk_usage") as usage:
            usage.return_value.free = 0
            self.assertEqual(status()[0], 2)
            usage.assert_called_once_with(Path(tmp).parent)
            usage.return_value.free = 8 * 1024**3
            self.assertEqual(status()[0], 1)
            steam = Path(tmp) / "usr/bin/steam"
            steam.parent.mkdir(parents=True)
            steam.touch()
            self.assertEqual(status()[0], 0)

    def test_installer_environment_and_mounts(self):
        proxy = "http://proxy.example.test:8080"
        with patch.dict("os.environ", {"HTTPS_PROXY": proxy, "UNRELATED": "secret"}, clear=True), \
                patch("subprocess.run", side_effect=OSError("stop before launch")) as run:
            with self.assertRaises(OSError):
                prepare["install"](Path("/test-root"))
        argv = run.call_args.args[0]
        env = run.call_args.kwargs["env"]
        self.assertEqual(env["https_proxy"], proxy)
        self.assertNotIn("UNRELATED", env)
        self.assertNotIn(proxy, argv)
        self.assertNotIn("CAP_SYS_ADMIN", argv)
        self.assertNotIn("/home/seven", argv)
        self.assertIn("/etc/resolv.conf", argv)
        self.assertIn(prepare["CERTS"], argv)
        for path in ("/tmp", "/var/tmp"):
            i = argv.index(path)
            self.assertEqual(argv[i-3:i], ["--perms", "1777", "--tmpfs"])
        self.assertEqual(argv[argv.index("--") + 1:], ["dpkg", "--add-architecture", "i386"])

    def test_private_home_and_user_namespace(self):
        cmd = launcher["command"]()
        self.assertEqual(launcher["ROOT"], prepare["ROOT"])
        self.assertIn("--unshare-user", cmd)
        self.assertIn("--clearenv", cmd)
        self.assertNotIn("--cap-add", cmd)
        self.assertNotIn("--no-sandbox", cmd)
        self.assertNotIn("-no-cef-sandbox", cmd)
        self.assertEqual(cmd[cmd.index("--ro-bind") + 1], str(prepare["ROOT"]))
        self.assertEqual(cmd.count("--bind"), 1)
        self.assertEqual(cmd[cmd.index("--bind") + 1], "/home/seven/.local/share/seven/steam")
        self.assertEqual(cmd[-1], "/usr/local/bin/seven-steam-session")
        self.assertNotIn("/dev/input", cmd)

    def test_dependencies_and_policy(self):
        for lib in ("libvulkan1", "mesa-vulkan-drivers", "libgl1-mesa-dri", "libpulse0",
                    "libegl1", "libegl-mesa0"):
            for arch in ("amd64", "i386"):
                self.assertIn(f"{lib}:{arch}", prepare["PACKAGES"])
        self.assertNotIn("steam-installer", prepare["PACKAGES"])
        self.assertEqual(prepare["VALVE_POOL"], "https://repo.steampowered.com/steam/pool/steam/s/steam/")
        self.assertEqual(len(prepare["VALVE"]), 3)
        for name, size, expected in prepare["VALVE"]:
            self.assertRegex(name, r"^steam-(launcher|libs-(amd64|i386))_[0-9.]+_(amd64|i386)\.deb$")
            self.assertRegex(expected, "^[a-f0-9]{64}$")
            self.assertGreater(size, 10000)
        policy = (FILES / "49-seven-steam.rules").read_text()
        self.assertIn('subject.user === "seven"', policy)
        self.assertIn('action.lookup("verb") === "start"', policy)
        self.assertIn(launcher["UNIT"], policy)


if __name__ == "__main__":
    unittest.main()
