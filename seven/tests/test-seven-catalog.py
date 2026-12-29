#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Offline tests with synthetic APT output. No network, root daemon or package operations."""
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile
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
    def test_contract_and_categories(self):
        with patch.dict(mod, live=lambda: True, desktop=lambda key: Path("/shortcut"),
                        installed_packages=lambda: {"galculator"}):
            data = mod["main"](["list"])
        self.assertTrue(data["live"] and data["ok"])
        self.assertGreaterEqual(len(data["apps"]), 16)
        self.assertEqual({"Multimídia", "Criação", "Internet", "Jogos", "Produtividade", "Utilitários"},
                         {item["category"] for item in data["apps"]})
        self.assertEqual(["galculator"], [item["id"] for item in data["apps"] if item["installed"]])
        for item in data["apps"]:
            self.assertEqual(set(item), {"id", "title", "category", "description", "installed"})
            self.assertRegex(item["id"], "^[a-z][a-z0-9-]+$")
            self.assertNotIn(item["id"], mod["OTHER_STORES"])

    def test_only_selected_actions_and_ids(self):
        with patch.object(socket, "socket", side_effect=AssertionError("no connection")):
            for args in ([], ["remove", "vlc"], ["install", "foo"], ["install", "--help"],
                         ["launch", "../file"], ["install", "vlc", "extra"], ["install", "gnome-software"]):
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
        rows = ("vlc\tamd64\tinstall ok installed\ngeany\ti386\tinstall ok installed\n"
                "galculator\tamd64\tinstall ok unpacked\nmousepad\tall\thold ok installed\n")
        with patch.dict(mod, command=Mock(return_value=rows)):
            self.assertEqual({"vlc", "mousepad"}, mod["installed_packages"]())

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


if __name__ == "__main__":
    unittest.main()
