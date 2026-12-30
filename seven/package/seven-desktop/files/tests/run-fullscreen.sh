#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Usage: tests/run-fullscreen.sh /path/to/seven-desktop
# Requires Xvfb, xauth, dbus-run-session, xdotool, Python 3, PyGObject GTK3 and Pillow (xcb).
set -euo pipefail
desktop=$(realpath "${1:?supply the seven-desktop binary}")
test -x "$desktop"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT

# Never send keyboard input to the user's desktop.
export HOME="$tmp" XDG_RUNTIME_DIR="$tmp/run" XDG_CACHE_HOME="$tmp/cache" XDG_CONFIG_HOME="$tmp/config"
mkdir -m 700 "$XDG_RUNTIME_DIR"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system"
unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY WAYLAND_SOCKET QT_QUICK_BACKEND
export XDG_CURRENT_DESKTOP=Seven XDG_SESSION_TYPE=wayland
export LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 QT_QPA_PLATFORM=xcb QT_XCB_GL_INTEGRATION=xcb_glx
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' dbus-run-session -- bash -seu -- "$desktop" <<'TEST'
"$1" >"$HOME/desktop.log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait || true; cat "$HOME/desktop.log"' EXIT
for i in {1..150}; do
    if grep -q SEVEN_DESKTOP_FRAME_READY "$HOME/desktop.log"; then break; fi
    sleep .1
done
grep -q SEVEN_DESKTOP_FRAME_READY "$HOME/desktop.log"
xdotool windowfocus "$(xdotool search --name '^Seven OS$' | head -1)"
export WAYLAND_DISPLAY=wayland-0 GDK_BACKEND=wayland NO_AT_BRIDGE=1
timeout 65 "${PYTHON:-python3}" - <<'PY'
import os
import subprocess
import time

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
from PIL import ImageGrab


def window(owner=None):
    win = Gtk.Window(title="Teste de tela cheia")
    win.set_default_size(580, 370)
    if owner:
        win.set_transient_for(owner)
    css = Gtk.CssProvider()
    css.load_from_data(b"window { background-color: #248588; }")
    win.get_style_context().add_provider(css, 800)
    win.show_all()
    return win


def key(combo):
    subprocess.run(["xdotool", "key", "--clearmodifiers", combo], check=True, timeout=4)


def check(name, hidden, active=None, size=None):
    # Inspect the rendered search island and dock, not just the xdg flags.
    deadline = time.monotonic() + 4
    matches = 0
    while time.monotonic() < deadline:
        time.sleep(.07)
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        if active and not active.is_active():
            continue
        if size and tuple(active.get_size()) != size:
            continue
        frame = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
        search = frame.crop((24, 728, 210, 760))
        if hidden:
            passed = all(frame.getpixel((x, 744)) == (36, 133, 136) for x in (60, 640, 1170))
        else:
            passed = sum(min(pixel) > 160 for pixel in search.getdata()) > 20
        matches = matches + 1 if passed else 0
        if matches >= 3:
            print(name, "OK", flush=True)
            return
    raise AssertionError(name)


normal, screen = (580, 370), (1280, 800)
app = window()
check("windowed", False, app, normal)
key("Super_L+F11")
check("desktop shortcut", True, app, screen)
key("Super_L+F11")
check("shortcut restore", False, app, normal)
app.fullscreen()
check("client fullscreen", True, app, screen)
dialog = window(app)
check("transient dialog", True, dialog)
dialog.destroy()
check("back to parent", True, app, screen)
key("ctrl+Escape")
check("Start over fullscreen", True)
key("Escape")
app.unfullscreen()
check("client restore", False, app, normal)
app.maximize()
check("maximized", False, app)
assert app.is_maximized()
app.fullscreen()
check("maximized to fullscreen", True, app, screen)
app.unfullscreen()
check("back to maximized", False, app)
assert app.is_maximized()
app.fullscreen()
check("fullscreen again", True, app, screen)
other = window()
check("another app", False, other)
key("alt+Tab")
check("Alt+Tab", True, app, screen)
key("Super_L+d")
check("show desktop", False)
key("Super_L+d")
check("restore desktop", True, app, screen)
app.iconify()
check("minimize", False, other)
key("alt+Tab")
check("restore", True, app, screen)
app.destroy()
check("close", False, other)
print("SEVEN_FULLSCREEN_OK")
PY
TEST
