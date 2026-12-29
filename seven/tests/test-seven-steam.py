#!/usr/bin/env python3
"""Offline checks. No downloads, systemctl, privileged operations or real profile."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import MagicMock, patch


FILES = Path(__file__).resolve().parents[1] / "package/seven-steam/files"
launcher = runpy.run_path(str(FILES / "seven-steam"))
prepare = runpy.run_path(str(FILES / "seven-steam-prepare"))


class SteamTests(unittest.TestCase):
    def test_control_socket_and_command_line(self):
        request = launcher["request"]
        transfer = prepare["Transfer"]()
        with tempfile.TemporaryDirectory() as tmp, patch("os.chown"):
            control = Path(tmp) / "control.sock"
            with patch.dict(transfer.run.__globals__, CONTROL=control, SESSION_UID=os.geteuid()), \
                    patch.dict(request.__globals__, CONTROL=control):
                idle = dict(ok=True, id="steam", phase="idle", received=0, total=0, cancellable=False)
                self.assertEqual(request("progress"), idle)
                self.assertFalse(request("cancel")["ok"])

                def active(job):
                    self.assertEqual(control.stat().st_mode & 0o777, 0o660)
                    self.assertEqual(request("progress")["phase"], "preparing")
                    self.assertFalse(request("cancel-anything")["ok"])
                    job.update("download", 16, 99)
                    with patch("sys.stdout", new_callable=io.StringIO) as stream:
                        self.assertEqual(launcher["main"](["progress"]), 0)
                        self.assertEqual(json.loads(stream.getvalue()), dict(
                            ok=True, id="steam", phase="download", received=16, total=99, cancellable=True))
                    with patch("sys.stdout", new_callable=io.StringIO) as stream:
                        self.assertEqual(launcher["main"](["cancel"]), 0)
                        self.assertTrue(json.loads(stream.getvalue())["ok"])
                    self.assertFalse(request("progress")["cancellable"])
                    with self.assertRaises(prepare["Cancelled"]):
                        job.update("installing")

                transfer.run(active)
                self.assertFalse(control.exists())
                self.assertEqual(request("progress"), idle)

    def test_preparation_cancellation_cleans_unpublished_tree(self):
        transfer = prepare["Transfer"]()
        provision = prepare["provision"]

        def cancel_during_download(path, job):
            path.write_bytes(b"partial")
            self.assertTrue(job.reply(b"cancel")["ok"])

        install = MagicMock()
        with tempfile.TemporaryDirectory() as tmp, patch.dict(
                provision.__globals__, STATE=Path(tmp), ROOT=Path(tmp)/"runtime", progress=MagicMock(),
                download=cancel_during_download, install=install):
            with self.assertRaises(prepare["Cancelled"]):
                provision(transfer)
            install.assert_not_called()
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_verified_download_progress_and_cancel(self):
        data = b"test data"
        transfer = prepare["Transfer"]()
        response = io.BytesIO(data)
        response.geturl = lambda: prepare["URL"]
        with tempfile.TemporaryDirectory() as tmp, patch("urllib.request.urlopen", return_value=response):
            prepare["fetch_verified"](Path(tmp)/"pkg", prepare["URL"], len(data),
                                      hashlib.sha256(data).hexdigest(), transfer, 10, 40)
            self.assertEqual(transfer.reply(b"progress")["received"], 10 + len(data))
            self.assertEqual(transfer.reply(b"progress")["total"], 40)
            self.assertTrue(transfer.reply(b"cancel")["ok"])
            with self.assertRaises(prepare["Cancelled"]):
                prepare["download"](Path(tmp)/"base", transfer)
            self.assertFalse((Path(tmp)/"base").exists())

    def test_apt_bytes_ignore_local_files_and_cache_moves(self):
        plan = prepare["planned_downloads"](
            "Package plan\n'file:/opt/seven-valve/steam.deb' steam.deb 1000 \n"
            "'https://example.invalid/foo' a_1%3a2.deb 25 MD5Sum:fake\n"
            "'https://example.invalid/bar' b.deb 15 MD5Sum:fake\n")
        self.assertEqual(plan, {"a_1%3a2.deb": 25, "b.deb": 15})
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp)
            partial = cache / "partial"
            partial.mkdir()
            (cache/"steam.deb").write_bytes(b"x" * 1000)
            (partial/"a_1%3a2.deb").write_bytes(b"x" * 8)
            self.assertEqual(prepare["received_bytes"](cache, plan), 8)
            (cache/"a_1%3a2.deb").write_bytes(b"x" * 25)
            (partial/"b.deb").write_bytes(b"x" * 15)
            self.assertEqual(prepare["received_bytes"](cache, plan), 40)

    def test_interrupt_download_only(self):
        transfer = prepare["Transfer"]()
        acquire = prepare["acquire"]
        with patch("subprocess.Popen") as start:
            for args in (["dpkg", "--add-architecture", "i386"], ["apt-get", "--no-download", "install"]):
                with self.assertRaises(ValueError):
                    acquire([], {}, args, transfer)
            start.assert_not_called()
            proc = start.return_value.__enter__.return_value
            proc.poll.return_value = None
            proc.wait.side_effect = lambda **kw: transfer.reply(b"cancel")
            with self.assertRaises(prepare["Cancelled"]):
                acquire([], {}, ["apt-get", "--download-only", "install"], transfer)
            proc.terminate.assert_called_once_with()
            proc.kill.assert_not_called()

    def test_install_boundary_is_not_cancellable(self):
        install = prepare["install"]
        for cancel in (True, False):
            transfer = prepare["Transfer"]()
            calls = []

            def acquire(sandbox, env, args, job, *rest, output=None):
                if "update" in args:
                    return
                self.assertIn("--download-only", args)
                if output:
                    output.write("'https://example.invalid/pkg' pkg.deb 70 check\n")
                elif cancel:
                    self.assertTrue(job.reply(b"cancel")["ok"])

            def run(args, **kwargs):
                command = args[args.index("--") + 1:]
                calls.append(command[0])
                if command[0] == "apt-get":
                    self.assertIn("--no-download", command)
                    self.assertFalse(transfer.reply(b"cancel")["ok"])
                    self.assertEqual(transfer.reply(b"progress"), dict(
                        ok=True, id="steam", phase="installing", total=70, received=70, cancellable=False))
                    raise RuntimeError("stop at install")

            with tempfile.TemporaryDirectory() as tmp, patch.dict(install.__globals__,
                    acquire=acquire, progress=MagicMock(), VALVE=()), patch("subprocess.run", side_effect=run):
                with self.assertRaises(prepare["Cancelled"] if cancel else RuntimeError):
                    install(Path(tmp), transfer)
            self.assertEqual(calls, ["dpkg"] if cancel else ["dpkg", "apt-get"])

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
            self.assertEqual(status()[0], 1)
            usage.assert_not_called()
            self.assertEqual(status(installing=True)[0], 2)
            usage.assert_called_once_with(Path(tmp).parent)
            usage.return_value.free = 8 * 1024**3
            self.assertEqual(status(installing=True)[0], 1)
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
