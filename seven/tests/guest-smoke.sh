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
