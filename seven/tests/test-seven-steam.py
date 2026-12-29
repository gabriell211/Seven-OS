#!/usr/bin/env python3
"""Offline checks. No downloads, systemctl, privileged operations or real profile."""
import fcntl
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import struct
import stat
import tempfile
import unittest
from unittest.mock import MagicMock, patch


FILES = Path(__file__).resolve().parents[1] / "package/seven-steam/files"
launcher = runpy.run_path(str(FILES / "seven-steam"))
prepare = runpy.run_path(str(FILES / "seven-steam-prepare"))


class SteamLibraryTests(unittest.TestCase):
    """Private profile fixtures only. No Steam account, network or client."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.home = self.root / "private"
        self.client = self.home / ".local/share/Steam"
        self.apps = self.client / "steamapps"
        self.apps.mkdir(parents=True)
        self.runtime = self.root / "run"
        self.runtime.mkdir()
        self.main = launcher["main"]
        context = patch.dict(self.main.__globals__, HOME=self.home, RUNTIME=self.runtime,
                             status=MagicMock(return_value=(0, "ready")), controller_mounts=lambda: [])
        context.start()
        self.addCleanup(context.stop)

    def manifest(self, appid, name, flags="4", directory=None, apps=None, kind="", create=True):
        apps = apps or self.apps
        apps.mkdir(parents=True, exist_ok=True)
        folder = directory or "game-" + appid
        file = apps / f"appmanifest_{appid}.acf"
        fields = {"appid": appid, "name": name, "StateFlags": flags, "installdir": folder}
        if kind:
            fields["type"] = kind
        body = "\n".join(f'"{k}" {json.dumps(v, ensure_ascii=False)}' for k, v in fields.items())
        file.write_text('// Valve\n"AppState" {\n' + body + '\n"UserConfig" { "language" "brazilian" }\n}')
        if create:
            (apps / "common" / folder).mkdir(parents=True, exist_ok=True)
        return file

    def listing(self):
        with patch("sys.stdout", new_callable=io.StringIO) as out, \
                patch("sys.stderr", new_callable=io.StringIO) as err, \
                patch("subprocess.run") as run:
            self.assertEqual(self.main(["games"]), 0)
            self.assertEqual(err.getvalue(), "")
            run.assert_not_called()
            return json.loads(out.getvalue())

    def test_no_steam_or_live_prints_empty_json_without_preparing(self):
        self.assertEqual(self.listing(), [])
        self.manifest("10", "Teste")
        for code in (1, 2):
            self.main.__globals__["status"].return_value = (code, "unavailable")
            self.assertEqual(self.listing(), [])

    def test_installed_flags_directory_and_ids(self):
        self.manifest("123", 'Ação "AZ"')
        self.manifest("4294967295", "Beta", flags="6")
        for appid in ("00", "0", "004", "10a", "4294967296", "１２"):
            self.manifest(appid, "Inválido")
        for index, flags in enumerate(("1", "2", "36", "132", "2052", "4x", "-1", ""), 200):
            self.manifest(str(index), "Parcial", flags=flags)
        self.manifest("400", "Excluído", create=False)
        self.manifest("401", "Fora", directory="..", create=False)
        self.manifest("402", "Fora", directory="/tmp", create=False)
        self.manifest("403", "Fora", directory="../common", create=False)
        self.manifest("404", "Troca de ID").rename(self.apps / "appmanifest_405.acf")
        (self.apps / "appmanifest_406.acf").write_text('"AppState" { "appid" "406"')
        (self.apps / "appmanifest_407.acf").write_bytes(b"\xff\xff")
        (self.apps / "appmanifest_408.acf").write_bytes(b"X" * (1024**2 + 1))
        os.mkfifo(self.apps / "appmanifest_409.acf")
        self.assertEqual(self.listing(), [
            {"id": "123", "name": 'Ação "AZ"', "icon": ""},
            {"id": "4294967295", "name": "Beta", "icon": ""},
        ])

    def test_library_mappings_legacy_and_current_and_icons(self):
        self.manifest("201", "Zeta")
        self.manifest("201", "Outro título", apps=self.home / "Jogos A/steamapps")
        self.manifest("202", "Beta", apps=self.home / "Jogos A/steamapps")
        self.manifest("203", "Alfa", apps=self.home / "Jogos B/steamapps")
        self.manifest("204", "Fora", apps=self.root / "Fora/steamapps")
        (self.apps / "libraryfolders.vdf").write_text('''"libraryfolders" {
            "0" { "path" "/home/seven/.local/share/Steam" "apps" { "201" "10" } }
            "1" { "path" "/home/seven/Jogos A" "apps" { "202" "20" } }
            "2" "/home/seven/Jogos B"
            "3" { "path" "/home/seven/../Fora" }
            "4" { "path" "/home/seven/symlink" }
        }''')
        (self.home / "symlink").symlink_to(self.root / "Fora")
        icon = self.home / ".local/share/icons/hicolor/128x128/apps/steam_icon_202.png"
        icon.parent.mkdir(parents=True)
        icon.write_bytes(b"local")
        (icon.parent / "steam_icon_201.png").symlink_to(self.root / "Fora/steamapps/appmanifest_204.acf")
        self.assertEqual(self.listing(), [
            {"id": "203", "name": "Alfa", "icon": ""},
            {"id": "202", "name": "Beta", "icon": icon.as_uri()},
            {"id": "201", "name": "Zeta", "icon": ""},
        ])

    def test_refuse_escaping_symlinks_and_invalid_metadata(self):
        manifest = self.manifest("321", "Jogo")
        outside = self.root / "outside"
        manifest.rename(outside)
        manifest.symlink_to(outside)
        self.manifest("322", "Jogo", create=False)
        (self.apps / "common/game-322").symlink_to(self.root)
        self.assertEqual(self.listing(), [])

    def test_sandbox_absolute_and_relative_links_and_accent_order(self):
        self.manifest("124", "Árvore")
        self.manifest("125", "Bandeira")
        local = self.home / ".steam"
        local.mkdir()
        (local / "root").symlink_to("/home/seven/.local/share/Steam")
        (local / "steam").symlink_to("root")
        self.manifest("126", "Çorra", apps=local / "debian-installation/steamapps")
        resolve = launcher["profile_path"]
        self.assertEqual(resolve(local / "root"), self.client)
        self.assertEqual(resolve(local / "steam"), self.client)
        (local / "loop").symlink_to("loop")
        (local / "escape").symlink_to("../../outside")
        self.assertIsNone(resolve(local / "loop"))
        self.assertIsNone(resolve(local / "escape"))
        self.assertEqual([i["id"] for i in self.listing()], ["124", "125", "126"])

    def test_components_are_hidden_without_appinfo(self):
        self.manifest("431960", "Software")
        self.manifest("228980", "Bibliotecas")
        for i, name in enumerate(("Proton Experimental", "Proton 9.0", "Steam Linux Runtime 3.0 (sniper)",
                                  "Steamworks Common Redistributables", "Proton BattlEye Runtime", "SteamVR",
                                  "Source SDK Base", "SteamLinuxRuntime_sniper", "Dedicated Server",
                                  "Level Editor", "Wallpaper Engine", "Tools", "Steam Runtime"), 100):
            self.manifest(str(i), name)
        self.manifest("124", "Objetos", kind="Tool")
        self.manifest("125", "Aplicativo", kind="Application")
        self.manifest("126", "Sessão de jogo", kind="Demo")
        self.manifest("127", "Caçadores")
        self.assertEqual([i["id"] for i in self.listing()], ["127", "126"])

    def test_appinfo_type_and_icon_for_all_supported_formats(self):
        for i in range(1, 6):
            self.manifest(str(i), "Título " + str(i))
        digest = "abcdef00" * 5
        icon = self.client / "steam/games" / (digest + ".ico")
        icon.parent.mkdir(parents=True)
        icon.write_bytes(b"local")
        cache = self.client / "appcache/appinfo.vdf"
        cache.parent.mkdir()
        names = ["appinfo", "common", "type", "clienticon"]
        for magic in (0x07564427, 0x07564428, 0x07564429):
            with self.subTest(magic=magic):
                table = magic == 0x07564429
                def key(name):
                    return struct.pack("<I", names.index(name)) if table else name.encode() + b"\0"

                records = bytearray()
                for appid, kind in ((999, b"Game"), (1, b"Game"), (2, b"tool"),
                                    (3, b"Application"), (4, b"Demo"), (5, b"DLC")):
                    body = bytes(40 if magic == 0x07564427 else 60)
                    body += b"\0" + key("appinfo") + b"\0" + key("common")
                    body += b"\1" + key("type") + kind + b"\0"
                    body += b"\1" + key("clienticon") + digest.encode() + b"\0\10\10\10"
                    records += struct.pack("<II", appid, len(body)) + body
                records += bytes(4)
                data = struct.pack("<II", magic, 1)
                if table:
                    data += struct.pack("<Q", 16 + len(records))
                    records += struct.pack("<I", len(names)) + b"".join(n.encode() + b"\0" for n in names)
                cache.write_bytes(data + records)
                self.assertEqual(self.listing(), [
                    {"id": "1", "name": "Título 1", "icon": icon.as_uri()},
                    {"id": "4", "name": "Título 4", "icon": icon.as_uri()},
                ])
        cache.write_bytes(struct.pack("<IIQ", 0x07564429, 1, 1024**3))
        self.assertEqual(len(self.listing()), 5)

    def test_play_rejects_invalid_and_unavailable(self):
        self.manifest("123", "Jogo")
        self.manifest("200", "Proton Experimental")
        with patch("sys.stderr", new_callable=io.StringIO), patch("subprocess.run") as run:
            for args in ([], ["123", "4"], [" 123"], ["0123"], ["123\n"], ["-1"], ["+1"],
                         ["0"], ["4294967296"], ["１２３"], ["123;echo"], ["999"], ["200"]):
                self.assertEqual(self.main(["play", *args]), 2)
            self.main.__globals__["status"].return_value = (1, "unavailable")
            self.assertEqual(self.main(["play", "123"]), 2)
            run.assert_not_called()

    def test_play_fresh_and_active_keep_the_sandbox(self):
        self.manifest("123", "Jogo")
        with patch.object(Path, "is_socket", return_value=True), patch("subprocess.run") as run:
            run.return_value.returncode = 0
            self.assertEqual(self.main(["play", "123"]), 0)
            fresh = run.call_args.args[0]
            self.assertEqual(fresh[-3:], ["/usr/local/bin/seven-steam-session", "-applaunch", "123"])
            with (self.runtime / "steam.lock").open("a") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.assertEqual(self.main(["play", "123"]), 0)
                active = run.call_args.args[0]
                self.assertTrue(active[-3].endswith("/steam-runtime-steam-remote"))
                self.assertEqual(active[-2:], ["-applaunch", "123"])
                self.assertNotIn("/usr/local/bin/seven-steam-session", active)
                run.side_effect = subprocess.TimeoutExpired(active, 8)
                with patch("sys.stderr", new_callable=io.StringIO):
                    self.assertEqual(self.main(["play", "123"]), 2)
            for cmd in (fresh, active):
                self.assertEqual(cmd[0], "/usr/bin/bwrap")
                self.assertIn("--unshare-user", cmd)
                self.assertIn("--clearenv", cmd)
                self.assertEqual(cmd[cmd.index("--bind") + 1], str(self.home))
                self.assertNotIn("/usr/bin/systemctl", cmd)
                self.assertNotIn("--no-sandbox", cmd)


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
        for mode in ("integrated", "play", "legacy", "missing-wrapper", "broken-bridge", "bad-cookie"):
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
                    test "$*" = "-language brazilian${EXPECTED_EXTRA:-}"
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
                args = []
                if mode == "play":
                    env["EXPECTED_EXTRA"] = " -applaunch 123"
                    args = ["-applaunch", "123"]
                result = subprocess.run(["/bin/sh", "-c", script, "test-session", *args], env=env, cwd=root,
                                        capture_output=True, text=True, timeout=5)
                success = mode not in ("bad-cookie", "broken-bridge")
                fallback = mode in ("legacy", "missing-wrapper")
                self.assertEqual(result.returncode == 0, success, result.stderr)
                self.assertEqual((root / "client").exists(), success)
                self.assertEqual((root / "integrated").exists(), mode in ("integrated", "play"))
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
