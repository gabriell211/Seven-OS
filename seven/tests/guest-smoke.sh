#!/bin/sh
set -eu

# Only the CI build includes this unit. A normal VM boot must stay interactive.
[ "$(cat /sys/class/dmi/id/product_name)" = "SevenOS-Validation" ] || exit 0
mode="$(cat /sys/class/dmi/id/product_serial)"
case "$mode" in disk|live) ;; *) exit 0 ;; esac
exec >/dev/ttyS0 2>&1
failure() {
    echo "SEVEN_BOOT_FAILED $mode"
    journalctl -b --no-pager -u seven-desktop.service -n 60 || true
    journalctl -b -o cat --no-pager | grep -F 'SEVEN_DESKTOP_' | tail -10 || true
    journalctl -b --no-pager -u seven-guard.service -u seven-guard-control.service -n 30 || true
    journalctl -b --no-pager -u seven-antivirus -u seven-execguard -u seven-clamd -n 40 || true
    systemctl --failed --no-pager || true
    systemctl poweroff --no-block || true
}
trap failure EXIT
# GRUB may leave a partial line on the serial console.
printf '\nSEVEN_INIT_STARTED %s\n' "$mode"
[ -d /sys/firmware/efi ]
[ "$(uname -s)" = Linux ]
case "$(uname -r)" in *-seven*) ;; *) exit 1 ;; esac
[ "$(cat /proc/1/comm)" = systemd ]

check_partition() {
    identity="$(lsblk -dnro PARTUUID,PARTTYPE "$1")"
    [ "$(printf '%s' "$identity" | tr 'A-F' 'a-f')" = "$2 $3" ]
}
check_mount() {
    [ "$(findmnt -nro FSTYPE -M "$1")" = "$2" ]
    options="$(findmnt -nro VFS-OPTIONS -M "$1")"
    case ",$options," in *",$3,"*) ;; *) exit 1 ;; esac
}
check_overlay() {
    system=/run/seven-root/system
    data=/run/seven-root/data
    check_mount "$system" apfs ro
    [ "$(findmnt -nro SOURCE -M "$system")" = /dev/nvme0n1p2 ]
    [ "$(blockdev --getro /dev/nvme0n1p2)" = 1 ]
    check_mount "$data" ext4 rw
    [ "$(findmnt -nro MAJ:MIN -M "$data")" = "$(cat /sys/class/block/nvme0n1p3/dev)" ]
    check_mount / overlay rw
    layers="$(findmnt -nro FS-OPTIONS -M /)"
    for option in "lowerdir=$system" "upperdir=$data/upper" "workdir=$data/work"; do
        case ",$layers," in *",$option,"*) ;; *) exit 1 ;; esac
    done

    # Exercise a write through / in QEMU's disposable disk snapshot. /tmp and
    # /run may be separate tmpfs mounts, so neither would test the overlay.
    (
        probe="$(mktemp /.seven-overlay-XXXXXX)"
        trap 'rm -f "$probe"' EXIT
        echo Seven > "$probe"
        [ "$(cat "$data/upper$probe")" = Seven ]
        [ ! -e "$system$probe" ]
    )
}

if [ "$mode" = live ]; then
    grep -qw 'seven.live=1' /proc/cmdline
    [ -x /init ]
    mkdir -p /run/seven-smoke-media
    mount -o ro /dev/sr0 /run/seven-smoke-media
    (cd /run/seven-smoke-media/seven && sha256sum -c seven-os.img.sha256)
    umount /run/seven-smoke-media
else
    root_id=4e34a8f4-7ef0-48c8-b16a-860bd251e70a
    grep -Fqw "root=PARTUUID=$root_id" /proc/cmdline
    if grep -Fqw 'rootfstype=apfs' /proc/cmdline; then
        data_id=913470cf-3cb8-461c-858e-d5d38b0e869b
        grep -Fqw "seven.data=PARTUUID=$data_id" /proc/cmdline
        check_partition /dev/nvme0n1p2 "$root_id" 7c3457ef-0000-11aa-aa11-00306543ecac
        check_partition /dev/nvme0n1p3 "$data_id" 0fc63daf-8483-4772-8e79-3d69d8477de4
        check_overlay
        echo "SEVEN_ROOT_OK apfs"
    else
        check_partition /dev/nvme0n1p2 "$root_id" 4f68bce3-e8cd-4db1-96e7-fbcaf984b709
        check_mount / ext4 rw
        [ "$(findmnt -nro MAJ:MIN -M /)" = "$(cat /sys/class/block/nvme0n1p2/dev)" ]
        echo "SEVEN_ROOT_OK ext4"
    fi
