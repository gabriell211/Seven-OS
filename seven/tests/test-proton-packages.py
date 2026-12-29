#!/usr/bin/env python3
"""Offline checks for the read-only Steam root, with no client or package installs."""
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch


FILES = Path(__file__).resolve().parents[1] / "package/seven-steam/files"
prepare = runpy.run_path(str(FILES / "seven-steam-prepare"))


class ProtonPackages(unittest.TestCase):
    def test_new_root_preserves_the_existing_game_profile(self):
        launcher = runpy.run_path(str(FILES / "seven-steam"))
        self.assertEqual(prepare["ROOT"], Path("/var/lib/seven-steam/valve-v3"))
        self.assertEqual(launcher["ROOT"], prepare["ROOT"])
        self.assertEqual(launcher["HOME"], Path("/home/seven/.local/share/seven/steam"))

    def test_dependencies_for_both_abis(self):
        packages = set(prepare["PACKAGES"])
        for package in ("bubblewrap", "xdg-desktop-portal", "xdg-desktop-portal-gtk",
                        "vulkan-tools", "libfontconfig1:i386", "libnm0:i386"):
            self.assertIn(package, packages)
        for library in ("libvulkan1", "mesa-vulkan-drivers", "libegl1", "libegl-mesa0",
                        "libgl1-mesa-dri", "libva2", "libva-drm2", "libva-glx2",
                        "libva-x11-2", "va-driver-all", "libpulse0", "libasound2-plugins"):
            for arch in ("amd64", "i386"):
                self.assertIn(f"{library}:{arch}", packages)

    def test_configure_preserves_signed_sources_and_locales(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sources = root / "etc/apt/sources.list.d"
            sources.mkdir(parents=True)
            debian = sources / "debian.sources"
            debian.write_bytes(b"Signed-By: /usr/share/keyrings/debian-archive-keyring.pgp\n")
            valve = sources / "steam-stable.list"
            original = b"deb [signed-by=/usr/share/keyrings/steam.gpg] https://repo.steampowered.com/steam/ stable steam\n"
            valve.write_bytes(original)
            prepare["configure_runtime"](root)
            self.assertEqual(valve.with_suffix(".list.disabled").read_bytes(), original)
            self.assertFalse(valve.exists())
            self.assertEqual(debian.read_bytes(), b"Signed-By: /usr/share/keyrings/debian-archive-keyring.pgp\n")
            self.assertEqual((root / "etc/locale.gen").read_text().splitlines(),
                             ["pt_BR.UTF-8 UTF-8", "en_US.UTF-8 UTF-8"])

    def test_unprivileged_dependency_and_loader_checks(self):
        commands = []
        prepare["verify_runtime"](lambda *args: commands.append(args))
        programs = []
        for command in commands:
            self.assertEqual(command[0], "/usr/bin/setpriv")
            for option in ("--reuid=1000", "--regid=1000", "--clear-groups", "--no-new-privs"):
                self.assertIn(option, command)
            env = command.index("/usr/bin/env")
            self.assertEqual(command[env + 1:env + 4], ("-i", "HOME=/home/seven", "PATH=/usr/bin:/bin"))
            programs.append(command[env + 4:])
        expected = [("/usr/bin/steamdeps", "--dry-run")]
        for loader, triplet in (("/lib/ld-linux.so.2", "i386-linux-gnu"),
                                ("/lib64/ld-linux-x86-64.so.2", "x86_64-linux-gnu")):
            for library in ("libvulkan.so.1", "libGL.so.1", "libpulse.so.0"):
                expected.append((loader, "--list", f"/usr/lib/{triplet}/{library}"))
        self.assertCountEqual(programs, expected)

    def test_failed_dependency_check_never_publishes_or_alters_previous_root(self):
        provision = prepare["provision"]

        def reject(*args):
            raise subprocess.CalledProcessError(1, args)

        def fail_install(root, transfer):
            prepare["verify_runtime"](reject)

        with tempfile.TemporaryDirectory() as tmp:
            state = Path(tmp)
            old = state / "valve-v2"
            old.mkdir()
            (old / "marker").write_bytes(b"previous")
            with patch.dict(provision.__globals__, STATE=state, ROOT=state / "valve-v3",
                            progress=lambda message: None, download=lambda *args: None,
                            unpack=lambda path, root: root.mkdir(), install=fail_install):
                with self.assertRaises(subprocess.CalledProcessError):
                    provision(prepare["Transfer"]())
            self.assertEqual(list(state.iterdir()), [old])
            self.assertEqual((old / "marker").read_bytes(), b"previous")


if __name__ == "__main__":
    unittest.main()
