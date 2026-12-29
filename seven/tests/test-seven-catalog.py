#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Offline tests with synthetic APT output. No network, root daemon or package operations."""
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import sys
import tempfile
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

TOOL = Path(__file__).resolve().parents[1] / "package/seven-system-tools"
PROGRAM = TOOL / "files/seven-catalog"
mod = runpy.run_path(str(PROGRAM))["main"].__globals__
Problem = mod["Problem"]
SIM = """0 upgraded, 2 newly installed, 0 to remove and 0 not upgraded.
Inst libquadmath0 (14.2.0-19 Debian:13/stable [amd64])
Inst galculator (2.1.4-2 Debian:13/stable [amd64])
Conf libquadmath0 (14.2.0-19 Debian:13/stable [amd64])
Conf galculator (2.1.4-2 Debian:13/stable [amd64])
"""


def record(name, version, pool):
    return (f"Package: {name}\nVersion: {version}\nArchitecture: amd64\n"
            f"Filename: pool/{pool}/g/{name}/sample.deb\n"
            f"SHA256: {'e' * 64}\nSize: 123\nInstalled-Size: 1024\n")


INDEX = record("galculator", "2.1.4-2", "main") + "\n" + record("libquadmath0", "14.2.0-19", "updates/main")


class Catalog(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        absent = patch.dict(mod, DISCORD=Path(directory.name) / "absent")
        absent.start()
        self.addCleanup(absent.stop)

    def test_vendor_candidates_and_isolated_sources(self):
        # All five entries must resolve only through their own publisher.
        self.assertEqual(set(mod["VENDORS"]), {"code", "teamviewer", "anydesk", "brave-browser", "google-chrome-stable"})
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "debian.sources").write_text("Types: deb\nURIs: https://deb.debian.org/debian\n\n")
            (root / "preferences").write_text("Package: snapd*\nPin: version *\nPin-Priority: -1\n")
            rings = TOOL / "files/vendor-keys"
            for key, (url, suite, fingerprint) in mod["VENDORS"].items():
                policy = (f"{key}:\n  Candidate: 2.1-2\n  Version table:\n     2.1-2 990\n"
                          f"         -1 {url} {suite}/main amd64 Packages\n")
                with self.subTest(key=key), patch.dict(mod, RUN=root, KEYS=rings, trusted_file=lambda p:p.is_file()):
                    self.assertEqual(mod["policy_candidates"](policy, key), {key: "2.1-2"})
                    self.assertFalse(mod["policy_candidates"](policy))
                    self.assertFalse(mod["policy_candidates"](policy.replace(url, "https://invalid.example"), key))
                    self.assertFalse(mod["policy_candidates"](policy.replace("2.1-2 990", "1.2 990"), key))
                    options = mod["vendor_options"](key, [], False)
                    sources = root / (key + ".sources")
                    self.assertIn("Dir::Etc::sourcelist=" + str(sources), options)
                    self.assertNotIn("deb.debian.org", sources.read_text())
                    self.assertIn(f"Signed-By: {rings / (key + '.asc')} {fingerprint}", sources.read_text())
                    self.assertEqual(sources.read_text().count("URIs: "), 1)
                    mod["vendor_options"](key, [], True)
                    self.assertEqual(sources.read_text().count("URIs: "), 2)
                    prefs = (root / (key + ".preferences")).read_text()
                    self.assertIn("Pin-Priority: 990", prefs)
                    self.assertIn("Package: *\nPin: origin", prefs)
                    self.assertNotIn("trusted=yes", sources.read_text())
                with patch.dict(mod, RUN=root, trusted_file=lambda p:False), self.assertRaises(Problem):
                    mod["vendor_options"](key, [], False)

    def test_vendor_policy_cannot_authorize_unselected_product(self):
        self.assertRaises(Problem, mod["plan"], SIM.replace("libquadmath0", "anydesk"), "galculator")
        self.assertRaises(Problem, mod["operation"], "seven-desk")
        self.assertRaises(Problem, mod["operation"], "update seven-desk")
        self.assertRaises(Problem, mod["operation"], "brave-keyring")
        entry = record("brave-keyring", "1.20", "main").replace("Installed-Size: 1024\n", "")
        self.assertEqual(mod["sizes"]({"brave-keyring":"1.20"}, entry), (123, 1024**2))
        with self.assertRaises(Problem):
            mod["sizes"]({"code":"1.20"}, entry.replace("brave-keyring","code"))

    def test_vendor_launch_is_user_initiated_and_keeps_sandbox(self):
        with patch.object(subprocess, "Popen") as run:
            run.return_value.wait.return_value = 0
            for key in mod["VENDORS"]:
                self.assertTrue(mod["launch_vendor"](key, "Test", {})["ok"])
                args = run.call_args.args[0]
                self.assertNotIn("--no-sandbox", args)
                if key in ("anydesk", "teamviewer"):
                    self.assertEqual(args[:2], ["/usr/libexec/seven-win-x11", "--native"])
                    self.assertEqual(len(args), 3)
                else:
                    self.assertEqual(args[1:], ["--ozone-platform=wayland"])

    def test_fresh_user_helpers_do_not_need_subprocesses(self):
        with tempfile.TemporaryDirectory() as home, patch.object(Path, "home", return_value=Path(home)), \
                patch.dict(mod, installed_packages=dict, available=lambda path:True, snapshot=dict,
                           user_app=Mock(side_effect=AssertionError("unexpected subprocess"))):
            data = mod["client_listing"]()
            self.assertEqual(len(data["apps"]), 74)
            self.assertNotIn("npm", {item["id"] for item in data["apps"]})
            nodes = [a for a in data["apps"] if a["id"] == "nodejs"]
            self.assertEqual(len(nodes), 1)
            self.assertEqual(nodes[0]["category"], "Desenvolvimento")
            self.assertIn("npm", nodes[0]["description"])
            self.assertNotIn("nodejs", mod["APPS"])
            python = [a for a in data["apps"] if a["id"] == "python3-full"]
            self.assertEqual(len(python), 1)
            self.assertEqual(python[0]["category"], "Desenvolvimento")
            for component in ("pip", "venv", "IDLE"):
                self.assertIn(component, python[0]["description"])
            self.assertTrue({"python3-venv", "python3-pip", "python3-dev", "idle"}.isdisjoint(mod["APPS"]))
            self.assertEqual({a["id"] for a in data["apps"][-3:]}, {"nodejs", "discord", "seven-desk"})
            self.assertFalse(any(a["installed"] for a in data["apps"]))
            self.assertNotIn("partial", data)

    def test_contract_and_categories(self):
        with patch.dict(mod, live=lambda: True, desktop=lambda key: Path("/shortcut"),
                        installed_packages=lambda: {"galculator": "1.0"}, snapshot=dict):
            data = mod["main"](["list"])
        self.assertTrue(data["live"] and data["ok"])
        self.assertGreaterEqual(len(data["apps"]), 16)
        self.assertEqual({"Multimídia", "Criação", "Internet", "Jogos", "Produtividade", "Utilitários", "Desenvolvimento"},
                         {item["category"] for item in data["apps"]})
        self.assertEqual(["galculator"], [item["id"] for item in data["apps"] if item["installed"]])
        for item in data["apps"]:
            self.assertEqual(set(item), {"id", "title", "category", "description", "installed", "updateAvailable"})
            self.assertRegex(item["id"], "^[a-z][a-z0-9+.-]+$")
            self.assertNotIn(item["id"], mod["OTHER_STORES"])

    def test_dev_inventory_and_launch_routes(self):
        consoles = set(mod["CONSOLES"])
        desktops = set(mod["DEV_DESKTOP"])
        self.assertEqual(len(consoles), 39)
        self.assertEqual(len(desktops), 9)
        self.assertTrue(consoles.isdisjoint(desktops))
        expected = consoles | desktops | {"geany", "code"}
        self.assertEqual(expected, {k for k, v in mod["APPS"].items() if v[2] == "Desenvolvimento"})
        for key in consoles:
            self.assertRegex(mod["DEV"][key][2], "^[a-zA-Z0-9+.-]+$")
        self.assertEqual(mod["APPS"]["docker.io"][4:], ("docker-cli", "docker-buildx", "docker-compose"))
        with patch.dict(mod, desktop=lambda k: Path("/usr/bin/tool"),
                        installed_packages=lambda: dict.fromkeys(consoles, "1.0"),
                        launch_process=Mock(return_value={"ok": True})), patch.object(os, "geteuid", return_value=1000):
            for key in consoles:
                self.assertTrue(mod["launch"](key)["ok"])
                self.assertEqual(mod["launch_process"].call_args.args[0],
                                 ["/usr/libexec/seven-terminal-vte", "--ferramenta", key])
        with patch.object(os, "geteuid", return_value=0):
            with self.assertRaises(Problem):
                mod["console"]("cargo")
        with patch.object(os, "geteuid", return_value=1000):
            for key in ("code", "idle", "nodejs --eval", "../../bin/sh", "bash", "python3;ls"):
                with self.assertRaises(Problem):
                    mod["console"](key)

    def test_dev_does_not_confuse_system_python_with_venv(self):
        with patch.dict(mod, installed_packages=lambda: {"python3":"3.13", "perl-base":"5.4"},
                        desktop=lambda k: Path("/usr/bin/python3"), snapshot=dict):
            self.assertFalse(any(a["installed"] for a in mod["listing"]()["apps"]))
        with patch.dict(mod, installed_packages=lambda: {"python3-venv":"3.13"},
                        desktop=lambda k: None, snapshot=dict):
            self.assertFalse(any(a["installed"] for a in mod["listing"]()["apps"]))

    def test_linux_python_is_one_complete_native_package_set(self):
        parts = ("python3-full", "python3-pip", "python3-dev", "idle", "python-is-python3")
        self.assertEqual(mod["components"]("python3-full"), parts)
        self.assertTrue(set(parts[1:]).isdisjoint(mod["APPS"]))
        packages = dict.fromkeys(parts, "1.0")
        launch = Mock(return_value={"ok": True})
        with patch.dict(mod, installed_packages=lambda: packages, snapshot=lambda: {"versions": {"idle": "2.0"}},
                        desktop=lambda k: Path("/usr/share/applications/idle.desktop"), launch_process=launch), \
                patch.object(os, "geteuid", return_value=1000), patch.dict(os.environ, WAYLAND_DISPLAY="wayland-0"):
            def card():
                return next(a for a in mod["listing"]()["apps"] if a["id"] == "python3-full")
            self.assertTrue(card()["updateAvailable"])
            self.assertTrue(mod["launch"]("python3-full")["ok"])
            self.assertEqual(launch.call_args.args[0], ["/usr/libexec/seven-win-x11", "--native", "/usr/bin/idle"])
            packages.pop("python3-pip")
            self.assertFalse(card()["installed"])
            with self.assertRaises(Problem):
                mod["launch"]("python3-full")

    def test_python_can_update_pip_without_upgrading_unrelated_packages(self):
        sim = SIM.replace("galculator", "python3-pip").replace("Inst python3-pip (", "Inst python3-pip [2.1.3] (")
        fake = Mock(side_effect=["", "", sim, "", INDEX.replace("galculator", "python3-pip"), "", ""])
        before = dict.fromkeys(mod["PYTHON_PACKAGES"], "2.1.3")
        versions = Mock(side_effect=[before, {**before, "python3-pip": "2.1.4-2"}])
        with patch.dict(mod, command=fake, installed_packages=versions, desktop=Mock(return_value=Path("/shortcut")),
                        live=lambda: False, prepare=Mock(), check_space=Mock(), dpkg_revision=Mock(return_value=1),
                        newer=lambda old, new: new == "2.1.4-2", publish_versions=lambda _: {"python3-pip": "2.1.4-2"}):
            self.assertTrue(mod["install"]("python3-full", True)["ok"])
        for index in (2, 5, 6):
            args = fake.call_args_list[index].args[0]
            self.assertEqual(args[args.index("install") + 1:], ["python3-pip=2.1.4-2"])

    def test_service_defaults_are_local_and_never_replace_settings(self):
        with tempfile.TemporaryDirectory() as folder:
            where = Path(folder)
            def prepare(name):
                return where / name.lstrip("/")
            with patch.dict(mod, Path=prepare):
                configure = mod["configure_local_service"]
                configure("postgresql", {"postgresql-common":"123"})
                self.assertEqual(list(where.iterdir()), [])
                configure("postgresql", {})
                self.assertEqual(prepare("/etc/postgresql-common/createcluster.d/50-seven-local.conf").read_text(),
                                 "create_main_cluster = false\n")
                configure("docker.io", {})
                cfg = prepare("/etc/docker/daemon.json")
                self.assertEqual(json.loads(cfg.read_text()),
                                 {"bridge":"none","iptables":False,"ip6tables":False,
                                  "ip-forward":False,"ip-masq":False,"storage-driver":"vfs"})
                cfg.write_text("{}")
                configure("docker.io", {})
                self.assertEqual(cfg.read_text(), "{}")

    def test_only_selected_actions_and_ids(self):
        with patch.object(socket, "socket", side_effect=AssertionError("no connection")):
            for args in ([], ["remove", "vlc"], ["install", "foo"], ["install", "--help"],
                         ["launch", "../file"], ["install", "vlc", "extra"], ["install", "gnome-software"], ["install", "refresh"], ["update", "unknown"],
                         ["refresh", "geany"], ["update", "vlc geany"]):
                result = mod["safe_call"](mod["main"], args)
                self.assertFalse(result["ok"])
                self.assertTrue(result["message"])
                self.assertNotIn(b"\n", mod["encode"](result))

    def test_pt_br_packages_are_part_of_the_transaction(self):
        translations = {
            "libreoffice-writer": {"libreoffice-l10n-pt-br", "hunspell-pt-br", "hyphen-pt-br"},
            "libreoffice-calc": {"libreoffice-l10n-pt-br", "hunspell-pt-br"},
            "firefox-esr": {"firefox-esr-l10n-pt-br", "hunspell-pt-br"},
            "thunderbird": {"thunderbird-l10n-pt-br", "hunspell-pt-br"},
            "vlc": {"vlc-l10n", "qttranslations5-l10n"},
            "krita": {"krita-l10n", "qttranslations5-l10n"},
            "keepassxc": {"qttranslations5-l10n"},
        }
        for key, expected in translations.items():
            with self.subTest(key=key):
                fake = Mock(side_effect=["", "", SIM.replace("galculator", key),
                                         INDEX.replace("galculator", key), "", ""])
                with patch.dict(mod, command=fake, installed_packages=Mock(side_effect=[set(), {key}]),
                                live=lambda: False, desktop=Mock(return_value=Path("/shortcut")),
                                prepare=Mock(), check_space=Mock(), dpkg_revision=Mock(return_value=1)):
                    self.assertTrue(mod["install"](key)["ok"])
                for action in (2, 4, 5):
                    argv = fake.call_args_list[action].args[0]
                    self.assertTrue(expected.issubset(argv[argv.index("install") + 2:]))
                self.assertFalse(expected.intersection(mod["APPS"]))

    def test_packet_and_user_validation(self):
        for request, valid in [(b"galculator", True), (b"vlc extra", False), (b"vlc\n", False),
                               (b"Z" * 120, False), (b"", False)]:
            a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
            with a, b:
                a.send(request)
                with self.assertRaises(Problem):
                    mod["receive"](b, os.getuid() + 1)
                if valid:
                    self.assertEqual("galculator", mod["receive"](b, os.getuid()))
                else:
                    with self.assertRaises(Problem):
                        mod["receive"](b, os.getuid())

    def test_package_state(self):
        rows = ("vlc\tamd64\tinstall ok installed\t3.0\ngeany\ti386\tinstall ok installed\t2.0\n"
                "galculator\tamd64\tinstall ok unpacked\t1.0\nmousepad\tall\thold ok installed\t1.3\n")
        with patch.dict(mod, command=Mock(return_value=rows)):
            self.assertEqual({"vlc":"3.0", "mousepad": None}, mod["installed_packages"]())

    def test_version_order_and_offline_listing(self):
        # dpkg version comparison only, no package transactions.
        installed = {"galculator": "1:1.2-1", "vlc": "2.0", "geany": None, "mpv": "3.0"}
        available = {"galculator": "1:1.10-1", "vlc": "2.0", "geany": "4.0", "mpv": "2.0", "gimp": "4.0"}
        with patch.dict(mod, installed_packages=lambda: installed, desktop=lambda key: Path("/shortcut"),
                        live=lambda: False, snapshot=lambda: {"versions": available}), \
                patch.object(socket, "socket", side_effect=AssertionError("offline")):
            data = mod["main"](["list"])
            self.assertEqual([r["id"] for r in data["apps"] if r["updateAvailable"]], ["galculator"])
            self.assertEqual(sum(a["installed"] for a in data["apps"]), 4)
            with patch.dict(mod, snapshot=dict):
                self.assertFalse(any(row["updateAvailable"] for row in mod["listing"]()["apps"]))
        self.assertFalse(mod["newer"]("2:1.0", "1:9.9"))
        self.assertTrue(mod["newer"]("1.0~rc1", "1.0"))

    def test_only_repositories_with_a_matching_candidate(self):
        metadata = """vlc:
  Candidate: 2.0
  Version table:
 *** 2.0 100
        100 /var/lib/dpkg/status
     1.9 500
        500 https://deb.debian.org/debian trixie/main amd64 Packages
geany:
  Candidate: 2.0
  Version table:
     2.0 500
        500 https://example.invalid/debian trixie/main amd64 Packages
firefox-esr:
  Candidate: 120.1-1
  Version table:
     120.1-1 500
        500 https://deb.debian.org/debian-security trixie-security/main amd64 Packages
"""
        self.assertEqual(mod["policy_candidates"](metadata), {"firefox-esr": "120.1-1"})

    def test_expired_untrusted_or_broken_cache(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(mod, CACHE=Path(tmp), trusted_file=lambda path: True), \
                patch.object(mod["time"], "time", return_value=100):
            path = Path(tmp, "versions.json")
            valid = {"created": 80, "expires": 130, "versions": {"vlc": "1:3.4"}}
            path.write_text(json.dumps(valid))
            self.assertEqual(mod["snapshot"](), valid)
            with patch.dict(mod, trusted_file=lambda _: False):
                self.assertFalse(mod["snapshot"]())
            for content in ("broken", "[]", json.dumps(dict(valid, expires=99)),
                            json.dumps(dict(valid, created=110)), json.dumps(dict(valid, expires=100000))):
                path.write_text(content)
                self.assertFalse(mod["snapshot"]())

    def test_signed_index_expiry(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(mod, CACHE=Path(tmp), trusted_file=lambda _: True):
            directory = Path(tmp, "lists")
            directory.mkdir()
            for suite, repo in mod["SUITES"].items():
                path = directory / f"deb.debian.org_{repo}_dists_{suite}_InRelease"
                until = "" if suite == "trixie" else "Valid-Until: Thu, 01 Jan 1970 01:00:00 UTC\n"
                path.write_text(f"Origin: Debian\nCodename: {suite}\n" + until)
            self.assertEqual(mod["expiry"](3000), 3600)
            with self.assertRaisesRegex(Problem, "expirou"):
                mod["expiry"](3601)
            with patch.dict(mod, trusted_file=lambda _: False):
                with self.assertRaises(Problem):
                    mod["expiry"](3000)

    def test_refresh_skips_unneeded_network_and_limits_failed_retries(self):
        network = Mock(side_effect=Problem("offline"))
        published = Mock()
        with patch.dict(mod, installed_packages=dict, command=network, prepare=Mock(), check_space=Mock(),
                        publish_versions=published, LAST_REFRESH=None, live=lambda: False, snapshot=dict):
            self.assertTrue(mod["refresh"]()["ok"])
            with patch.dict(mod, installed_packages=lambda: {"vlc": "1.0"}):
                with patch.dict(mod, snapshot=lambda: {"created": mod["time"].time()}):
                    self.assertTrue(mod["refresh"]()["ok"])
                network.assert_not_called()
                with self.assertRaisesRegex(Problem, "offline"):
                    mod["refresh"]()
                with self.assertRaisesRegex(Problem, "Aguarde"):
                    mod["refresh"]()
                self.assertEqual(network.call_count, 1)
                published.assert_not_called()

    def test_update_is_scoped_to_the_fixed_app_and_language_packages(self):
        sim = SIM.replace("galculator", "vlc").replace("Inst vlc (", "Inst vlc [2.1.3] (")
        fake = Mock(side_effect=["", "", "", sim, "", INDEX.replace("galculator", "vlc"), "", ""])
        versions = Mock(side_effect=[{"vlc": "2.1.3"}, {"vlc": "2.1.4-2"}])
        with patch.dict(mod, command=fake, installed_packages=versions, desktop=Mock(return_value=Path("/shortcut")),
                        live=lambda: False, prepare=Mock(), check_space=Mock(), dpkg_revision=Mock(return_value=1),
                        publish_versions=lambda _: {"vlc": "2.1.4-2"}):
            self.assertTrue(mod["install"]("vlc", True)["ok"])
        for index in (3, 6, 7):
            args = fake.call_args_list[index].args[0]
            self.assertIn("--no-remove", args)
            self.assertNotIn("--no-upgrade", args)
            self.assertNotIn("upgrade", args)
            self.assertEqual(args[args.index("install") + 1:], ["vlc=2.1.4-2", *mod["APPS"]["vlc"][4:]])

    def test_update_refuses_missing_held_equal_or_older(self):
        with patch.dict(mod, live=lambda: False, prepare=Mock(), check_space=Mock(), command=Mock(return_value=""),
                        publish_versions=lambda _: {"vlc": "2.0"}):
            for packages in ({}, {"vlc": None}, {"vlc": "2.0"}):
                with patch.dict(mod, installed_packages=lambda: packages):
                    with self.assertRaises(Problem):
                        mod["install"]("vlc", True)

    def test_launch_unprivileged_and_without_shell(self):
        with patch.object(os, "geteuid", return_value=0):
            with self.assertRaises(Problem):
                mod["launch"]("galculator")
        path = Path("/usr/share/applications/galculator.desktop")
        with patch.object(os, "geteuid", return_value=1000), patch.object(subprocess, "run") as run, \
                patch.dict(mod, desktop=lambda _: path, installed_packages=lambda: {"galculator"}):
            self.assertTrue(mod["launch"]("galculator")["ok"])
        self.assertEqual(run.call_args.args[0], ["/usr/bin/gio", "launch", str(path)])
        self.assertFalse(run.call_args.kwargs.get("shell"))
        for name in ("stdin", "stdout", "stderr"):
            self.assertEqual(run.call_args.kwargs[name], subprocess.DEVNULL)

    def test_fixed_repository_and_trust(self):
        with tempfile.TemporaryDirectory() as tmp:
            key = Mock()
            key.stat.return_value = SimpleNamespace(st_mode=0o100644, st_uid=0, st_size=1)
            key.__str__ = Mock(return_value="/usr/share/keyrings/debian-archive-keyring.pgp")
            directory = Path(tmp)
            with patch.dict(mod, RUN=directory, CACHE=directory, KEYRING=key):
                mod["prepare"]()
                options = mod["apt_options"]()
                key.stat.return_value.st_uid = 1000
                with self.assertRaises(Problem):
                    mod["prepare"]()
            sources = (directory / "debian.sources").read_text()
            self.assertEqual([line[6:] for line in sources.splitlines() if line.startswith("URIs: ")],
                             ["https://deb.debian.org/debian", "https://deb.debian.org/debian-security"])
            self.assertEqual(sources.count("Components: main\n"), 2)
            self.assertEqual(sources.count("Signed-By: /usr/share/keyrings/debian-archive-keyring.pgp"), 2)
            self.assertIn("Suites: trixie trixie-updates", sources)
            self.assertIn("Suites: trixie-security", sources)
            self.assertIn("Pin-Priority: -1", (directory / "preferences").read_text())
            for option in ("Acquire::https::Verify-Peer=true", "Acquire::https::Verify-Host=true",
                           "APT::Get::AllowUnauthenticated=false", "APT::Get::allow-downgrades=false",
                           "Acquire::Check-Valid-Until=true", "APT::Update::Error-Mode=any",
                           f"Dir::Etc::sourceparts={directory}/empty"):
                self.assertIn(option, options)

    def test_removal_changes_and_other_stores_rejected(self):
        for extra in ("Remv steam", "Purg wine", "Conf previous", "Inst gnome-software",
                      "Inst steam-launcher", "Inst waydroid", "Inst seven-desktop", "Inst synaptic"):
            with self.assertRaises(Problem):
                mod["plan"](SIM + extra + " (1.2 Debian:13/stable [amd64])\n", "galculator")
        with patch.dict(mod, command=Mock(side_effect=Problem("older"))):
            with self.assertRaises(Problem):
                mod["plan"](SIM.replace("Inst libquadmath0 ", "Inst libquadmath0 [15] "), "galculator")

    def test_only_complete_authenticated_plan(self):
        versions = mod["plan"](SIM, "galculator")
        self.assertEqual(mod["sizes"](versions, INDEX), (246, 2097152))
        for text in ("", INDEX.replace("updates/main", "contrib"), INDEX.replace("SHA256", "MD5"),
                     INDEX.replace("amd64", "i386"), INDEX.replace("2.1.4-2", "older")):
            with self.assertRaises(Problem):
                mod["sizes"](versions, text)

    def test_space_ramfs_and_disk(self):
        fs = SimpleNamespace(f_blocks=0, f_bavail=0, f_frsize=4096)
        with patch.object(os, "statvfs", return_value=fs), patch.dict(mod, ram_available=lambda: 300 * 1024**2):
            mod["check_space"](400000, 1800000, True)
            with self.assertRaisesRegex(Problem, "Live"):
                mod["check_space"](300000000, 300000000, True)
            fs.f_blocks = 1000000
            with self.assertRaisesRegex(Problem, "Espaço"):
                mod["check_space"](400000, 1800000, False)

    def test_quiet_lookup_and_space_error_only_after_install_request(self):
        for temporary in (True, False):
            fs = SimpleNamespace(f_blocks=0 if temporary else 10000, f_bavail=0, f_frsize=4096)
            network = Mock()
            with self.subTest(live=temporary), patch.object(os, "statvfs", return_value=fs), patch.dict(
                    mod, ram_available=lambda: 0, installed_packages=lambda: {"vlc": "1.0"}, command=network,
                    prepare=Mock(), snapshot=dict, LAST_REFRESH=None, live=lambda: temporary):
                self.assertEqual(mod["refresh"](), {"ok": True, "message": ""})
                self.assertTrue(mod["listing"]()["ok"])
                with self.assertRaisesRegex(Problem, "Memória insuficiente" if temporary else "Espaço insuficiente"):
                    mod["install"]("galculator")
                network.assert_not_called()

    def test_install_rejects_oversize_plan_before_download(self):
        for large in (False, True):
            records = INDEX.replace("Installed-Size: 1024", "Installed-Size: 131072") if large else INDEX
            fake = Mock(side_effect=["", "", SIM, records, "", ""])
            fs = SimpleNamespace(f_blocks=0, f_bavail=0, f_frsize=4096)
            with self.subTest(large=large), patch.object(os, "statvfs", return_value=fs), patch.dict(
                    mod, ram_available=lambda: 200 * 1024**2, command=fake, live=lambda: True,
                    prepare=Mock(), dpkg_revision=lambda: 1, desktop=lambda key: Path("/shortcut"),
                    installed_packages=Mock(side_effect=[set(), {"galculator"}])):
                result = mod["safe_call"](mod["install"], "galculator")
                self.assertEqual(result["ok"], not large)
                self.assertEqual("Memória insuficiente" in result["message"], large)
                self.assertEqual(fake.call_count, 4 if large else 6)

    def test_mock_install_sequence_and_live_notice(self):
        fake = Mock(side_effect=["", "", SIM, INDEX, "", ""])
        with patch.dict(mod, command=fake, installed_packages=Mock(side_effect=[set(), {"galculator"}]),
                        live=lambda: True, desktop=Mock(return_value=Path("/shortcut")), prepare=Mock(),
                        check_space=Mock(), dpkg_revision=Mock(return_value=(1, 2))):
            self.assertIn("Live", mod["install"]("galculator")["message"])
        calls = [call.args[0] for call in fake.call_args_list]
        self.assertIn("--audit", calls[0])
        self.assertIn("update", calls[1])
        self.assertIn("--simulate", calls[2])
        self.assertIn("show", calls[3])
        self.assertIn("--download-only", calls[4])
        self.assertIn("--no-download", calls[5])
        for i in (2, 4, 5):
            self.assertIn("--no-remove", calls[i])
            self.assertIn("--no-install-recommends", calls[i])
            self.assertIn("--no-upgrade", calls[i])
            self.assertEqual(calls[i][-2:], ["install", "galculator"])

    def test_dpkg_change_during_download(self):
        fake = Mock(side_effect=["", "", SIM, INDEX, ""])
        with patch.dict(mod, command=fake, installed_packages=set, live=lambda: False, prepare=Mock(),
                        check_space=Mock(), dpkg_revision=Mock(side_effect=[1, 2])):
            with self.assertRaisesRegex(Problem, "mudou"):
                mod["install"]("galculator")
        self.assertEqual(fake.call_count, 5)

    def test_error_mapping(self):
        for error, message in [(b"Could not get lock", "Aguarde"), (b"Invalid signature", "autenticar"),
                               (b"no space left", "Espaço"), (b"dpkg was interrupted", "reparo")]:
            p = subprocess.CompletedProcess(["fixture"], 100, stderr=error)
            with patch.object(subprocess, "run", return_value=p):
                result = mod["safe_call"](mod["command"], ["fixture"], 1)
            self.assertFalse(result["ok"])
            self.assertIn(message, result["message"])

    def test_installer_is_idempotent(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("usr/bin/apt-get", "usr/bin/apt-cache", "usr/bin/dpkg", "usr/bin/dpkg-query",
                         "usr/bin/python3", "usr/bin/gio", "usr/lib/apt/methods/https", "var/lib/dpkg/status",
                         "usr/share/keyrings/debian-archive-keyring.pgp", "etc/ssl/certs/ca-certificates.crt"):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture")
                path.chmod(0o755)
            for _ in range(2):
                subprocess.run(["bash", TOOL / "install-catalog.sh", root], check=True)
            self.assertEqual((root / "usr/bin/seven-catalog").read_bytes(), PROGRAM.read_bytes())
            unit = "seven-catalog.service"
            self.assertEqual((root / "etc/systemd/system/multi-user.target.wants" / unit).readlink(),
                             Path("/usr/lib/systemd/system") / unit)

    def test_bad_cli_json_and_code(self):
        result = subprocess.run(["/usr/bin/python3", "-I", PROGRAM, "install", "unknown-app"],
                                capture_output=True, stdin=subprocess.DEVNULL, timeout=5)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(len(result.stdout.splitlines()), 1)
        self.assertFalse(json.loads(result.stdout)["ok"])


class Transfers(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = Path(directory.name) / "archives"
        (self.folder / "partial").mkdir(parents=True)
        self.active = mod["Transfer"]()
        self.jobs = mod["Jobs"]()
        fixture = patch.dict(mod, CACHE=Path(directory.name), ACTIVE=self.active, live=lambda: False,
                             installed_packages=dict, prepare=Mock(), check_space=Mock(),
                             dpkg_revision=Mock(return_value=1), desktop=Mock(return_value=Path("/shortcut")))
        fixture.start()
        self.addCleanup(fixture.stop)

    def submit(self, value):
        client, server = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        self.addCleanup(client.close)
        client.settimeout(4)
        client.send(value.encode("ascii"))
        with self.assertRaises(Problem):
            mod["receive"](server, os.getuid() + 1)
        self.jobs.submit(server, mod["receive"](server, os.getuid()))
        return client

    @staticmethod
    def result(client):
        return json.loads(client.recv(8192))

    def control(self, value):
        return self.result(self.submit(value))

    def test_archive_bytes_and_control_scope(self):
        for value in ("progress discord", "cancel steam", "progress", "cancel", "progress vlc mpv"):
            with self.assertRaises(Problem):
                mod["operation"](value)
        self.active.start("galculator")
        self.assertEqual(self.control("progress galculator")["phase"], "preparing")
        self.active.download({"foo_1:2_amd64.deb": 100, "bar_3_all.deb": 200})
        name = "foo_1%3a2_amd64.deb"
        (self.folder / "partial" / name).write_bytes(b"a" * 35)
        (self.folder / "bar_3_all.deb").write_bytes(b"b" * 200)
        (self.folder / "bar_2_all.deb").write_bytes(b"x" * 999)
        self.assertEqual(self.control("progress galculator"),
                         dict(ok=True, id="galculator", phase="download", received=235, total=300, cancellable=True))
        (self.folder / name).write_bytes(b"a" * 100)
        self.assertEqual(self.control("progress galculator")["received"], 300)
        self.assertFalse(self.control("cancel vlc")["ok"])
        self.assertEqual(self.control("progress vlc")["phase"], "idle")
        self.assertTrue(self.control("cancel galculator")["ok"])
        with self.assertRaises(Problem):
            self.active.commit()

    def test_inert_downloader_is_reaped_before_reply(self):
        partial = self.folder / "partial/galculator_2.1.4-2_amd64.deb"
        children = []
        popen = subprocess.Popen
        command = mod["command"]

        def harmless(argv, **kwargs):
            self.assertIn("--download-only", argv)
            code = "import pathlib,sys,time; pathlib.Path(sys.argv[1]).write_bytes(b'x'*40); time.sleep(10)"
            child = popen([sys.executable, "-I", "-c", code, str(partial)], **kwargs)
            children.append(child)
            return child

        def fake(argv, timeout):
            if "--download-only" in argv:
                return command(argv, timeout)
            self.assertNotIn("--no-download", argv)
            return SIM if "--simulate" in argv else INDEX if "show" in argv else ""

        with patch.dict(mod, command=fake), patch.object(subprocess, "Popen", side_effect=harmless):
            request = self.submit("galculator")
            try:
                deadline = time.monotonic() + 3
                while not partial.exists() and time.monotonic() < deadline:
                    time.sleep(.01)
                status = self.control("progress galculator")
                self.assertEqual((status["received"], status["total"]), (40, 246))
            finally:
                self.assertTrue(self.control("cancel galculator")["ok"])
                self.jobs.worker.join(4)
            self.assertEqual(self.result(request), dict(ok=False, message=mod["CANCELLED"]))
        self.assertIsNotNone(children[0].returncode)
        self.assertEqual(self.control("progress galculator")["phase"], "idle")

    def test_cancel_between_download_and_commit(self):
        fake = Mock(side_effect=["", "", SIM, INDEX, ""])

        def revision():
            if self.active.phase == "download":
                self.assertTrue(self.control("cancel galculator")["ok"])
            return 1

        with patch.dict(mod, command=fake, dpkg_revision=revision):
            self.assertEqual(self.control("galculator"), dict(ok=False, message=mod["CANCELLED"]))
        self.assertEqual(fake.call_count, 5)

    def test_final_install_never_cancellable_or_timed_out(self):
        responses = iter(["", "", SIM, INDEX, ""])
        command = mod["command"]

        def fake(argv, timeout):
            if "--no-download" not in argv:
                return next(responses)
            self.assertEqual(self.control("progress galculator"),
                             dict(ok=True, id="galculator", phase="installing",
                                  total=246, received=246, cancellable=False))
            self.assertFalse(self.control("cancel galculator")["ok"])
            return command(argv, timeout)

        with patch.dict(mod, command=fake, installed_packages=Mock(side_effect=[{}, {"galculator": "2.1.4-2"}]),
                        interruptible=Mock(side_effect=AssertionError("dpkg may not be interrupted"))), \
                patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, stdout=b"")) as run:
            self.assertTrue(self.control("galculator")["ok"])
            self.assertIsNone(run.call_args.kwargs["timeout"])
        self.assertFalse(self.control("cancel galculator")["ok"])

    def test_one_cancellable_reservation_during_refresh(self):
        for cancel, value in ((False, "galculator"), (True, "galculator"), (False, "update galculator")):
            entered, release = threading.Event(), threading.Event()

            def lookup():
                entered.set()
                release.wait(4)
                mod["CONTEXT"].job.check()
                return dict(ok=False, message="unexpected refresh completion")

            transaction = Mock(return_value=dict(ok=True, message="completed"))
            with self.subTest(cancel=cancel, value=value), patch.dict(mod, refresh=lookup, transaction=transaction):
                refresh = self.submit("refresh")
                self.assertTrue(entered.wait(2))
                request = self.submit(value)
                try:
                    self.assertTrue(self.control("progress galculator")["cancellable"])
                    self.assertEqual(self.control("vlc")["message"], mod["BUSY"])
                    self.assertEqual(self.control("refresh")["message"], mod["BUSY"])
                    if cancel:
                        self.assertTrue(self.control("cancel galculator")["ok"])
                    transaction.assert_not_called()
                finally:
                    release.set()
                    self.jobs.worker.join(4)
                self.assertTrue(self.result(refresh)["ok"])
                self.assertEqual(self.result(request)["ok"], not cancel)
                if cancel:
                    transaction.assert_not_called()
                else:
                    transaction.assert_called_once_with("galculator", value.startswith("update "))


class DiscordClient(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.helper = Path(directory.name) / "seven-discord"
        self.helper.touch(mode=0o700)
        self.service = Mock(return_value=mod["answer"](True, "Catálogo consultado."))
        for fixture in (patch.dict(mod, DISCORD=self.helper, SEVEN_DESK=Path(directory.name) / "missing", installed_packages=dict, live=lambda: False,
                                   snapshot=dict, request=self.service, user_status=lambda key: mod["user_app"](key, "status")),
                        patch.object(os, "getresuid", return_value=(1000, 1000, 1000))):
            fixture.start()
            self.addCleanup(fixture.stop)
        runner = patch.object(subprocess, "run", side_effect=AssertionError("unexpected subprocess"))
        self.run_helper = runner.start()
        self.addCleanup(runner.stop)

    @staticmethod
    def result(**fields):
        return subprocess.CompletedProcess([], 0 if fields["ok"] else 1, stdout=mod["encode"](fields) + b"\n")

    def test_local_status_only_and_not_an_authorized_package(self):
        self.assertEqual(len(mod["APPS"]), 71)
        self.assertNotIn("discord", mod["APPS"])
        self.assertEqual(len(mod["listing"]()["apps"]), 71)
        for request in ("discord", "update discord"):
            with self.assertRaises(Problem):
                mod["operation"](request)
        self.run_helper.side_effect = [self.result(ok=True, installed=True, updateAvailable=True)]
        data = mod["main"](["list"])
        self.assertEqual(len(data["apps"]), 72)
        self.assertEqual(data["apps"][-1], {
            "id": "discord", "title": "Discord", "category": "Internet",
            "description": "Converse por voz, vídeo e texto com seus amigos.",
            "installed": True, "updateAvailable": True,
        })
        self.assertEqual(self.run_helper.call_args.args[0], [str(self.helper), "status"])
        self.service.assert_not_called()

    def test_never_root_or_other_account(self):
        for ids in ((0, 0, 0), (0, 1000, 0), (1000, 0, 1000), (1000, 1000, 0), (1001, 1001, 1001)):
            with patch.object(os, "getresuid", return_value=ids):
                self.assertEqual(len(mod["main"](["list"])["apps"]), 71)
                for action in ("install", "update", "launch", "progress", "cancel"):
                    self.assertFalse(mod["main"]([action, "discord"])["ok"])
                self.assertTrue(mod["main"](["refresh"])["ok"])
        self.helper.unlink()
        self.assertFalse(mod["main"](["install", "discord"])["ok"])
        self.run_helper.assert_not_called()
        self.assertTrue(all(call.args == ("refresh",) for call in self.service.call_args_list))

    def test_commands_do_not_use_the_privileged_socket(self):
        for action, timeout in (("install", 420), ("update", 420), ("launch", 20), ("cancel", 25)):
            self.run_helper.side_effect = [self.result(ok=True, message="Pronto.")]
            self.assertEqual(mod["main"]([action, "discord"]), {"ok": True, "message": "Pronto."})
            args = self.run_helper.call_args
            self.assertEqual(args.args[0], [str(self.helper), action])
            self.assertEqual(args.kwargs["timeout"], timeout)
            self.assertIs(args.kwargs["stdin"], subprocess.DEVNULL)
            self.assertFalse(args.kwargs.get("shell"))
        self.service.assert_not_called()

    def test_discord_progress_is_validated_locally(self):
        valid = dict(ok=True, id="discord", phase="download", received=1, total=10, cancellable=True)
        self.run_helper.side_effect = [self.result(**valid)]
        self.assertEqual(mod["main"](["progress", "discord"]), valid)
        self.assertEqual(self.run_helper.call_args.kwargs["timeout"], 25)
        for invalid in ({"phase": "wrong"}, {"id": "vlc"}, {"received": True}, {"received": 11},
                        {"phase": "installing"}, {"phase": "idle"}, {"total": -1}, {"cancellable": "true"}):
            self.run_helper.side_effect = [self.result(**dict(valid, **invalid))]
            self.assertFalse(mod["main"](["progress", "discord"])["ok"])
        self.service.assert_not_called()

    def test_refresh_is_independent_and_only_online_if_installed(self):
        self.run_helper.side_effect = [self.result(ok=True, installed=False, updateAvailable=False)]
        self.assertTrue(mod["main"](["refresh"])["ok"])
        self.run_helper.assert_called_once()
        self.assertEqual(self.run_helper.call_args.args[0][-1], "status")
        for regular_ok, discord_ok in ((True, True), (False, True), (True, False), (False, False)):
            self.service.side_effect = [self.service.return_value if regular_ok else Problem("Erro da loja.")]
            self.run_helper.side_effect = [self.result(ok=True, installed=True, updateAvailable=False),
                                           self.result(ok=discord_ok, message="Pronto." if discord_ok else "Erro do Discord.")]
            result = mod["main"](["refresh"])
            self.assertEqual(result["ok"], regular_ok and discord_ok)
            self.assertEqual("Erro da loja." in result["message"], not regular_ok)
            self.assertEqual("Erro do Discord." in result["message"], not discord_ok)
            self.assertEqual(self.run_helper.call_args.args[0], [str(self.helper), "refresh"])
            self.assertEqual(self.run_helper.call_args.kwargs["timeout"], 65)
        self.assertEqual(self.service.call_count, 5)

    def test_helper_failure_keeps_other_apps_visible(self):
        self.run_helper.side_effect = [subprocess.TimeoutExpired("status", 5),
                                       subprocess.CompletedProcess([], 0, stdout=b"not JSON"),
                                       self.result(ok=True, installed="yes", updateAvailable=False)]
        for _ in range(3):
            data = mod["main"](["list"])
            self.assertTrue(data["ok"])
            self.assertEqual(len(data["apps"]), 72)
            self.assertTrue(data["partial"])
            self.assertFalse(data["apps"][-1]["available"])
            self.assertIn("Discord", data["message"])
        self.run_helper.side_effect = [self.result(ok=False, message="Erro do Discord.")]
        self.assertFalse(mod["main"](["refresh"])["ok"])
        self.service.assert_called_once_with("refresh")


if __name__ == "__main__":
    unittest.main()
