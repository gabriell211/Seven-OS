#!/usr/bin/env bash
set -Eeuo pipefail
export LC_ALL=C
umask 022

if [[ $# != 2 || -z $2 ]]; then
    echo "usage: build-apfs-initramfs.sh <apfs.ko> <output.cpio.gz>" >&2
    exit 2
fi
seven="$(cd "$(dirname "$0")/.." && pwd)"
module=$1
out=$2
busybox=${SEVEN_BUSYBOX:-$(command -v busybox || true)}
fail() { echo "[Seven] $*" >&2; exit 1; }

[[ -f $module && -s $module ]] || fail "Missing apfs.ko"
[[ -f $busybox && -x $busybox ]] || fail "Install busybox-static or set SEVEN_BUSYBOX"
[[ ! -L $out && ( ! -e $out || -f $out ) && ! $out -ef $module && ! $out -ef $busybox ]] ||
    fail "Invalid output path"
for tool in readelf cpio gzip; do
    command -v "$tool" >/dev/null || fail "Missing $tool"
done
for elf in "$module" "$busybox"; do
    header=$(readelf -h -- "$elf")
    [[ $header == *ELF64* && $header == *X86-64* ]] || fail "Expected x86-64 ELF: $elf"
done
metadata=$(readelf -p .modinfo -- "$module")
grep -q ' name=apfs$' <<<"$metadata" || fail "Expected the APFS kernel module"
grep -q ' depends=$' <<<"$metadata" || fail "apfs.ko needs additional modules"
segments=$(readelf -l -- "$busybox")
[[ $segments != *INTERP* ]] || fail "Use a statically linked BusyBox"
applets=$("$busybox" --list)
commands=(sh mount insmod mkdir blockdev sleep sync poweroff switch_root)
for cmd in "${commands[@]}"; do
    grep -Fxq "$cmd" <<<"$applets" || fail "BusyBox lacks $cmd"
done

tmp=$(mktemp -d)
archive=
trap 'rm -rf -- "$tmp"; if [[ -n $archive ]]; then rm -f -- "$archive"; fi' EXIT
mkdir -p -- "$(dirname -- "$out")"
archive=$(mktemp -- "$out.tmp.XXXXXX")
mkdir -p "$tmp"/{bin,lib,dev,proc,sys,run,newroot}
install -m 0755 -- "$busybox" "$tmp/bin/busybox"
for cmd in "${commands[@]}"; do ln -s busybox "$tmp/bin/$cmd"; done
install -m 0644 -- "$module" "$tmp/lib/apfs.ko"
install -m 0755 -- "$seven/board/seven/apfs/init" "$tmp/init"
(
    cd "$tmp"
    find . -exec touch -h -d "@${SOURCE_DATE_EPOCH:-0}" {} +
    find . -print0 | sort -z | cpio --null --quiet --reproducible --owner=0:0 -o -H newc
) | gzip -n -9 > "$archive"
chmod 0644 "$archive"
mv -fT -- "$archive" "$out"
archive=
