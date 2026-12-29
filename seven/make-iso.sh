#!/usr/bin/env bash
set -Eeuo pipefail

SEVEN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD_ROOT="${SEVEN_BUILD_DIR:-${SEVEN_DIR%/*}-build}"
IMAGES="$BUILD_ROOT/images"
OUTPUT="$IMAGES/seven-os-live.iso"
GRUB_DIR="${SEVEN_GRUB_EFI_DIR:-/usr/lib/grub/x86_64-efi}"
PC_DIR="${SEVEN_GRUB_PC_DIR:-/usr/lib/grub/i386-pc}"

die() { echo "[Seven ISO] $*" >&2; exit 1; }

# Buildroot configures host-grub2 with --with-platform=none. For the ISO we
# also need GRUB's x86_64 EFI modules, supplied by grub-efi-amd64-bin.
for tool in dd grub-mkrescue xorriso mformat mcopy sha256sum; do
    command -v "$tool" >/dev/null || die "Missing command: $tool"
done
for module in modinfo.sh linux.mod iso9660.mod normal.mod; do
    [[ -f "$GRUB_DIR/$module" ]] || die "Missing $GRUB_DIR/$module"
done
case "${SEVEN_LIVE_COMPRESSION:-gzip}" in
    gzip) initrd=seven-initramfs.cpio.gz ;;
    zstd) initrd=seven-initramfs.cpio.zst ;;
    *) die "Unsupported initramfs compression" ;;
esac
for file in seven-kernel "$initrd" seven-os.img seven-os.img.sha256; do
    [[ -s "$IMAGES/$file" ]] || die "Missing input: $file"
done

staging="$(mktemp -d "$BUILD_ROOT/iso.XXXXXXXX")"
trap 'rm -rf "$staging"' EXIT
mkdir -p "$staging/root/boot/grub" "$staging/root/seven"
# Use hard links under the same build root to avoid duplicating multi-GB files.
ln "$IMAGES/seven-kernel" "$IMAGES/$initrd" "$staging/root/boot/"
ln "$IMAGES"/seven-os.img{,.sha256} "$staging/root/seven/"
if [[ ${SEVEN_AB:-0} == 1 ]]; then
    ln "$IMAGES"/seven-{A.efi,B.efi,update.json,update.sig,db.cer} "$staging/root/seven/"
fi
sed "s/seven-initramfs[.]cpio[.]gz/$initrd/g" "$SEVEN_DIR/board/seven/grub-live.cfg" >"$staging/root/boot/grub/grub.cfg"
if [[ ${SEVEN_AB:-0} == 1 ]]; then
    # Keep tty1 for the graphical installer. Boot diagnostics stay available
    # on tty12. Maintenance belongs only to the separate recovery entry.
    sed -i -e 's/seven.recovery=1 systemd.unit=rescue.target/seven.recovery=1 systemd.unit=multi-user.target/' \
        -e 's/seven.setup=1 quiet/seven.setup=1 console=tty12 systemd.show_status=false systemd.mask=getty@tty1.service quiet/' \
        "$staging/root/boot/grub/grub.cfg"
fi
# A missing host font should not make locally built media unbootable.
font=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf
mono=/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf
if command -v grub-mkfont >/dev/null && [[ -s "$font" && -s "$mono" ]]; then
    theme="$staging/root/boot/grub/aura"
    mkdir -p "$theme"
    for size in 14 18 32; do
        grub-mkfont -s "$size" -r 0x20-0xff -o "$theme/$size.pf2" "$font"
    done
    grub-mkfont -s 14 -r 0x20-0xff,0x2500-0x257f -o "$theme/mono.pf2" "$mono"
    cp "$SEVEN_DIR/board/seven/aura-grub.txt" "$theme/theme.txt"
    cp "$SEVEN_DIR/board/seven/LICENSE.dejavu" "$theme/LICENSE.dejavu"
    cp "$SEVEN_DIR/package/seven-desktop/files/wallpapers/aura.jpg" "$theme/"
    # GRUB requires at least the center tile for a selection background.
    python3 - "$theme/focus_c.png" <<'PYTHON'
import struct, sys, zlib
def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
with open(sys.argv[1], "wb") as out:
    out.write(bytes.fromhex("89504e470d0a1a0a"))
    out.write(chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)))
    out.write(chunk(b"IDAT", zlib.compress(bytes.fromhex("001a3855"))))
    out.write(chunk(b"IEND", b""))
PYTHON
fi
(cd "$staging/root/seven" && sha256sum -c seven-os.img.sha256)

# Some BIOS implementations only inspect the first El Torito entry.
# grub-mkrescue -d selects a single platform and puts user options after EFI.
# Put the optical BIOS image first while preserving GRUB's EFI/GPT options.
rescue_args=()
if [[ -d "$PC_DIR" || -n ${SEVEN_GRUB_PC_DIR:-} ]]; then
    command -v grub-mkimage >/dev/null || die "Missing command: grub-mkimage"
    [[ -f "$PC_DIR/cdboot.img" ]] || die "Missing $PC_DIR/cdboot.img"
    # Stock GRUB 2.12 limits initrd placement to the first 896 MiB on BIOS.
    # Reserve space for the kernel and a 64 KiB gap below the address limit.
    if (( $(stat -c %s "$IMAGES/$initrd") > 768 * 1024 * 1024 )); then
        if [[ $(sha256sum "$PC_DIR/linux.mod" | cut -d' ' -f1) != d33957a47dc2783e542881092c6649205931754de2fc78911335bd80cbdecbb5 ]]; then
            bash "$SEVEN_DIR/scripts/grub-live/build.sh" "$staging/grub-pc"
            PC_DIR="$staging/grub-pc/pc/usr/lib/grub/i386-pc"
        fi
    fi
    grub-mkimage -O i386-pc-eltorito -d "$PC_DIR" -p /boot/grub \
        -o "$staging/root/boot/grub/bios.img" biosdisk iso9660 normal linux \
        configfile search search_fs_file part_gpt part_msdos vbe gfxterm \
        gfxmenu jpeg png video_bochs video_cirrus test echo font gfxterm_background
    rescue_args+=(--xorriso="$SEVEN_DIR/scripts/seven-xorriso")
else
    echo "[Seven ISO] EFI only. Install grub-pc-bin to enable BIOS Live boot." >&2
fi
grub-mkrescue "${rescue_args[@]}" -d "$GRUB_DIR" --fonts="" --themes="" --locales="" \
    -o - -volid SEVEN_OS -iso-level 3 "$staging/root" |
    dd of="$staging/live.iso" conv=sparse bs=64K iflag=fullblock status=none
report="$(xorriso -indev "stdio:$staging/live.iso" -report_el_torito plain 2>&1)"
grep -Eq 'El Torito boot img.*UEFI' <<< "$report" || die "ISO has no UEFI boot entry."
if (( ${#rescue_args[@]} )); then
    grep -Eq 'El Torito boot img *: +1 +BIOS +y' <<< "$report" || die "Missing primary BIOS boot entry"
fi
mv -f "$staging/live.iso" "$OUTPUT"
echo "[Seven ISO] Created: $OUTPUT"
