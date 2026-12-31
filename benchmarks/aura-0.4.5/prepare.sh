#!/bin/bash
set -euo pipefail
os=$1
case "$os" in
seven) kernel=/boot/seven-kernel;rd=/boot/seven-initramfs.cpio.gz;;
mint) kernel=/casper/vmlinuz;rd=/casper/initrd.lz;;
ubuntu) kernel=/casper/vmlinuz;rd=/casper/initrd;;
*) exit 2;;esac
if [[ ! -s "$os.initrd" ]];then
    xorriso -osirrox on -indev "$os.iso" -extract "$kernel" "$os.kernel" -extract "$rd" "$os.initrd" -extract /boot/grub/grub.cfg "$os.grub"
fi
gcc -O2 -o graphics graphics.c -lm -ldl
gcc -O2 partida.c -o partida
chmod 755 init-wrap attach graphics partida guest.sh transaction.sh
chmod 644 bench.service
touch -d @1700000000 init-wrap attach graphics partida guest.sh transaction.sh bench.service
cp "$os.initrd" "$os.qa"
chmod 600 "$os.qa"
s=$(stat -c %s "$os.qa")
truncate -s "$(( (s+3)/4*4 ))" "$os.qa"
printf '%s\n' init-wrap attach graphics partida guest.sh transaction.sh bench.service |cpio --quiet --reproducible --owner=0:0 -o -H newc >>"$os.qa"
for dev in usb virtio;do
    if ! test -e "$dev.bin";then
        printf 'bench-%s\n' "$dev" > "$dev.bin"
        truncate -s 128M "$dev.bin"
    fi
    head -c4096 "$dev.bin" | sha256sum
done
sha256sum "$os.kernel" "$os.initrd" "$os.qa" graphics partida