fi

# Android's low-memory daemon must be able to observe pressure during boot.
grep -q '^some ' /proc/pressure/memory
grep -qw memory /sys/fs/cgroup/cgroup.controllers
[ -c /dev/dma_heap/system ]

# Exercise the Android kernel interface without touching Waydroid's devices.
unshare --mount --ipc --net --pid --fork --mount-proc python3 -I - <<'PY'
import fcntl
import os
import struct
import subprocess
import tempfile

if os.getpid() != 1:
    raise RuntimeError("Missing private PID namespace")
with os.fdopen(os.memfd_create("seven-smoke"), "w+b") as shared:
    shared.write(b"Seven")
    shared.seek(0)
    if shared.read() != b"Seven":
        raise RuntimeError("memfd readback failed")

# x86_64 Linux UAPI: _IOWR('b', 1, struct binderfs_device) and
# _IOWR('b', 9, struct binder_version).
BINDER_CTL_ADD = 0xc1086201
BINDER_VERSION = 0xc0046209
with tempfile.TemporaryDirectory(dir="/run") as root:
    subprocess.run(["mount", "-t", "binder", "binder", root], check=True)
    try:
        with open(root + "/binder-control", "rb") as control:
            for name in ("anbox-binder", "anbox-hwbinder", "anbox-vndbinder"):
                fcntl.ioctl(control, BINDER_CTL_ADD, struct.pack("=256sII", name.encode(), 0, 0))
                with open(root + "/" + name, "rb") as node:
                    version = fcntl.ioctl(node, BINDER_VERSION, bytes(4))
                    if struct.unpack("=i", version)[0] != 8:
                        raise RuntimeError("Unexpected 64-bit Binder protocol")
    finally:
        subprocess.run(["umount", root], check=True)
PY
echo "SEVEN_BINDER_OK $mode"

# A compositor process can exist with no output. Require a frame from this
# boot and a live Wayland socket, not just an active systemd unit. With
# PAMName and pam_systemd the compositor can log in a session scope instead
# of seven-desktop.service. Match the exact event across the current boot.
ready() {
    systemctl is-active --quiet graphical.target &&
        systemctl is-active --quiet seven-desktop.service &&
        [ -S /run/seven/wayland-0 ] &&
        journalctl -b -o cat --no-pager | grep -Fxq SEVEN_DESKTOP_FRAME_READY
}
i=0
until ready; do
    i=$((i+1))
    [ "$i" -lt 240 ] || exit 1
    sleep 1
done
session="$(systemctl show -p InvocationID --value seven-desktop.service)"
[ -n "$session" ]
for card in /sys/class/drm/card[0-9]*; do
    [ -c "/dev/dri/${card##*/}" ] || continue
    driver="$(readlink -f "$card/device/driver" 2>/dev/null || :)"
    echo "SEVEN_DRM ${card##*/} ${driver##*/}"
    for output in "$card"/card*-*; do
        [ -r "$output/status" ] || continue
        echo "SEVEN_OUTPUT ${output##*/} $(cat "$output/status")"
    done
done
journalctl -b -o cat --no-pager | grep '^SEVEN_RENDERER ' | tail -1
echo "SEVEN_FRAME_VISIBLE $mode"
as_seven() {
    setpriv --reuid=seven --regid=seven --init-groups --no-new-privs \
        env HOME=/home/seven USER=seven XDG_RUNTIME_DIR=/run/seven WAYLAND_DISPLAY=wayland-0 \
        QT_QPA_PLATFORM=wayland QT_LOGGING_TO_CONSOLE=1 "$@"
}
systemctl is-active --quiet seven-guard.service
systemctl is-active --quiet seven-guard-control.service
systemctl is-active --quiet seven-guard-watch.service
if [ -f /usr/share/doc/seven-mail/SHA256SUMS ]; then
    as_seven /usr/bin/sha256sum -c /usr/share/doc/seven-mail/SHA256SUMS
    echo "SEVEN_MAIL_RELEASE_OK $mode"
else
    as_seven /usr/bin/seven-mail --version
fi
if [ -x /usr/bin/seven-catalog ]; then
    systemctl is-active --quiet seven-catalog.service
    as_seven /usr/bin/seven-catalog list | /usr/bin/python3 -I -c '
