#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Offline scanner integration tests. Use only temporary files, a mock Wine and an inert APK."""
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PACKAGE = HERE.parents[1] / "package"
SCANNER = '"/usr/bin/seven-scan"'


def stage(folder):
    scanner = folder / "seven-scan"
    scanner.write_text("""#!/bin/sh
set -eu
[ "$#" -eq 2 ] && [ "$1" = --check ] && [ -f "$2" ] || exit 9
printf '%s\\n' "$2" > "$HOME/called"
case "$(cat "$HOME/verdict")" in
    0) exit 0 ;;
    1) mv -- "$2" "$HOME/quarantine"; exit 1 ;;
    2) exit 2 ;;
    slow) exec sleep 8 ;;
    changed) echo changed >> "$2"; exit 0 ;;
    *) exit 9 ;;
esac
""")
    scanner.chmod(0o700)
    for source in ["android/files/src/Phone.cpp", "browser/files/src/download.cpp",
                   "mail/files/seven-mail", "win/files/seven-winexec"]:
        src = PACKAGE / ("seven-" + source)
        path = folder / src.name
        replacement = '"' + str(scanner).replace('\\', '\\\\').replace('"', '\\"') + '"'
        if path.name == "seven-winexec":
            replacement = shlex.quote(str(scanner))
        text = src.read_text()
        assert SCANNER in text
        path.write_text(text.replace(SCANNER, replacement))


def native(folder):
    subprocess.run([sys.executable, HERE.parent / "android-ui/fixture.py", "Test.apk", "Arm.apk", "Future.apk"],
                   check=True)
    subprocess.run(["cmake", "-S", HERE, "-B", "build", "-DSTAGE=" + str(folder)], check=True)
    subprocess.run(["cmake", "--build", "build", "--parallel", "2"], check=True)
    subprocess.run(["build/check-apps"], check=True)


def mail(folder):
    module = runpy.run_path(str(folder / "seven-mail"))
    save = module["MailWindow"].save_checked_attachment
    target = folder / "Letter attachment.txt"
    for verdict, accept in [("0", False), ("1", False), ("2", False), ("2", True), ("absent", False)]:
        Path("verdict").write_text(verdict)
        target.unlink(missing_ok=True)
        notes = []

        def task(operation, done, progress, finish_on_close=False):
            assert finish_on_close
            try:
                done(operation())
            except module["MailError"] as error:
                notes.append((str(error), True))

        window = SimpleNamespace(window=None, task=task, note=lambda *args: notes.append(args))
        if verdict == "absent":
            Path("seven-scan").rename("disabled")
        with patch.dict(save.__globals__, confirm=lambda *args: accept):
            save(window, target, "../../attachment.txt", b"Hello")
        if verdict == "absent":
            Path("disabled").rename("seven-scan")
        if verdict in ("0", "absent") or accept:
            assert target.read_bytes() == b"Hello" and target.stat().st_mode & 0o777 == 0o600
            assert notes[-1][1] == (verdict == "2")
        else:
            assert not target.exists()
        if verdict == "1":
            assert "bloqueou" in notes[-1][0] and Path("quarantine").read_bytes() == b"Hello"
        assert not list(folder.glob(".seven-mail-*"))
    print("Mail passed for 0, 1, 2 (cancel and consent), absent scanner")


def windows(folder):
    launcher = folder / "mock-wine"
    launcher.write_text("""#!/bin/sh
echo "$*" >> "$HOME/launched"
if [ "$1" = winepath.exe ]; then echo "Z:$3"; fi
""")
    launcher.chmod(0o700)
    os.environ.update(SEVEN_WINE_BINARY=str(launcher), SEVEN_WINDOWS_PREFIX=str(folder / "prefix"))
    for name, flags in [("Program file.EXE", []), ("Install.exe", ["--install"]),
                        ("Install file.msi", []), ("NoSuffix", [])]:
        sample = folder / name
        for verdict, expected in [("0", 0), ("1", 1), ("2", 2), ("changed", 1), ("absent", 0)]:
            sample.write_text("Hello")
            Path("verdict").write_text(verdict)
            Path("called").unlink(missing_ok=True)
            Path("launched").unlink(missing_ok=True)
            if verdict == "absent":
                Path("seven-scan").rename("disabled")
            result = subprocess.run(["/bin/sh", "seven-winexec", *flags, sample],
                                    stdin=subprocess.DEVNULL, capture_output=True)
            if verdict == "absent":
                Path("disabled").rename("seven-scan")
                assert not Path("called").exists()
            else:
                assert Path("called").read_text().rstrip() == str(sample)
            assert result.returncode == expected, (sample, verdict, result.stderr)
            if expected:
                assert not Path("launched").exists()
            else:
                assert name in Path("launched").read_text()
    print("WinExec, installers and PE handler passed for 0, 1, 2, changed file, absent scanner")


def main():
    if not __debug__:
        raise RuntimeError("Run these tests without -O")
    with tempfile.TemporaryDirectory(prefix="guard-apps-") as tmp:
        folder = Path(tmp).resolve()
        os.chdir(folder)
        for key in ("DISPLAY", "WAYLAND_DISPLAY"):
            os.environ.pop(key, None)
        os.environ.update(HOME=str(folder), XDG_CONFIG_HOME=str(folder / "config"),
                          XDG_CACHE_HOME=str(folder / "cache"), XDG_DATA_HOME=str(folder / "data"),
                          XDG_RUNTIME_DIR=str(folder), DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + str(folder / "dbus"),
                          DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(folder / "session"))
        stage(folder)
        mail(folder)
        windows(folder)
        native(folder)


if __name__ == "__main__":
    main()
