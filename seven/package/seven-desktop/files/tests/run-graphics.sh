#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Usage: tests/run-graphics.sh path/to/seven-desktop [--pointer-only]
# Requires Xvfb, xauth, dbus-run-session, XTest (xdotool), Python 3,
# wayland-scanner, pkg-config and development files for Wayland, GTK 3 and Qt 6.
# On Debian 13 see seven/patches/qt6wayland for the GTK 3 selection fix.
set -euo pipefail
export LC_ALL=C.UTF-8
desktop="$(realpath "${1:?supply the seven-desktop binary}")"
test -x "$desktop"
src="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
for name in relative-pointer pointer-constraints xdg-shell xdg-toplevel-icon; do
    case "$name" in
        xdg-shell) xml="$name.xml" ;;
        xdg-toplevel-icon) xml="$name-v1.xml" ;;
        *) xml="$name-unstable-v1.xml" ;;
    esac
    wayland-scanner client-header "$src/protocols/$xml" "$name.h"
    wayland-scanner private-code "$src/protocols/$xml" "$name.c"
done
cc -I. "$src/tests/pointer-client.c" ./*.c $(pkg-config --cflags --libs wayland-client) -o probe
if [[ ${2:-} != --pointer-only ]]; then
    cc "$src/tests/clip-gtk.c" $(pkg-config --cflags --libs gtk+-3.0) -o clip-gtk
    c++ -fPIC -std=c++17 "$src/tests/clip-qt.cpp" $(pkg-config --cflags --libs Qt6Widgets) -o clip-qt
fi

# Never direct XTest at the user's own desktop or share the Wayland socket.
export HOME=$tmp XDG_RUNTIME_DIR=$tmp/run XDG_CACHE_HOME=$tmp/cache XDG_CONFIG_HOME=$tmp/config
mkdir -m 700 "$XDG_RUNTIME_DIR"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system"
unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY WAYLAND_SOCKET QT_QUICK_BACKEND
export XDG_CURRENT_DESKTOP=Seven XDG_SESSION_TYPE=wayland
export LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 QT_QPA_PLATFORM=xcb QT_XCB_GL_INTEGRATION=xcb_glx
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' dbus-run-session -- \
  bash -seu -- "$desktop" "$src" <<'TEST'
pids=()
cleanup() {
    kill "${pids[@]}" 2>/dev/null || true
    wait || true
    cat desktop.log
}
trap cleanup EXIT
"$1" >desktop.log 2>&1 &
pids+=("$!")
for i in {1..150}; do
    if grep -q SEVEN_DESKTOP_FRAME_READY desktop.log; then break; fi
    sleep .1
done
grep -q SEVEN_DESKTOP_FRAME_READY desktop.log
xdotool windowfocus "$(xdotool search --name '^Seven OS$' | head -1)"
export WAYLAND_DISPLAY=wayland-0
SEVEN_TEST_DISPLAY=1 timeout 45 python3 "$2/tests/pointer-test.py" ./probe
[[ -x ./clip-gtk ]] || exit 0
export NO_AT_BRIDGE=1 GDK_BACKEND=wayland QT_QPA_PLATFORM=wayland
unset QT_XCB_GL_INTEGRATION
./clip-gtk >gtk.log 2>&1 &
pids+=("$!")
sleep 1
./clip-qt >qt.log 2>&1 &
pids+=("$!")
sleep 1
for key in c alt+Tab v c alt+Tab v; do
    xdotool key --clearmodifiers "$key"
    sleep .5
done
cat gtk.log qt.log
grep -Fxq 'GTK paste Ação do Qt 6' gtk.log
grep -Fxq 'Qt paste "Seleção do GTK 3"' qt.log
echo SEVEN_CLIPBOARD_OK
TEST
