#!/usr/bin/env bash
# Assemble the installed FAT32 volume without mounting or modifying host disks.
set -Eeuo pipefail
umask 077
dir=${1:?Diretório de imagens}
boot=${SEVEN_SYSTEMD_BOOT:-/usr/lib/systemd/boot/efi/systemd-bootx64.efi}
: "${SEVEN_UKI_KEY:?}" "${SEVEN_UKI_CERT:?}"
[[ -s $boot && -s $dir/seven-A.efi && ! -e $dir/seven-efi.vfat ]]
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
sbverify --cert "$SEVEN_UKI_CERT" "$dir/seven-A.efi"
sbsign --cert "$SEVEN_UKI_CERT" --key "$SEVEN_UKI_KEY" --output "$tmp/boot.efi" "$boot"
sbverify --cert "$SEVEN_UKI_CERT" "$tmp/boot.efi"
cat >"$tmp/loader.conf" <<'CONF'
default seven-*.conf
timeout 0
editor no
auto-entries no
auto-firmware no
console-mode keep
CONF
cat >"$tmp/seven-00000001-a.conf" <<'CONF'
title Seven OS (A)
sort-key seven
version 00000001
efi /EFI/Seven/seven-A.efi
CONF
img=$dir/seven-efi.vfat
truncate -s 512M "$img"
mformat -i "$img" -F -v SEVENEFI ::
mmd -i "$img" ::/EFI ::/EFI/BOOT ::/EFI/Seven ::/loader ::/loader/entries
copy() {
    mcopy -i "$img" "$1" "::/$2"
    mtype -i "$img" "::/$2" | cmp - "$1"
}
copy "$tmp/boot.efi" EFI/BOOT/BOOTX64.EFI
copy "$dir/seven-A.efi" EFI/Seven/seven-A.efi
openssl x509 -in "$SEVEN_UKI_CERT" -outform der -out "$tmp/seven-A.cer"
copy "$tmp/seven-A.cer" EFI/Seven/seven-A.cer
copy "$tmp/loader.conf" loader/loader.conf
copy "$tmp/seven-00000001-a.conf" loader/entries/seven-00000001-a.conf
[[ $(dd if="$img" bs=1 skip=82 count=5 status=none) == FAT32 ]]
