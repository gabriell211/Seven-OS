#!/usr/bin/env bash
set -Eeuo pipefail

SEVEN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD_ROOT="${SEVEN_BUILD_DIR:-${SEVEN_DIR%/*}-build}"
IMAGES="$BUILD_ROOT/images"
OUTPUT="$IMAGES/seven-os-live.iso"
GRUB_DIR="${SEVEN_GRUB_EFI_DIR:-/usr/lib/grub/x86_64-efi}"

die() { echo "[Seven ISO] $*" >&2; exit 1; }

# Buildroot configures host-grub2 with --with-platform=none. For the ISO we
# also need GRUB's x86_64 EFI modules, supplied by grub-efi-amd64-bin.
for tool in grub-mkrescue xorriso mformat mcopy sha256sum; do
    command -v "$tool" >/dev/null || die "Missing command: $tool"
done
for module in modinfo.sh linux.mod iso9660.mod normal.mod; do
    [[ -f "$GRUB_DIR/$module" ]] || die "Missing $GRUB_DIR/$module"
done
for file in seven-kernel seven-initramfs.cpio.gz seven-os.img seven-os.img.sha256; do
    [[ -s "$IMAGES/$file" ]] || die "Missing input: $file"
done

staging="$(mktemp -d "$BUILD_ROOT/iso.XXXXXXXX")"
trap 'rm -rf "$staging"' EXIT
mkdir -p "$staging/root/boot/grub" "$staging/root/seven"
# Use hard links under the same build root to avoid duplicating multi-GB files.
ln "$IMAGES"/{seven-kernel,seven-initramfs.cpio.gz} "$staging/root/boot/"
ln "$IMAGES"/seven-os.img{,.sha256} "$staging/root/seven/"
cp "$SEVEN_DIR/board/seven/grub-live.cfg" "$staging/root/boot/grub/grub.cfg"
(cd "$staging/root/seven" && sha256sum -c seven-os.img.sha256)

grub-mkrescue -d "$GRUB_DIR" --fonts="" --themes="" --locales="" \
    -o "$staging/live.iso" -volid SEVEN_OS -iso-level 3 "$staging/root"
report="$(xorriso -indev "$staging/live.iso" -report_el_torito plain 2>&1)"
grep -Eq 'El Torito boot img.*UEFI' <<< "$report" || die "ISO has no UEFI boot entry."
mv -f "$staging/live.iso" "$OUTPUT"
echo "[Seven ISO] Created: $OUTPUT"
