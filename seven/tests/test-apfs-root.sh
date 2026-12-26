#!/usr/bin/env bash
# Exercise the actual early userspace twice against a new sparse disk file.
set -Eeuo pipefail
[[ $# == 1 ]] || { echo "usage: $0 <kernel-install>" >&2; exit 2; }
kernel="$(realpath -e "$1")"
seven="$(cd "$(dirname "$0")/.." && pwd)"
busybox="$(realpath -e "${SEVEN_BUSYBOX:-$(command -v busybox)}")"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
mkdir -p tree/{dev,proc,sys,run,home/seven,usr/bin,usr/sbin,usr/lib/systemd,etc}
ln -s usr/bin tree/bin
ln -s usr/sbin tree/sbin
install -m 755 "$busybox" tree/usr/bin/busybox
ln -s busybox tree/usr/bin/sh
ln -s /usr/lib/systemd/systemd tree/usr/sbin/init
echo Seven >tree/etc/versão
ln tree/etc/versão tree/etc/alias
chmod 0440 tree/etc/alias
cat >tree/usr/lib/systemd/systemd <<'INIT'
#!/bin/sh
set -eu
export PATH=/usr/bin
trap 'busybox sync; busybox poweroff -f' EXIT
base=/run/seven-root
[ "$(busybox blockdev --getro /dev/vda2)" = 1 ]
busybox grep -q " $base/system apfs ro," /proc/mounts
busybox grep -q " $base/data ext4 rw," /proc/mounts
busybox grep -q ' / overlay rw,' /proc/mounts
[ "$(busybox cat "$base/system/etc/versão")" = Seven ]
[ "$base/system/etc/versão" -ef "$base/system/etc/alias" ]
[ "$(busybox stat -c %a /etc/alias)" = 440 ]
if [ -f /home/seven/saved ]; then
    [ "$(busybox cat /home/seven/saved)" = ok ]
    [ "$(busybox cat /etc/versão)" = Changed ]
    echo SEVEN_APFS_REBOOT_OK
else
    echo ok >/home/seven/saved
    echo Changed >/etc/versão
    [ "$(busybox cat "$base/data/upper/etc/versão")" = Changed ]
    echo SEVEN_APFS_FIRST_OK
fi
INIT
chmod 755 tree/usr/lib/systemd/systemd
truncate -s 64M rootfs.ext2
mke2fs -q -F -t ext4 -d tree rootfs.ext2
bash "$seven/scripts/populate-apfs.sh" "$kernel" rootfs.ext2 rootfs.apfs
bash "$seven/scripts/build-apfs-initramfs.sh" "$kernel/apfs.ko" boot.gz
truncate -s 64M data.ext4
mke2fs -q -F -t ext4 data.ext4
truncate -s 260M disk.img
cfg="$seven/board/seven/genimage-apfs.cfg"
mapfile -t uuid < <(sed -n 's/.*partition-uuid = "\([^"]*\)".*/\1/p' "$cfg")
sfdisk -q disk.img <<EOF
label: gpt
start=1MiB, size=1MiB, type=uefi
start=2MiB, size=176MiB, type=7c3457ef-0000-11aa-aa11-00306543ecac, uuid=${uuid[0]}
start=178MiB, size=64MiB, type=linux, uuid=${uuid[1]}
EOF
dd if=rootfs.apfs of=disk.img bs=1M seek=2 conv=sparse,notrunc status=none
dd if=data.ext4 of=disk.img bs=1M seek=178 conv=sparse,notrunc status=none
args=$(awk '$1 == "linux" { $1=$2=""; print; exit }' "$seven/board/seven/grub-apfs.cfg")
for step in FIRST REBOOT; do
    timeout 120 qemu-system-x86_64 -machine q35 -accel tcg -cpu Nehalem -smp 1 -m 512 \
        -nodefaults -display none -serial stdio -no-reboot -nic none \
        -kernel "$kernel/seven-kernel" -initrd boot.gz -append "console=ttyS0 panic=1 $args" \
        -drive file=disk.img,if=virtio,format=raw | tr -d '\r' | tee boot.log
    grep -Fxq "SEVEN_APFS_${step}_OK" boot.log
    cmp -n "$((176 * 1048576))" rootfs.apfs disk.img 0 "$((2 * 1048576))"
done
