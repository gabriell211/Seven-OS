#!/usr/bin/python3 -I
"""Run in an installed Seven desktop after preparation. No client or network."""
import runpy
import subprocess
import sys


def main():
    launcher = runpy.run_path("/usr/bin/seven-steam")
    code, message = launcher["status"]()
    if code:
        print(message, file=sys.stderr)
        return code
    if not (launcher["RUNTIME"] / "wayland-0").is_socket():
        print("Inicie a sessão gráfica antes do teste.", file=sys.stderr)
        return 2
    profile = launcher["HOME"]
    profile.mkdir(mode=0o700, parents=True, exist_ok=True)
    command = launcher["command"]()
    session = command[:command.index("--") + 1]
    checks = r"""
set -eu
test "$(id -u)" = 1000
test -S "$XDG_RUNTIME_DIR/wayland-0"
test -x /usr/bin/steam
test ! -w /usr/bin/steam
test ! -w /usr/lib
test -w "$HOME"
test -s /etc/resolv.conf
test ! -e /dev/uinput
test ! -e /etc/apt/sources.list.d/steam-stable.list
test -f /etc/apt/sources.list.d/steam-stable.list.disabled
locale -a | grep -ixq pt_BR.utf8
locale -a | grep -ixq en_US.utf8
/usr/bin/steamdeps --dry-run
test -s /etc/ssl/certs/ca-certificates.crt
/lib/ld-linux.so.2 --version
/lib64/ld-linux-x86-64.so.2 --version
for arch in i386-linux-gnu x86_64-linux-gnu; do
    for lib in libEGL.so.1 libGL.so.1 libpulse.so.0 libvulkan.so.1; do
        test -s "/usr/lib/$arch/$lib"
    done
done
for command in dbus-run-session Xwayland xauth xdpyinfo openbox zenity; do
    command -v "$command"
done
x11=/usr/libexec/seven-x11
if test -x "$x11/xwayland-satellite" && test -x "$x11/Xwayland"; then
    test ! -w "$x11"
    test ! -w "$x11/Xwayland"
    test ! -w "$x11/xwayland-satellite"
    /lib64/ld-linux-x86-64.so.2 --list "$x11/xwayland-satellite"
fi
bwrap --unshare-user --ro-bind / / -- /usr/bin/true
"""
    if subprocess.run([*session, "/bin/sh", "-c", checks], stdin=subprocess.DEVNULL).returncode:
        return 2
    print("SEVEN_STEAM_RUNTIME_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
