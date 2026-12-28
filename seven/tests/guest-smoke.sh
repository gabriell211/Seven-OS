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
if [ "$mode" = live ]; then
    grep -qw 'seven.live=1' /proc/cmdline
    [ -x /init ]
    mkdir -p /run/seven-smoke-media
    mount -o ro /dev/sr0 /run/seven-smoke-media
    (cd /run/seven-smoke-media/seven && sha256sum -c seven-os.img.sha256)
    umount /run/seven-smoke-media
else
    [ "$(findmnt -nro FSTYPE /)" = ext4 ]
    root=/dev/nvme0n1p2
    [ "$(findmnt -nro MAJ:MIN /)" = "$(cat /sys/class/block/nvme0n1p2/dev)" ]
    uuid="$(lsblk -dnro PARTUUID "$root")"
    [ -n "$uuid" ]
    grep -qiw "root=PARTUUID=$uuid" /proc/cmdline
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
# boot and a live Wayland socket, not just an active systemd unit.
ready() {
    systemctl is-active --quiet graphical.target &&
        systemctl is-active --quiet seven-desktop.service &&
        [ -S /run/seven/wayland-0 ] &&
        journalctl -b -u seven-desktop.service -o cat --no-pager | grep -Fxq SEVEN_DESKTOP_FRAME_READY
}
i=0
until ready; do
    i=$((i+1))
    [ "$i" -lt 240 ] || exit 1
    sleep 1
done
session="$(systemctl show -p InvocationID --value seven-desktop.service)"
[ -n "$session" ]
as_seven() {
    setpriv --reuid=seven --regid=seven --init-groups --no-new-privs \
        env HOME=/home/seven USER=seven XDG_RUNTIME_DIR=/run/seven WAYLAND_DISPLAY=wayland-0 \
        QT_QPA_PLATFORM=wayland QT_LOGGING_TO_CONSOLE=1 "$@"
}
as_seven /bin/sh /usr/libexec/seven-check-apps
ready
[ "$(systemctl show -p InvocationID --value seven-desktop.service)" = "$session" ]
echo "SEVEN_DESKTOP_OK $mode"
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
