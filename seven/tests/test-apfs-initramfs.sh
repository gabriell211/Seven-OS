#!/usr/bin/env bash
# Test the archive and the same partition selection code used by PID 1.
set -Eeuo pipefail
if [[ $# != 1 ]]; then
    echo "usage: test-apfs-initramfs.sh <apfs.ko>" >&2
    exit 2
fi
seven="$(cd "$(dirname "$0")/.." && pwd)"
build="$seven/scripts/build-apfs-initramfs.sh"
module=$(realpath -e -- "$1")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export SOURCE_DATE_EPOCH=1700000000

"$build" "$module" "$tmp/first.cpio.gz"
(umask 077; "$build" "$module" "$tmp/second.cpio.gz")
cmp "$tmp/first.cpio.gz" "$tmp/second.cpio.gz"
mkdir "$tmp/unpacked"
cd "$tmp/unpacked"
gzip -cd "$tmp/first.cpio.gz" | cpio --quiet --no-absolute-filenames -id
cmp "$module" lib/apfs.ko
cmp "$seven/board/seven/apfs/init" init
[[ -x init && -x bin/sh && -x bin/switch_root && -x bin/insmod && -x bin/blockdev ]]
bin/busybox sh -n init

# Reject an unrelated ELF file without replacing a previous working archive.
if "$build" bin/busybox "$tmp/first.cpio.gz" 2>/dev/null; then
    echo "Accepted invalid APFS module" >&2
    exit 1
fi
cmp "$tmp/first.cpio.gz" "$tmp/second.cpio.gz"

# Never run boot() outside the initramfs or inspect host block devices.
sed '/^fail() {/,$d' init > "$tmp/selection"
bin/busybox sh -eu -s "$tmp" <<'CHECK'
tmp=$1
. "$tmp/selection"
root=root=PARTUUID=4e34a8f4-7ef0-48c8-b16a-860bd251e70a
data=seven.data=PARTUUID=913470cf-3cb8-461c-858e-d5d38b0e869b
check_args "$root" ro rootfstype=apfs "$data" rootwait systemd.unit=rescue.target
for bad in rw "$root" "$data" root=/dev/sda rootfstype=ext4 seven.data=/dev/sda3; do
    if check_args "$root" ro rootfstype=apfs "$data" "$bad"; then exit 1; fi
done
if check_args "$root" ro rootfstype=apfs; then exit 1; fi
if check_args "$root" "$data" rootfstype=apfs; then exit 1; fi

partition() {
    mkdir -p "$tmp/$1"
    printf '%s\n' "$2" > "$tmp/$1/partition"
    printf 'PARTN=%s\nPARTNAME=Seven\nPARTUUID=%s\n' "$2" "$3" > "$tmp/$1/uevent"
}
expect() {
    status=0
    scan "$tmp/$1" || status=$?
    [ "$status" = "$2" ] || { echo "Unexpected result $status for $1" >&2; exit 1; }
}
partition nvme/nvme0n1/nvme0n1p2 2 "$root_id"
expect nvme 1
partition nvme/nvme0n1/nvme0n1p3 3 "$data_id"
partition nvme/sda/sda2 2 55555555-1111-2222-3333-444444444444
expect nvme 0
[ "$root_dev" = /dev/nvme0n1p2 ]
[ "$data_dev" = /dev/nvme0n1p3 ]
partition nvme/sdb/sdb3 3 "$data_id"
expect nvme 2
partition split/sda/sda2 2 "$root_id"
partition split/sdb/sdb3 3 "$data_id"
expect split 2
partition wrong/vda/vda1 1 "$root_id"
partition wrong/vda/vda3 3 "$data_id"
expect wrong 2
partition clone/vda/vda2 2 "$root_id"
partition clone/vda/vda3 3 "$data_id"
partition clone/vdb/vdb2 2 "$root_id"
partition clone/vdb/vdb3 3 "$data_id"
expect clone 2
CHECK
echo "Seven APFS initramfs archive, arguments and GPT selection passed."
