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
cp "$SEVEN_DIR/board/seven/grub-efi.cfg" "$IMAGES/efi-part/EFI/BOOT/grub.cfg"

rm -rf "$TMP"
rm -f "$IMAGES/seven-efi.vfat" "$IMAGES/seven-os.img"

export PATH="$HOST/bin:$HOST/sbin:$PATH"
"$HOST/bin/genimage" \
    --rootpath "$BUILDROOT_OUT/target" \
    --tmppath "$TMP" \
    --inputpath "$IMAGES" \
    --outputpath "$IMAGES" \
    --config "$SEVEN_DIR/board/seven/genimage-efi.cfg"

disk="$IMAGES/seven-os.img"
expected="$(sed -n 's/.*partition-uuid = "\([^"]*\)".*/\1/p' "$SEVEN_DIR/board/seven/genimage-efi.cfg")"
actual="$(sfdisk --part-uuid "$disk" 2)"
[[ -n "$expected" && "${actual,,}" == "$expected" ]] || {
    echo "Generated root PARTUUID does not match the GPT configuration." >&2
    exit 1
}
[[ "$(grep -Fc "root=PARTUUID=$expected " "$SEVEN_DIR/board/seven/grub-efi.cfg")" == 3 ]] ||
    { echo "GRUB and GPT disagree." >&2; exit 1; }
echo "[Seven] UEFI disk image: $disk"
