#!/usr/bin/env python3
"""Offline checks. No downloads, systemctl, privileged operations or real profile."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import stat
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

    def test_only_trusted_controller_nodes_enter_the_private_display(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            devices = root/"dev/input"
            devices.mkdir(parents=True)
            (root/"run/udev/data").mkdir(parents=True)
            for index, name in enumerate(("event1", "event2", "js0", "event4", "event5", "mouse0", "event6")):
                (devices/name).touch()
                sysfs = root/"sys/class/input"/name
                sysfs.mkdir(parents=True)
                (sysfs/"dev").write_text("13:" + str(index))
                props = ["", "E:ID_INPUT_KEYBOARD=1", "", "E:ID_INPUT_MOUSE=1", "", "", ""][index]
                (root/f"run/udev/data/c13:{index}").write_text("E:ID_INPUT_JOYSTICK=1\n" + props)
            (devices/"event7").symlink_to("event1")
            actual = Path.lstat
            def metadata(path):
                if path.parent != devices or path.name == "event7":
                    info = actual(path)
                    return MockInfo(info.st_mode, 0 if path.name != "c13:4" else 1000, 0)
                number = {"event1": 0, "event2": 1, "js0": 2, "event4": 3, "event5": 4, "event6": 6}[path.name]
                return MockInfo(stat.S_IFCHR, 0, os.makedev(13 if number != 6 else 1, number))
            from collections import namedtuple
            MockInfo = namedtuple("MockInfo", "st_mode st_uid st_rdev st_size", defaults=[42])
            get_mounts = launcher["controller_mounts"]
            with patch.dict(get_mounts.__globals__, Path=lambda s: root/s.lstrip("/")), patch.object(Path, "lstat", metadata):
                mounts = get_mounts()
            self.assertEqual([mounts[i+1] for i in range(0, len(mounts), 6)],
                             [str(devices/"event1"), str(devices/"js0")])
            self.assertEqual(mounts[::3], ["--dev-bind-try", "--ro-bind-try"] * 2)

    def test_optional_read_only_x11_bridge(self):
        command = launcher["command"]
        x11 = "/usr/libexec/seven-x11"
        with tempfile.TemporaryDirectory() as tmp, patch.dict(command.__globals__, ROOT=Path(tmp)):
            self.assertNotIn(x11, command())  # Previous prepared root, no mount point.
            (Path(tmp) / x11[1:]).mkdir(parents=True)
            cmd = command()
            bridge = cmd.index(x11)
            self.assertEqual(cmd[bridge - 1:bridge + 2], ["--ro-bind-try", x11, x11])
            self.assertEqual(cmd.count(x11), 2)
            self.assertNotIn("/usr/libexec", cmd)
            self.assertNotIn("DISPLAY", cmd)
            self.assertEqual(cmd[cmd.index("WAYLAND_DISPLAY") + 1], "wayland-0")
            self.assertNotIn(x11, cmd[cmd.index("PATH") + 1])
            self.assertIn("libxcb-cursor0:amd64", prepare["PACKAGES"])

    def test_window_session(self):
        # Exercise the actual shell logic with no access to an X server or Steam.
        for mode in ("integrated", "legacy", "missing-wrapper", "broken-bridge", "bad-cookie"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                commands, bridge = root / "bin", root / "bridge"
                commands.mkdir()
                bridge.mkdir()

                def stub(path, body):
                    path.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
                    path.chmod(0o755)

                for command in ("touch", "sleep", "seq"):
                    (commands / command).symlink_to("/usr/bin/" + command)
                stub(commands / "id", "echo 1000")
                stub(commands / "mcookie", "echo bad" if mode == "bad-cookie" else "echo " + "a" * 32)
                stub(commands / "xauth", """
                    test "$*" = -q
                    read -r action display kind token
                    test "$action $display $kind" = "add :71 MIT-MAGIC-COOKIE-1"
                    test "$token" = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                    echo private > "$XAUTHORITY"
                """)
                stub(commands / "xdpyinfo", """
                    test "$DISPLAY" = :71
                    test -s "$XAUTHORITY"
                    test -f server
                    : > ready
                """)
                stub(commands / "openbox", ': > openbox')
                stub(commands / "steam", """
                    test "$*" = "-language brazilian"
                    test "$PATH" = "$XDG_RUNTIME_DIR/bin"
                    test "$DISPLAY" = :71
                    test -z "${WAYLAND_DISPLAY+x}"
                    test "$XDG_SESSION_TYPE $GDK_BACKEND" = "x11 x11"
                    test -s "$XAUTHORITY"
                    test -f ready
                    sleep 0.1
                    : > client
                """)
                stub(commands / "Xwayland", """
                    test "$*" = ":71 -geometry 1280x720 -nolisten tcp -auth $XAUTHORITY -noreset"
                    : > legacy
                    : > server
                    exec /bin/sleep 8
                """)
                if mode != "legacy":
                    stub(bridge / "xwayland-satellite", "exit 9" if mode == "broken-bridge" else """
                        test "$*" = :71
                        test "$WAYLAND_DISPLAY" = wayland-0
                        test -z "${DISPLAY+x}"
                        test "$PATH" = "$XDG_RUNTIME_DIR/bridge:/usr/bin:/bin"
                        test -s "$XAUTHORITY"
                        test "$(command -v Xwayland)" = "$XDG_RUNTIME_DIR/bridge/Xwayland"
                        exec Xwayland "$@"
                    """)
                    if mode != "missing-wrapper":
                        stub(bridge / "Xwayland", """
                            test "$*" = :71
                            : > integrated
                            : > server
                            exec /bin/sleep 8
                        """)
                script = (FILES / "seven-steam-session").read_text()
                script = script.replace("/usr/libexec/seven-x11", str(bridge))
                script = script.replace("/usr/bin/steam", str(commands / "steam"))
                env = {"PATH": str(commands), "XDG_RUNTIME_DIR": tmp, "WAYLAND_DISPLAY": "wayland-0"}
                result = subprocess.run(["/bin/sh", "-c", script], env=env, cwd=root,
                                        capture_output=True, text=True, timeout=5)
                success = mode not in ("bad-cookie", "broken-bridge")
                fallback = mode in ("legacy", "missing-wrapper")
                self.assertEqual(result.returncode == 0, success, result.stderr)
                self.assertEqual((root / "client").exists(), success)
                self.assertEqual((root / "integrated").exists(), mode == "integrated")
                self.assertEqual((root / "legacy").exists(), fallback)
                self.assertEqual((root / "openbox").exists(), fallback)
                self.assertEqual((root / "Xauthority").stat().st_mode & 0o777, 0o600)
                self.assertNotIn("a" * 32, result.stdout + result.stderr)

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
