#!/usr/bin/env bash
# The experimental APFS writer runs only in a disposable offline build guest.
set -Eeuo pipefail
die() { echo "[Seven APFS] $*" >&2; exit 1; }
[[ $# == 3 ]] || die "Usage: $0 <kernel-install> <rootfs.ext2> <rootfs.apfs>"
kernel="$(realpath -e -- "$1")"
source_image="$(realpath -e -- "$2")"
output="$(realpath -m -- "$3")"
[[ -s "$source_image" && -f "$source_image" ]] || die "Missing filesystem source"
[[ ! -e "$output" || ( -f "$output" && ! "$output" -ef "$source_image" ) ]] || die "Invalid output"
[[ "$output" == */rootfs.apfs && ! -L "$3" ]] || die "Expected a regular rootfs.apfs image"
busybox="${SEVEN_BUSYBOX:-$(command -v busybox || true)}"
[[ -x "$busybox" ]] || die "Install busybox-static"
file -L "$busybox" | grep -Eq 'statically linked|static-pie linked' ||
    die "Install busybox-static for the APFS builder"
script="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d "$(dirname "$output")/.apfs-XXXXXXXX")"
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/guest"/{bin,dev,proc,sys,src,dst}
cp -L "$busybox" "$tmp/guest/bin/busybox"
cp "$kernel/apfs.ko" "$tmp/guest/"
install -m 0755 "$script/../board/seven/apfs/populate" "$tmp/guest/init"
"${HOSTCC:-cc}" -std=c11 -O2 -static -Wall -Wextra -Werror "$script/verify-apfs.c" -o "$tmp/guest/bin/verify-apfs"
(cd "$tmp/guest"; find . -print0 | cpio --null -o -H newc --owner=0:0 --quiet | gzip -1 > ../init.gz)
# Leave room for the APFS metadata trees and checkpoints, even on a full source.
size="$(stat -c %s "$source_image")"
truncate -s "$(( (size * 5 / 4 / 1048576 + 96) * 1048576 ))" "$tmp/new.apfs"
"$kernel/apfs-tools/mkapfs" -s -z -L SEVENROOT "$tmp/new.apfs"
ln -s "$source_image" "$tmp/source.ext4"
(
    cd "$tmp"
    timeout 4800 qemu-system-x86_64 -machine q35 -accel tcg,thread=multi -cpu Nehalem \
        -smp 1 -m 1024 -nodefaults -no-reboot -display none -nic none -serial stdio \
        -kernel "$kernel/seven-kernel" -initrd init.gz \
        -append 'console=ttyS0 loglevel=4 panic=1' \
        -drive if=virtio,file=source.ext4,format=raw,readonly=on \
        -drive if=virtio,file=new.apfs,format=raw
) | tee "$tmp/log"
tr -d '\r' < "$tmp/log" | grep -Fx 'SEVEN_APFS_POPULATED' >/dev/null || die "Guest failed to copy or verify the system"
"$kernel/apfs-tools/apfsck" -cuw "$tmp/new.apfs"
mv -fT -- "$tmp/new.apfs" "$output"
