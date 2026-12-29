#!/usr/bin/env bash
# Build an installation payload, never take a block device as output.
set -Eeuo pipefail
cd "${1:?Indique uma pasta de imagens nova}"
disk=seven-os.img
[[ ! -e $disk && ! -L $disk && ! -e $disk.sha256 && ! -L $disk.sha256 ]]
[[ $(stat -c %s seven-efi.vfat) == 536870912 ]]
bytes=$(stat -c %s rootfs.erofs)
(( bytes >= 8192 && bytes <= 4608 * 1024 * 1024 && bytes % 4096 == 0 ))
# 1 MiB initial alignment, ESP, two system slots, and 512 MiB to be expanded.
truncate -s 10242M "$disk"
sfdisk -q --no-reread --wipe never --wipe-partitions never "$disk" <<'GPT'
label: gpt
unit: sectors
first-lba: 2048

start=2048,     size=1048576, type=c12a7328-f81f-11d2-ba4b-00a0c93ec93b, name="esp"
start=1050624,  size=9437184, type=4f68bce3-e8cd-4db1-96e7-fbcaf984b709, uuid=4e34a8f4-7ef0-48c8-b16a-860bd251e70a, name="seven-a"
start=10487808, size=9437184, type=4f68bce3-e8cd-4db1-96e7-fbcaf984b709, uuid=9a400ca3-6530-490a-a6f0-9563fd7645b2, name="seven-b"
start=19924992, size=1048576, type=0fc63daf-8483-4772-8e79-3d69d8477de4, uuid=913470cf-3cb8-461c-858e-d5d38b0e869b, name="data"
GPT
copy_partition() {
    dd if="$1" of="$disk" bs=1M seek="$2" conv=sparse,notrunc,fsync status=none
    cmp -n "$(stat -c %s "$1")" "$1" "$disk" 0 "$(( $2 << 20 ))"
}
copy_partition seven-efi.vfat 1
copy_partition rootfs.erofs 513
sfdisk --verify "$disk"
sfdisk --json "$disk"
sha256sum "$disk" >"$disk.sha256"