import json,sys
data = json.load(sys.stdin)
assert data["ok"] and len(data["apps"]) == len({a["id"] for a in data["apps"]}) == 74
assert {"galculator", "vlc", "gimp", "discord", "seven-desk", "anydesk", "teamviewer", "code", "brave-browser", "google-chrome-stable"} <= {a["id"] for a in data["apps"]}
dev = {a["id"] for a in data["apps"] if a["category"] == "Desenvolvimento"}
assert len(dev) == 51 and not {"npm", "python3-venv", "python3-pip", "python3-dev", "idle"} & dev
assert {"geany", "code", "nodejs", "python3-full", "git", "cargo", "build-essential", "docker.io", "postgresql"} <= dev
print("SEVEN_DEV_STORE_OK", len(dev))
print("SEVEN_STORE_OK", len(data["apps"]))'
fi
as_seven /usr/bin/python3 -I - <<'PY'
from gi.repository import Gio
for association in ("x-scheme-handler/mailto", "message/rfc822"):
    handler = Gio.AppInfo.get_default_for_type(association, False)
    if not handler or handler.get_id() != "seven-mail.desktop":
        raise RuntimeError("Missing Seven Mail default for " + association)
PY
echo "SEVEN_MAIL_DEFAULT_OK $mode"
as_seven /usr/bin/python3 -I - <<'PY'
import dbus
import json
name = "org.seven.Guard"
guard = dbus.Interface(dbus.SystemBus().get_object(name, "/org/seven/Guard", introspect=False), name)
state = json.loads(guard.Request("status", ""))
print(state)
if not state.get("active") or state.get("mode") != "standard":
    raise RuntimeError("Guard policy missing at boot")
PY
as_seven /usr/bin/seven-guard-run /usr/bin/python3 -I - <<'PY'
import socket
if [name for _, name in socket.if_nameindex()] != ["lo"]:
    raise RuntimeError("Guard app network namespace is not empty")
PY
echo "SEVEN_GUARD_OK $mode"
if [ -x /usr/bin/seven-android ]; then
    grep -Fxq 'NoDisplay=true' /usr/share/applications/seven-android.desktop
    grep -Fxq 'Exec=/usr/bin/seven-android %f' /usr/share/applications/seven-android.desktop
    silent="$(as_seven /usr/bin/timeout 12 /usr/bin/seven-android)"
    [ -z "$silent" ]
    echo "SEVEN_ANDROID_HEADLESS_OK $mode"
fi
if [ -f /usr/lib/sysctl.d/60-seven-games.conf ]; then
    map_count="$(cat /proc/sys/vm/max_map_count)"
    [ "$map_count" -ge 1048576 ]
    echo "SEVEN_PROTON_MAPS_OK $mode $map_count"
fi
# Availability queries must not issue storage warnings. Actual disk capacity
# is checked on an explicit install, including on an unexpanded disk.
code=0
steam_status="$(as_seven /usr/bin/seven-steam status)" || code=$?
echo "$steam_status"
if [ "$mode" = live ]; then
    [ "$code" = 2 ]
    case "$steam_status" in *"instalado em disco"*) ;; *) exit 1 ;; esac
else
    [ "$code" = 1 ]
    [ "$steam_status" = "Instale a Steam pela Seven Store." ]
fi
echo "SEVEN_STEAM_STATUS_OK $mode"
as_seven /bin/sh /usr/libexec/seven-check-apps
ready
[ "$(systemctl show -p InvocationID --value seven-desktop.service)" = "$session" ]
echo "SEVEN_DESKTOP_OK $mode"
if [ -x /usr/bin/seven-scan ]; then
    # On TCG the first database load can outlast the rest of the desktop boot.
    as_seven /usr/bin/python3 -I -u - <<'PY'
import json, subprocess, time
deadline = time.monotonic() + 1600
while time.monotonic() < deadline:
    state = json.loads(subprocess.run(["seven-scan","--json","status"],capture_output=True).stdout)
    if (state.get("engine") and state.get("realtime") and state.get("gate")
            and state.get("behavior") and state.get("signatures",0) > 3000000
            and state.get("database") in ("official","stale")):
        print("SEVEN_AV_READY",state["version"],state["signatures"],state["watched"])
        break
    time.sleep(8)
else:
    raise RuntimeError("Seven Guard did not become ready")
PY
    as_seven /usr/bin/seven-scan --check /usr/bin/true
    systemctl is-active --quiet seven-freshclam.timer
    echo "SEVEN_AV_BOOT_OK $mode"
fi
if [ "$mode" = disk ]; then
    [ -c /dev/ntsync ]
    [ -f /proc/sys/fs/binfmt_misc/seven-pe ]
    as_seven /bin/sh /usr/libexec/seven-win-smoke/run.sh
    [ "$(systemctl show -p InvocationID --value seven-desktop.service)" = "$session" ]
    ready
fi
trap - EXIT
echo "SEVEN_BOOT_OK $mode"
systemctl poweroff --no-block
