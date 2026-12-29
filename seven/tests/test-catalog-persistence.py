#!/usr/bin/python3
"""Offline A/B store fixtures. No root, mounts, package operations or network."""
import hashlib
import os
from pathlib import Path
import runpy
import stat
import tempfile
import threading
import unittest
from unittest.mock import Mock, patch

CATALOG = Path(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-catalog"
store = runpy.run_path(str(CATALOG))["main"].__globals__
Problem = store["Problem"]
KEY = "galculator"
DATA = b"synthetic signed package"
HASH = hashlib.sha256(DATA).hexdigest()
ARCHIVE = "galculator_1%3a2.1-3_amd64.deb"
SIM = """Inst galculator (1:2.1-3 Debian:13/stable [amd64])
Conf galculator (1:2.1-3 Debian:13/stable [amd64])
"""
INDEX = f"""Package: galculator
Version: 1:2.1-3
Architecture: amd64
Filename: pool/main/g/galculator/synthetic.deb
Size: {len(DATA)}
Installed-Size: 1
SHA256: {HASH}
"""
CONTENTS = "-rwxr-xr-x root/root 1024 2026-01-01 15:00 ./usr/bin/galculator\n"


class Restore(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.volume = root / "apps"
        self.volume.mkdir()
        self.volume.chmod(0o755)
        self.mounts = root / "mounts"
        self.line = f"/dev/dm-0 {self.volume} btrfs rw,nosuid,nodev,subvolid=257,subvol=/@apps 0 0\n"
        self.mounts.write_text(self.line)
        self.mapper = Mock()
        self.mapper.stat.return_value.st_mode = stat.S_IFBLK
        self.mapper.samefile.return_value = True
        self.cache = root / "cache"
        (self.cache / "archives").mkdir(parents=True)
        (self.cache / "lists").mkdir()
        self.archive = self.cache / "archives" / ARCHIVE
        self.private = self.volume / ".seven-store"
        self.blob = self.private / (HASH + ".deb")
        self.marker = self.private / ("app-" + KEY)
        self.real_lstat = Path.lstat
        self.owner = self.group = 0
        self.inode = 256
        self.calls, self.network = [], []
        self.installed = {}
        self.offline = False
        self.payload = DATA
        self.listing = CONTENTS
        self.sim = SIM
        self.stop = threading.Event()
        for suite, repo in store["SUITES"].items():
            path = self.cache / "lists" / f"deb.debian.org_{repo}_dists_{suite}_InRelease"
            path.write_text(f"Origin: Debian\nCodename: {suite}\nValid-Until: Wed, 03 Jan 2040 19:00:00 UTC\n")
        # Emulate only the owner and Btrfs root inode of our own fixtures.
        def attributes(path):
            actual = self.real_lstat(path)
            fields = list(actual)
            if path == self.volume:
                fields[stat.ST_INO] = self.inode
            fields[stat.ST_UID], fields[stat.ST_GID] = self.owner, self.group
            return os.stat_result(fields)
        self.enterContext(patch.object(Path, "lstat", autospec=True, side_effect=attributes))
        self.space = self.enterContext(patch.object(os, "statvfs"))
        self.space.return_value.f_bavail = 4 * 1024**2
        self.space.return_value.f_frsize = 1024
        self.enterContext(patch.dict(store, APPS_VOLUME=self.volume, MOUNTS=self.mounts,
                                     MAPPER=self.mapper, CACHE=self.cache, RUN=root,
                                     live=lambda: False, installed_packages=lambda: dict(self.installed),
                                     prepare=Mock(), check_space=Mock(), dpkg_revision=lambda: 1,
                                     command=self.command, desktop=lambda _: Path("/installed"),
                                     ACTIVE=store["Transfer"](), CONTEXT=threading.local()))

    def command(self, argv, timeout):
        self.calls.append(argv)
        self.assertNotIn(str(self.volume), " ".join(argv))
        if argv[0] == "/usr/bin/dpkg":
            self.assertEqual(argv[1], "--audit")
            return ""
        if argv[0] == "/usr/bin/apt-cache":
            self.assertIn("show", argv)
            return INDEX
        if argv[0] == "/usr/bin/dpkg-deb":
            self.assertEqual(argv, ["/usr/bin/dpkg-deb", "--contents", str(self.archive)])
            self.assertEqual(self.archive.read_bytes(), DATA)
            return self.listing
        self.assertEqual(argv[0], "/usr/bin/apt-get")
        self.assertIn("APT::Update::Error-Mode=any", argv)
        self.assertIn("APT::Get::AllowUnauthenticated=false", argv)
        if argv[-1] == "update":
            if self.offline:
                raise Problem("offline")
            return ""
        self.assertIn("--no-upgrade", argv)
        self.assertIn("--no-remove", argv)
        self.assertEqual(argv[-1], KEY)
        if "--simulate" in argv:
            return self.sim
        if "--download-only" in argv:
            if not self.archive.exists():
                self.archive.write_bytes(self.payload)
                self.network.append(self.payload)
            return ""
        self.assertIn("--no-download", argv)
        self.assertEqual(self.archive.read_bytes(), DATA)
        self.installed[KEY] = "1:2.1-3"
        return ""

    def seed(self):
        folder = store["personal_store"]()
        self.assertEqual(folder, self.private)
        store["remember"](folder, KEY)
        self.assertTrue(store["remembered"](folder, KEY))

    def restore(self):
        return store["safe_call"](store["restore_apps"], self.stop)

    def test_fresh_install_then_boot_reuses_only_a_verified_copy(self):
        self.assertTrue(store["install"](KEY)["ok"])
        self.assertEqual(self.network, [DATA])
        self.assertEqual(self.blob.read_bytes(), DATA)
        self.assertEqual(self.marker.read_text(), KEY + "\n")
        self.assertEqual(stat.S_IMODE(self.private.stat().st_mode), 0o700)
        self.assertEqual(stat.S_IMODE(self.blob.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(self.marker.stat().st_mode), 0o600)
        self.installed.clear()
        self.archive.unlink()
        self.calls.clear()
        inode = self.blob.stat().st_ino
        self.restore()
        self.assertEqual(self.calls[0][-1], "update")
        self.assertEqual(self.network, [DATA])
        self.assertIn(KEY, self.installed)
        self.assertNotEqual(self.archive.stat().st_ino, self.blob.stat().st_ino)
        self.assertEqual(self.blob.stat().st_ino, inode)
        self.calls.clear()
        self.restore()
        self.assertEqual(self.calls, [])

    def test_unavailable_network_keeps_marker_for_later(self):
        self.seed()
        self.blob.write_bytes(DATA)
        self.blob.chmod(0o600)
        self.offline = True
        self.assertFalse(self.restore()["ok"])
        self.assertTrue(self.marker.exists())
        self.assertFalse(self.archive.exists())
        self.assertFalse(self.installed)
        self.offline = False
        self.restore()
        self.assertIn(KEY, self.installed)
        self.assertFalse(self.network)

    def test_expired_or_missing_indices_never_authorize_cache(self):
        self.seed()
        path = next((self.cache / "lists").glob("*security*InRelease"))
        path.write_text("Origin: Debian\nCodename: trixie-security\nValid-Until: Wed, 01 Jan 2003 00:00:00 UTC\n")
        self.assertFalse(self.restore()["ok"])
        path.unlink()
        self.assertFalse(self.restore()["ok"])
        self.assertFalse(self.installed)
        self.assertFalse(self.network)

    def test_same_size_tampering_redownloads(self):
        self.seed()
        self.blob.write_bytes(b"x" * len(DATA))
        self.blob.chmod(0o600)
        self.restore()
        self.assertEqual(self.network, [DATA])
        self.assertIn(KEY, self.installed)
        self.assertEqual(self.blob.read_bytes(), DATA)

    def test_index_must_identify_one_artifact(self):
        conflict = INDEX + "\n" + INDEX.replace(HASH, "a" * 64)
        with self.assertRaises(Problem):
            store["sizes"]({KEY: "1:2.1-3"}, conflict, {}, {})

    def test_low_disk_keeps_intent_without_saving_debs(self):
        self.space.return_value.f_bavail = 512 * 1024
        self.assertTrue(store["install"](KEY)["ok"])
        self.assertTrue(self.marker.exists())
        self.assertFalse(self.blob.exists())
        self.space.return_value.f_bavail = 4 * 1024**2
        with self.blob.open("wb") as sparse:
            sparse.truncate(2048 * 1024**2)
        self.assertEqual(store["cache_budget"](self.private), 0)

    def test_bad_download_never_reaches_dpkg(self):
        self.seed()
        self.payload = b"y" * len(DATA)
        self.restore()
        self.assertFalse(self.installed)
        self.assertFalse(self.blob.exists())
        self.assertFalse(any(c[0].endswith("dpkg-deb") or "--no-download" in c for c in self.calls))

    def test_reject_mount_substitution(self):
        for bad in (self.line.replace("btrfs", "ext4"), self.line.replace("/@apps", "/@home"),
                    self.line.replace("nosuid,", ""), self.line.replace("rw,", "ro,"),
                    self.line.replace("/dev/dm-0", "/dev/sda"), self.line * 2,
                    self.line + self.line.replace(str(self.volume), str(self.private)), ""):
            self.mounts.write_text(bad)
            self.assertIsNone(store["personal_store"]())
        self.mounts.write_text(self.line)
        self.mapper.samefile.return_value = False
        self.assertIsNone(store["personal_store"]())
        self.mapper.samefile.return_value = True
        with patch.dict(store, live=lambda: True):
            self.assertIsNone(store["personal_store"]())
        self.inode = 999
        self.assertIsNone(store["personal_store"]())
        self.inode = 256
        self.owner = 1000
        self.assertIsNone(store["personal_store"]())
        self.owner = 0
        self.volume.chmod(0o777)
        self.assertIsNone(store["personal_store"]())
        self.assertFalse(self.private.exists())

    def test_no_symlink_or_hardlink_following(self):
        self.private.symlink_to(self.cache)
        self.assertIsNone(store["personal_store"]())
        self.private.unlink()
        self.seed()
        self.private.chmod(0o755)
        self.assertIsNone(store["personal_store"]())
        self.private.chmod(0o700)
        outside = self.cache / "elsewhere"
        outside.write_bytes(b"unrelated data")
        self.blob.symlink_to(outside)
        self.restore()
        self.assertEqual(self.network, [DATA])
        self.assertEqual(outside.read_bytes(), b"unrelated data")
        self.assertFalse(self.blob.is_symlink())
        os.link(self.marker, self.private / "alias")
        self.assertFalse(store["remembered"](self.private, KEY))
        self.marker.unlink()
        self.marker.symlink_to(self.private / "alias")
        self.assertFalse(store["remembered"](self.private, KEY))

    def test_only_closed_set_of_catalog_ids(self):
        self.seed()
        self.assertLessEqual(store["RESTORABLE"], set(store["APPS"]))
        for key in ("docker.io", "postgresql", "redis-server", "podman", "teamviewer",
                    "anydesk", "code", "nodejs", "unknown", "https://invalid", "../../etc/apt"):
            self.assertNotIn(key, store["RESTORABLE"])
            self.assertFalse(store["remembered"](self.private, key))
        self.marker.write_text("galculator; reboot\n")
        self.restore()
        self.assertFalse(self.calls)
        self.assertFalse(self.installed)

    def test_no_implicit_upgrades_or_service_installation(self):
        self.seed()
        self.sim = SIM + "Inst libc6 [2.40] (2.41 Debian [amd64])\n"
        self.restore()
        self.assertFalse(self.network)
        self.sim = SIM
        for listing in ("./usr/lib/systemd/system/daemon.service", "./etc/init.d/service",
                        "./lib/udev/rules.d/device.rules", "./etc/cron.d/timer"):
            self.listing = CONTENTS + "-rw-r--r-- root/root 1 2026-01-01 15:00 " + listing
            self.restore()
            self.assertFalse(self.installed)
        self.listing = CONTENTS.replace("-rwxr-xr-x", "-rwsr-xr-x")
        self.restore()
        self.assertFalse(self.installed)
        self.assertFalse(any("--no-download" in c for c in self.calls))

    def test_idle_worker_defers_to_install_and_shutdown(self):
        jobs = store["Jobs"]()
        jobs.idle(self.stop)
        self.assertIsNone(jobs.worker)
        jobs.restore_at = 0
        existing = jobs.worker = Mock()
        existing.is_alive.return_value = True
        jobs.idle(self.stop)
        self.assertIs(jobs.worker, existing)
        self.seed()
        self.stop.set()
        existing.is_alive.return_value = False
        jobs.idle(self.stop)
        jobs.worker.join(2)
        self.assertFalse(jobs.worker.is_alive())
        self.assertFalse(self.calls)


if __name__ == "__main__":
    unittest.main()
