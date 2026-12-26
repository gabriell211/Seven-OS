#!/usr/bin/env bash
set -Eeuo pipefail

if [ "$#" -ne 3 ]; then
    echo "usage: create-uefi-image.sh <buildroot-output> <seven-kernel> <seven-dir>" >&2
    exit 2
fi

BUILDROOT_OUT="$(cd "$1" && pwd)"
KERNEL="$(readlink -f "$2")"
SEVEN_DIR="$(cd "$3" && pwd)"
IMAGES="$BUILDROOT_OUT/images"
HOST="$BUILDROOT_OUT/host"
TMP="$BUILDROOT_OUT/genimage.tmp"

[ -x "$HOST/bin/genimage" ] || {
    echo "genimage was not built." >&2
    exit 1
}

[ -f "$IMAGES/rootfs.ext2" ] || {
    echo "rootfs.ext2 was not generated." >&2
    exit 1
}

[ -f "$IMAGES/efi-part/EFI/BOOT/bootx64.efi" ] || {
    echo "GRUB EFI image was not generated." >&2
    exit 1
}

cp "$KERNEL" "$IMAGES/seven-kernel"
board="$SEVEN_DIR/board/seven"
case "${SEVEN_ROOT_FS:-apfs}" in
    apfs)
        layout=apfs
        kernel_install="$(dirname "$KERNEL")"
        bash "$SEVEN_DIR/scripts/build-apfs-initramfs.sh" "$kernel_install/apfs.ko" "$IMAGES/seven-root.cpio.gz"
        bash "$SEVEN_DIR/scripts/populate-apfs.sh" "$kernel_install" "$IMAGES/rootfs.ext2" "$IMAGES/rootfs.apfs"
        rm -f "$IMAGES/seven-data.ext4"
        truncate -s 512M "$IMAGES/seven-data.ext4"
        mke2fs -q -t ext4 -L SEVENDATA -m 0 -F "$IMAGES/seven-data.ext4"
        ;;
    ext4) layout=efi ;;
    *) echo "Invalid SEVEN_ROOT_FS" >&2; exit 2 ;;
esac
grub="$board/grub-$layout.cfg"
config="$board/genimage-$layout.cfg"
cp "$grub" "$IMAGES/efi-part/EFI/BOOT/grub.cfg"

rm -rf "$TMP"
rm -f "$IMAGES/seven-efi.vfat" "$IMAGES/seven-os.img"

export PATH="$HOST/bin:$HOST/sbin:$PATH"
"$HOST/bin/genimage" \
    --rootpath "$BUILDROOT_OUT/target" \
    --tmppath "$TMP" \
    --inputpath "$IMAGES" \
    --outputpath "$IMAGES" \
    --config "$config"

disk="$IMAGES/seven-os.img"
validate_partition() {
    local part=$1 key=$2 expected_type=$3 uuid type
    uuid="$(sfdisk --part-uuid "$disk" "$part")"
    type="$(sfdisk --part-type "$disk" "$part")"
    [[ -n "$uuid" && "${type,,}" == "$expected_type" &&
        "$(grep -Fc "$key=PARTUUID=${uuid,,} " "$grub")" == 3 ]] || {
        echo "Invalid GPT type or GRUB PARTUUID for partition $part." >&2
        exit 1
    }
}
if [[ "$layout" == apfs ]]; then
    validate_partition 2 root 7c3457ef-0000-11aa-aa11-00306543ecac
    validate_partition 3 seven.data 0fc63daf-8483-4772-8e79-3d69d8477de4
    [[ "$(grep -Fc 'initrd /seven-root.cpio.gz' "$grub")" == 3 ]]
else
    validate_partition 2 root 4f68bce3-e8cd-4db1-96e7-fbcaf984b709
fi
echo "[Seven] UEFI disk image: $disk"
