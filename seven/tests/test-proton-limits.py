#!/usr/bin/env python3
"""Offline tests for the Seven Steam launcher. Never start Steam or write sysctls."""

from pathlib import Path
import resource
import subprocess
import tempfile
import unittest


SEVEN = Path(__file__).resolve().parents[1]
PACKAGE = SEVEN / "package/seven-steam"
SESSION = (PACKAGE / "files/seven-steam-session").read_text()
LAUNCH = SESSION[SESSION.index("steam_nofile() {"):]
CLIENT = "exec /usr/bin/steam -language brazilian"


class ProtonLimits(unittest.TestCase):
    def run_launch(self, setup, probe, **kwargs):
        self.assertEqual(LAUNCH.count(CLIENT), 1)
        body = LAUNCH.replace(CLIENT, "exec /bin/sh -ec '" + probe + "'")
        self.assertNotIn("/usr/bin/steam", body)
        return subprocess.run(["/bin/sh", "-ec", setup + "\n" + body],
                              capture_output=True, text=True, timeout=5, **kwargs)

    def test_child_only_and_real_kernel_ceiling(self):
        before = resource.getrlimit(resource.RLIMIT_NOFILE)
        ceiling = 4096 if before[1] == resource.RLIM_INFINITY else min(4096, before[1])
        if ceiling <= 64:
            self.skipTest("Insufficient test descriptor budget")
        # Change limits only in a disposable child, never in the test runner.
        def lower():
            resource.setrlimit(resource.RLIMIT_NOFILE, (64, ceiling))
        result = self.run_launch("trap 'echo parent $(ulimit -Sn) $(ulimit -Hn)' EXIT",
                                 "echo client $(ulimit -Sn) $(ulimit -Hn)", preexec_fn=lower)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(),
                         [f"client {ceiling} {ceiling}", f"parent 64 {ceiling}"])
        self.assertEqual(resource.getrlimit(resource.RLIMIT_NOFILE), before)

    def test_inherited_limits(self):
        mock = r"""
ulimit() {
    case "$*" in
        -Sn) echo "$SOFT" ;;
        -Hn) echo "$HARD" ;;
        "-Sn "*) echo "set $2"; export SOFT=$2 ;;
        *) exit 90 ;;
    esac
}
"""
        for soft, hard, target in (
                (1024, 524288, 524288), (1024, 1048576, 524288),
                (1024, 16384, 16384), (1024, "unlimited", 524288),
                (65536, 65536, None), (786432, 1048576, None),
                ("unlimited", "unlimited", None), (1024, "unknown", None)):
            with self.subTest(soft=soft, hard=hard):
                result = self.run_launch(mock, 'echo client "$SOFT" "$HARD"',
                                         env={"SOFT": str(soft), "HARD": str(hard)})
                self.assertEqual(result.returncode, 0, result.stderr)
                expected = [] if target is None else [f"set {target}"]
                self.assertEqual(result.stdout.splitlines(),
                                 [*expected, f"client {target or soft} {hard}"])

    def test_failed_limit_calls_do_not_block_client_or_hide_exit_code(self):
        for mock in ("ulimit() { return 1; }",
                     'ulimit() { case "$*" in -Sn) echo 512 ;; -Hn) echo 8192 ;; *) return 1 ;; esac; }'):
            with self.subTest(mock=mock):
                result = self.run_launch(mock, "echo started; exit 17")
                self.assertEqual(result.stdout, "started\n")
                self.assertEqual(result.returncode, 17)

    def test_sysctl_and_guest_check(self):
        filename = "60-seven-games.conf"
        path = f"/usr/lib/sysctl.d/{filename}"
        config = (PACKAGE / "files" / filename).read_text()
        settings = [line.strip() for line in config.splitlines()
                    if line.strip() and not line.startswith("#")]
        self.assertEqual(settings, ["vm.max_map_count = 1048576"])
        self.assertIn(f"-m 0644 $(@D)/{filename} $(TARGET_DIR){path}",
                      (PACKAGE / "seven-steam.mk").read_text())
        smoke = (SEVEN / "tests/guest-smoke.sh").read_text()
        start = smoke.index(f"if [ -f {path} ]; then")
        check = smoke[start:smoke.index("\nfi\n", start) + 3]
        with tempfile.TemporaryDirectory() as tmp:
            conf = Path(tmp) / filename
            value = Path(tmp) / "value"
            check = check.replace(path, '"$1"').replace("/proc/sys/vm/max_map_count", '"$2"')
            for mode in ("live", "disk"):
                for count in (None, 65530, 1048576, 2097152):
                    with self.subTest(mode=mode, count=count):
                        if count is None:
                            conf.unlink(missing_ok=True)
                        else:
                            conf.write_text(config)
                            value.write_text(str(count) + "\n")
                        result = subprocess.run(["/bin/sh", "-ec", check, "test", conf, value],
                                                env={"mode": mode}, capture_output=True,
                                                text=True, timeout=5)
                        self.assertEqual(result.returncode == 0, count != 65530)
                        marker = (f"SEVEN_PROTON_MAPS_OK {mode} {count}\n"
                                  if count and count >= 1048576 else "")
                        self.assertEqual(result.stdout, marker)


if __name__ == "__main__":
    unittest.main()
