# SPDX-License-Identifier: MIT
"""Host tests. No installation helper, block device or systemd command runs."""

from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import io
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from xml.etree import ElementTree

DIRECTORY = Path(__file__).resolve().parents[2] / "package/seven-setup/files/service"
spec = spec_from_loader("installer", SourceFileLoader("installer", str(DIRECTORY / "seven-installer")))
service = module_from_spec(spec)
spec.loader.exec_module(service)
SIZE = 5_368_709_120
DISK = "/dev/nvme0n1"
SEQ = "4711"
CONFIRM = "INSTALL SEVEN TO " + DISK
DIGEST = "ab" * 32
SENDER = ":1.42"


def node(name="nvme0n1", dev="259:0", kind="disk"):
    return {"type": kind, "name": name, "maj:min": dev, "size": 2 * SIZE, "ro": False,
            "log-sec": 512, "serial": "SSD-7", "model": "Model Seven ", "tran": "nvme",
            "mountpoints": [None]}


class TestService(unittest.TestCase):
    def setUp(self):
        self.job = service.Installer()
        self.nodes = [node()]
        self.layout = "apfs"
        self.seq = SEQ
        self.source = "11:0"
        self.cmdline = "quiet seven.live=1"
        self.files = (Path("/seven/seven-os.img"), (1, 123, SIZE, 3, 4), (1, 124, 79, 3, 4), DIGEST)
        self.calls = []

        def command(*args):
            self.calls.append(args)
            if args == (service.HELPER, "--image-size"):
                return str(SIZE)
            if args == (service.HELPER, "--image-layout"):
                return self.layout
            if args[0] == "/usr/bin/findmnt":
                return self.source
            if args[0] == "/usr/bin/lsblk":
                return json.dumps({"blockdevices": self.nodes})
            if args == ("/usr/bin/systemctl", "--no-block", "reboot"):
                return ""
            raise AssertionError(args)

        def device(path):
            for item in self.nodes:
                if path == "/dev/" + item["name"]:
                    ids = map(int, item["maj:min"].split(":"))
                    return SimpleNamespace(st_mode=stat.S_IFBLK, st_rdev=os.makedev(*ids))
            raise AssertionError(path)

        self.query = self.enterContext(patch.object(service, "query", side_effect=command))
        self.media = self.enterContext(patch.object(service, "media", side_effect=lambda: self.files))
        self.enterContext(patch.object(Path, "read_text", autospec=True,
                                      side_effect=lambda p: self.cmdline if str(p) == "/proc/cmdline" else self.seq))
        self.holders = self.enterContext(patch.object(os, "listdir", return_value=[]))
        self.lstat = self.enterContext(patch.object(os, "lstat", side_effect=device))
        self.spawn = self.enterContext(patch.object(subprocess, "Popen"))
        self.process = self.spawn.return_value.__enter__.return_value
        self.process.wait.return_value = 0
        self.updates = self.enterContext(patch.object(service, "progress", return_value=[]))

    def inspect(self):
        return self.job.inspect(SENDER)

    def start(self, path=DISK, seq=SEQ, confirmation=CONFIRM, sender=SENDER):
        return self.job.start(sender, path, seq, confirmation)

    def finished(self):
        for _ in range(200):
            state = self.job.status()
            if state["stage"] in ("failed", "done"):
                return state
            time.sleep(0.01)
        self.fail("the mock worker did not terminate")

    def submit_secret(self, data, complete=True):
        reader, writer = os.pipe()
        try:
            os.write(writer, data)
            if complete:
                os.close(writer)
            return self.job.start(SENDER, DISK, SEQ, CONFIRM, reader)
        finally:
            if not complete:
                os.close(writer)
            os.close(reader)

    @patch.object(service, "protected", return_value=True)
    def test_encryption_required(self, _):
        self.assertEqual(self.inspect()["encryption"], "luks2")
        self.assertEqual(self.start()["stage"], "failed")
        self.layout = "ext4"
        self.assertIn("error", self.inspect())
        self.spawn.assert_not_called()

    def test_ab_requires_uefi_and_protected_media(self):
        self.layout = "erofs"
        with patch.object(service, "ab_install", return_value=True):
            with patch.object(service, "uefi", return_value=False):
                self.assertIn("UEFI", self.inspect()["error"])
            with patch.object(service, "uefi", return_value=True):
                with patch.object(service, "protected", return_value=False):
                    self.assertIn("error", self.inspect())
                with patch.object(service, "protected", return_value=True):
                    for self.layout in ("apfs", "ext4"):
                        self.assertIn("error", self.inspect())
                    self.layout = "erofs"
                    self.assertEqual(self.inspect()["encryption"], "luks2")
                    self.assertEqual(self.start()["stage"], "failed")
                    self.assertEqual(self.inspect()["layout"], "erofs")
                    with patch.object(service, "uefi", return_value=False):
                        self.assertEqual(self.submit_secret(b"abcdef123456")["stage"], "failed")
        with patch.object(service, "ab_install", return_value=False):
            self.assertIn("error", self.inspect())
        self.spawn.assert_not_called()

    @patch.object(service, "ab_install", return_value=True)
    @patch.object(service, "uefi", return_value=True)
    @patch.object(service, "protected", return_value=True)
    def test_ab_secure_start(self, *_):
        self.layout = "erofs"
        self.assertEqual(self.inspect()["layout"], "erofs")
        self.assertEqual(self.submit_secret(b"abcdef123456")["stage"], "verify")
        self.assertEqual(self.finished()["stage"], "done")
        self.assertEqual(self.spawn.call_args.args[0][1], "--progress-encrypted")

    @patch.object(service, "protected", return_value=True)
    def test_invalid_password_channel(self, _):
        for secret in (b"", b"a1", b"0"*12, b"a"*20, b"abc def123456",
                       b"a"*128+b"1", b"abcdef123456\n", b"abcdef123456\x00"):
            self.inspect()
            self.assertEqual(self.submit_secret(secret)["stage"], "failed")
        self.inspect()
        self.assertEqual(self.submit_secret(b"abcdef123456", False)["stage"], "failed")
        with open(os.devnull, "rb") as f:
            self.inspect()
            self.assertEqual(self.job.start(SENDER, DISK, SEQ, CONFIRM, f.fileno())["stage"], "failed")
        self.spawn.assert_not_called()

    @patch.object(service, "protected", return_value=True)
    def test_secret_fd_is_sealed_and_closed(self, _):
        for secret in (b"abcdef123456", b"a"*127+b"1"):
            with self.subTest(length=len(secret)):
                self.inspect()
                inspected = []
                def check(process):
                    args, kwargs = self.spawn.call_args
                    fd, = kwargs["pass_fds"]
                    self.assertEqual(args[0], [service.HELPER, "--progress-encrypted", DISK, SEQ, str(fd)])
                    self.assertNotIn(secret.decode(), str(kwargs["env"]))
                    with self.assertRaises(PermissionError):
                        os.write(fd, b"x")
                    self.assertEqual(os.pread(fd, 129, 0), secret)
                    inspected.append(fd)
                    return []
                self.updates.side_effect = check
                self.assertEqual(self.submit_secret(secret)["stage"], "verify")
                self.assertEqual(self.finished()["stage"], "done")
                self.assertEqual(len(inspected), 1)
                with self.assertRaises(OSError):
                    os.fstat(inspected[0])

    def test_live_only(self):
        for self.cmdline in ("", "notseven.live=1", "seven.live=10", "seven.live=1 seven.recovery=1"):
            self.assertIn("error", self.inspect())
        self.query.assert_not_called()
        self.spawn.assert_not_called()

    def test_whole_disk_whitelist_and_json(self):
        self.nodes.extend([node("sda", "8:0"), node("vda", "253:0"), node("mmcblk0", "179:0")])
        self.nodes[0]["mountpoints"] = []
        self.nodes.extend(node(name) for name in ("loop0", "ram1", "sr0", "mmcblk0boot0", "zram1",
                                                 "sda1", "nvme0n1p1", "sda;reboot", "../sda", "dm-0"))
        self.nodes.append(node("sdb", "8:16", "part"))
        for self.layout in ("apfs", "ext4"):
            result = json.loads(json.dumps(self.inspect()))
            self.assertEqual(result["size"], SIZE)
            self.assertEqual(result["layout"], self.layout)
            self.assertEqual([d["path"] for d in result["disks"]],
                             [DISK, "/dev/sda", "/dev/vda", "/dev/mmcblk0"])
            self.assertEqual(result["disks"][0], {"path": DISK, "model": "Model Seven", "size": 2 * SIZE,
                                                  "serial": "SSD-7", "seq": SEQ, "transport": "nvme", "reason": ""})
        self.nodes.append(node())
        self.assertIn("error", self.inspect())

    def test_unsafe_disks_rejected(self):
        partition = node("nvme0n1p1", "259:1", "part")
        self.source = "259:1"
        for change in ({"size": SIZE - 1}, {"log-sec": "4096"}, {"ro": True},
                       {"mountpoints": ["/home"]}, {"mountpoints": None},
                       {"children": [partition]}, {"children": [node("dm-0", "254:0", "crypt")]},
                       {"children": [dict(partition, **{"maj:min": "259:2"}, mountpoints=["[SWAP]"])]}):
            with self.subTest(change=change):
                self.nodes = [dict(node(), **change)]
                self.assertTrue(self.inspect()["disks"][0]["reason"])
                self.assertEqual(self.start()["stage"], "failed")
        self.nodes = [node()]
        self.source = "259:0"
        self.assertIn("mídia", self.inspect()["disks"][0]["reason"])
        self.source = "11:0"
        self.holders.return_value = ["md127"]
        self.assertTrue(self.inspect()["disks"][0]["reason"])
        self.holders.side_effect = OSError()
        self.assertTrue(self.inspect()["disks"][0]["reason"])
        self.spawn.assert_not_called()

    def test_identity_and_metadata_fail_closed(self):
        for self.seq in ("", "0", "0001", "-52", "2;echo"):
            self.assertTrue(self.inspect()["disks"][0]["reason"])
        self.seq = SEQ
        self.lstat.side_effect = None
        for mode, number in ((stat.S_IFLNK, 259), (stat.S_IFREG, 259), (stat.S_IFBLK, 8)):
            self.lstat.return_value = SimpleNamespace(st_mode=mode, st_rdev=os.makedev(number, 0))
            self.assertTrue(self.inspect()["disks"][0]["reason"])
        self.layout = "unknown"
        self.assertIn("error", self.inspect())
        self.layout = "ext4"
        self.source = "bad"
        self.assertIn("error", self.inspect())
        self.query.side_effect = subprocess.TimeoutExpired("test", 1)
        self.assertIn("error", self.inspect())
        self.spawn.assert_not_called()

    def test_confirmation_is_exact_and_bound_to_sender(self):
        self.assertEqual(self.start()["stage"], "failed")
        for args in ({"path": "/dev/sda"}, {"seq": "4712"}, {"confirmation": CONFIRM + "\n"},
                     {"confirmation": "APAGAR"}, {"confirmation": CONFIRM.lower()}, {"sender": ":1.77"}):
            self.inspect()
            self.assertEqual(self.start(**args)["stage"], "failed")
        self.spawn.assert_not_called()

    def test_recheck_disk_and_live_media(self):
        for change in ({"serial": "replacement"}, {"mountpoints": ["/media"]}, {"size": SIZE - 1}):
            self.nodes = [node()]
            self.inspect()
            self.nodes[0].update(change)
            self.assertEqual(self.start()["stage"], "failed")
        self.nodes = [node()]
        for key, updated in (("seq", "4712"), ("layout", "ext4"), ("cmdline", "seven.live=0"),
                             ("files", (self.files[0], (1, 999, SIZE, 3, 4), self.files[2], DIGEST)),
                             ("files", (*self.files[:2], (1, 124, 79, 3, 5), DIGEST)),
                             ("files", (*self.files[:3], "cd" * 32))):
            initial = getattr(self, key)
            self.inspect()
            setattr(self, key, updated)
            self.assertEqual(self.start()["stage"], "failed")
            setattr(self, key, initial)
        self.media.side_effect = [self.files, None]
        self.assertIn("error", self.inspect())
        self.spawn.assert_not_called()

    def test_background_write_reconnect_and_reboot(self):
        entered = threading.Event()
        resume = threading.Event()

        def updates(_process):
            yield from ("verify", "write", 2345, 14, "done")
            entered.set()
            resume.wait(2)
            yield from ("partition", "resize", "sync", "done")

        self.updates.side_effect = updates
        self.assertEqual(self.job.status()["stage"], "idle")
        self.assertIn("error", self.job.reboot())
        self.inspect()
        self.assertEqual(self.start()["stage"], "verify")
        self.assertTrue(entered.wait(2))
        self.assertEqual(self.job.status(), service.status("write", DISK, SIZE, 2345))
        self.assertEqual(self.start()["stage"], "failed")
        self.assertIn("error", self.job.inspect(":2.3"))
        self.assertIn("error", self.job.reboot())
        self.assertEqual(self.job.status()["stage"], "write")
        resume.set()
        self.assertEqual(self.finished(), service.status("done", DISK, SIZE, SIZE))
        self.spawn.assert_called_once_with([service.HELPER, "--progress", DISK, SEQ],
                                           env=dict(service.ENV, SEVEN_EXPECTED_SHA256=DIGEST), stdin=subprocess.PIPE,
                                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.process.stdin.write.assert_called_once_with((CONFIRM + "\n").encode("ascii"))
        self.process.stdin.close.assert_called_once_with()
        self.assertEqual(service.ENV["LC_ALL"], "C")
        self.assertFalse(any(command[0].endswith("systemctl") for command in self.calls))
        self.assertEqual(self.job.reboot(), {"stage": "done"})
        self.assertEqual(self.calls[-1], ("/usr/bin/systemctl", "--no-block", "reboot"))
        self.query.side_effect = OSError()
        self.assertIn("error", self.job.reboot())

    def test_never_finish_on_progress_marker_or_spawn_failure(self):
        self.inspect()
        self.updates.return_value = ["write", SIZE * 2, "done"]
        self.process.wait.return_value = 2
        self.start()
        result = self.finished()
        self.assertEqual(result["stage"], "failed")
        self.assertEqual(result["written"], SIZE)
        self.assertTrue(result["error"])
        self.assertIn("error", self.job.reboot())
        self.inspect()
        self.spawn.side_effect = FileNotFoundError()
        self.start()
        self.assertEqual(self.finished()["stage"], "failed")
        self.assertIn("error", self.job.reboot())


class TestProtocol(unittest.TestCase):
    def test_manifest_is_bound_to_image(self):
        image = service.IMAGES[0]
        with patch.object(Path, "is_file", return_value=True), patch.object(Path, "resolve", return_value=image), \
                patch.object(service, "fingerprint", return_value=(1, 123, SIZE, 3, 4)), \
                patch.object(Path, "open") as mock_open:
            mock_open.return_value = io.BytesIO((DIGEST + "  seven-os.img\n").encode())
            self.assertEqual(service.media()[3], DIGEST)
            for line in ("bad  seven-os.img\n", DIGEST + "  other.img\n", DIGEST.upper() + "  seven-os.img\n"):
                mock_open.return_value = io.BytesIO(line.encode())
                with self.assertRaises(service.Rejected):
                    service.media()

    def test_progress_with_carriage_returns_and_mixed_diagnostics(self):
        # A harmless child emits both streams. No shell or installer is involved.
        code = r"""
import os
os.write(1, b'SEVEN_PROGRESS verify\nSEVEN_PRO')
os.write(2, b'other output\nSEVEN_PROGRESS done\n\r400 bytes (400 B) copied\r55')
os.write(2, b'0 bytes copied\n700 bytes copied')
os.write(1, b'GRESS write\nSEVEN_PROGRESS partition\n')
"""
        with subprocess.Popen([sys.executable, "-I", "-c", code], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE) as process:
            updates = list(service.progress(process))
            self.assertEqual(process.wait(), 0)
        self.assertEqual([v for v in updates if isinstance(v, int)], [400, 550, 700])
        self.assertEqual([v for v in updates if isinstance(v, str)], ["verify", "write", "partition"])

    def test_policy_and_unit(self):
        policies = ElementTree.parse(DIRECTORY / "org.seven.Installer.conf")
        granted = {a.attrib["user"] for a in policies.findall("policy[@user]")
                   if a.find("allow[@send_destination='org.seven.Installer']") is not None}
        self.assertEqual(granted, {"root", "seven"})
        self.assertIsNotNone(policies.find("policy[@context='default']/deny[@send_destination='org.seven.Installer']"))
        self.assertIsNone(policies.find("policy[@user='seven']/allow[@own]"))
        unit = (DIRECTORY / "seven-installer.service").read_text()
        self.assertIn("ConditionKernelCommandLine=seven.live=1", unit)
        self.assertIn("BusName=" + service.NAME, unit)


if __name__ == "__main__":
    unittest.main()
