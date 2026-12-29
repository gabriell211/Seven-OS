"""Headless command integration. Only the external programs are fixtures."""
import os
from pathlib import Path
import subprocess
import sys

from fixture import apk

root = Path(sys.argv[1]).resolve()
program = root / "build/seven-android"
log = root / "calls"
os.chdir(root)
if os.geteuid() == 0:  # CI builds in a container. Run the tests as an ordinary account.
    (root / "build").chmod(0o711)
    program.chmod(0o755)
    (root / "waydroid").chmod(0o755)
    os.chown(root, 65534, 65534)
    os.setgroups([])
    os.setgid(65534)
    os.setuid(65534)

os.environ.update(HOME=str(root), XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                  DEVICE_LOG=str(log), QT_QPA_PLATFORM="invalid", DISPLAY="", WAYLAND_DISPLAY="",
                  DBUS_SESSION_BUS_ADDRESS=f"unix:path={root}/no-session-bus",
                  DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={root}/no-system-bus")
log.touch()
guard = root / "seven-scan"
guard.write_text("""#!/bin/sh
set -eu
test "$1" = --check && test -f "$2" || exit 2
echo "$DEVICE_TEST scan" >> "$DEVICE_LOG"
exit "$SCAN_RESULT"
""")
guard.chmod(0o700)
prepare = root / "prepare"
prepare.write_text("""#!/bin/sh
set -eu
echo "$DEVICE_TEST prepare" >> "$DEVICE_LOG"
mkdir -p state/rootfs images
touch state/waydroid.cfg images/system.img images/vendor.img
echo seven-android-1 > state/.seven-ready
""")
prepare.chmod(0o700)


def run(scenario, *args, ok=True, scan=0):
    start = log.stat().st_size
    env = dict(os.environ, DEVICE_TEST=scenario, SCAN_RESULT=str(scan))
    p = subprocess.run([program, *args], stdin=subprocess.DEVNULL, capture_output=True,
                       timeout=12, env=env, text=True)
    calls = log.read_bytes()[start:].decode()
    assert p.returncode == (0 if ok else 1) and not p.stdout, (scenario, p, calls)
    assert ok or p.stderr.strip(), scenario
    assert "invalid" not in calls and "QML" not in p.stderr
    assert not list(root.rglob("install-*")), scenario
    return calls, p.stderr


notes = "org.example.notes"
services = "com.google.android.gms"
assert run("noop") == ("", "")
assert not (root / "data").exists()
assert not run("invalid", "--launch", "../bad", ok=False)[0]
assert not run("absent", "--launch", notes, ok=False)[0]
file = apk(root / "Meu arquivo.apk")
arm = apk(root / "arm.apk", abis=["arm64-v8a"])
for status in (1, 2, 17):
    calls, error = run("refused", file, ok=False, scan=status)
    assert calls == "refused scan\n" and "Seven Guard" in error
guard.rename(root / "unavailable")
assert "Seven Guard" in run("unavailable", file, ok=False)[1]
(root / "unavailable").rename(guard)
file.chmod(0o666)
assert not run("permissions", file, ok=False)[0]
file.chmod(0o644)
link = root / "alias.apk"
link.symlink_to(file)
assert not run("symlink", link, ok=False)[0]
for bad in (arm, apk(root / "new.apk", minimum=34), apk(root / "bad.apk", code=None),
            apk(root / "unknown.apk", abis=["mips"])):
    assert run("blocked", bad, ok=False)[0] == "blocked scan\n"
assert not (root / "state").exists()
calls, notice = run("fresh", file)
assert "download" in notice and calls.index(" scan") < calls.index(" prepare") < calls.index(" app install")
assert calls.index(" app install") < calls.index(" app list") < calls.rindex(" app version") < calls.index(" app launch")
menu = root / "config/seven/android-apps.ini"
assert notes in menu.read_text()
# A shortcut needs both the prior Guard approval and the live PackageManager identity.
file.unlink()
calls, _ = run("fresh", "--launch", notes)
assert " app install" not in calls and " app version" in calls and " app launch" in calls
assert " app launch" not in run("changed", "--launch", notes, ok=False)[0]
assert not run("changed", "--launch", notes, ok=False)[0]
assert notes not in menu.read_text()
for scenario in ("rejected", "storage", "wrong", "stale", "other"):
    calls, error = run(scenario, apk(file), ok=False)
    assert " app install" in calls and " app launch" not in calls
    assert ("espaço" in error.lower()) == (scenario == "storage")
    assert "memória" not in error.lower()
assert " app install" not in run("nobridge", arm, ok=False)[0]
calls, _ = run("arm64", arm)
assert calls.index("native.bridge") < calls.index(" app install") < calls.index(" app launch")
assert " app launch" not in run("nobridge", "--launch", notes, ok=False)[0]
calls, _ = run("mixed", apk(file, abis=["x86_64", "arm64-v8a"]))
assert "native.bridge" not in calls and " app launch" in calls
assert " app install" not in run("mixed", file)[0]
assert " app launch" not in run("mixed", file, scan=2, ok=False)[0]
calls, diagnostic = run("services", apk(file, package=services))
assert " app install" in calls and "app version com.google.android.gsf" in calls
assert " app launch" not in calls and "Falta o Google Services Framework" in diagnostic
assert services not in menu.read_text() and not run("services", "--launch", services, ok=False)[0]
print("Headless APK dispatch, mandatory Guard scan, Android confirmation, ABI support and verified shortcuts passed.")
