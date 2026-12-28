"""Launch the packaged associations in a disposable, network-isolated VM."""
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import time

if (os.getuid() != 1000 or "seven.qa=install" not in Path("/proc/cmdline").read_text().split()
        or Path("/sys/class/dmi/id/product_name").read_text().strip() != "SevenOS-Disposable"):
    raise SystemExit("Only run this test in the isolated installer guest")

with tempfile.TemporaryDirectory() as home:
    os.environ.update(HOME=home, XDG_CONFIG_HOME=home + "/.config", GDK_BACKEND="wayland",
                      XDG_SESSION_TYPE="wayland", XDG_RUNTIME_DIR="/run/seven",
                      WAYLAND_DISPLAY="wayland-0", XDG_CURRENT_DESKTOP="Seven")
    from gi.repository import Gio
    for mime in ("x-scheme-handler/mailto", "message/rfc822"):
        handler = Gio.AppInfo.get_default_for_type(mime, False)
        if not handler or handler.get_id() != "seven-mail.desktop":
            raise RuntimeError(f"Missing default for {mime}")
        print(mime, handler.get_id(), flush=True)
    # Only this disposable home receives the temporary shell profile.
    profile = Path(home, ".bash_profile")
    profile.write_text('echo Seven > "$HOME/shell-ready"\n')
    terminal = subprocess.Popen(["/usr/bin/seven-terminal"])
    try:
        for _ in range(100):
            if terminal.poll() is not None or Path(home, "shell-ready").exists():
                break
            time.sleep(.5)
        if terminal.poll() is not None or Path(home, "shell-ready").read_text().strip() != "Seven":
            raise RuntimeError("Terminal login failed")
        print("SEVEN_TERMINAL_OK", flush=True)
        time.sleep(6)
    finally:
        terminal.terminate()
        terminal.wait(timeout=10)
    eml = Path(home, "teste.eml")
    eml.write_bytes(b"From: Seven <test@example.invalid>\r\nSubject: Seven OS\r\n\r\nEmail no Seven OS.")
    for case, arg in (("MAILTO", "mailto:test@example.invalid?subject=Seven%20OS"), ("EML", str(eml))):
        debug = Path(home, case + ".debug")
        # Verify a real buffer presentation even on slow emulated guests.
        with debug.open("wb") as trace:
            subprocess.run(["/usr/bin/xdg-open", arg], check=True, timeout=40,
                           env=dict(os.environ, WAYLAND_DEBUG="client"), stderr=trace)
        for attempt in range(120):
            pid = None
            for item in Path("/proc").glob("[0-9]*/cmdline"):
                try:
                    parts = item.read_bytes().split(b"\0")
                except OSError:
                    continue
                if b"/usr/bin/seven-mail" in parts and (arg.encode() in parts or
                        case == "EML" and eml.as_uri().encode() in parts):
                    pid = int(item.parent.name)
                    break
            if pid:
                break
            time.sleep(.25)
        if not pid:
            raise RuntimeError(f"Seven Mail was not launched for {case}")
        print("SEVEN_MAIL_LAUNCHED", case, flush=True)
        for _ in range(160):
            data = debug.read_bytes()[-1000000:]
            if (b"Seven Mail" in data and
                    re.search(rb"wl_surface[@#]\d+\.attach\(wl_buffer", data) and b".commit()" in data):
                break
            if not Path(f"/proc/{pid}").exists():
                raise RuntimeError("Seven Mail exited during startup")
            time.sleep(.5)
        else:
            raise RuntimeError("Seven Mail did not present a Wayland buffer")
        print("SEVEN_MAIL_FRAME", case, flush=True)
        time.sleep(11)
        if not Path(f"/proc/{pid}/cmdline").read_bytes():
            raise RuntimeError("Mail exited before the end of the test")
        os.kill(pid, signal.SIGTERM)
        print("SEVEN_MAIL_OK", case, flush=True)
