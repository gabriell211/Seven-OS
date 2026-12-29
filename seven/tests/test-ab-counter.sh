#!/usr/bin/env bash
# OVMF and two signed diagnostic UKIs. The guest deliberately never confirms B.
set -Eeuo pipefail
umask 077
here="$(cd "$(dirname "$0")/.." && pwd)"
: "${OVMF_CODE:?}" "${OVMF_VARS:?}" "${SEVEN_BUSYBOX:?}" "${SEVEN_TEST_KERNEL:?}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
export SEVEN_UKI_KEY=$work/test.key SEVEN_UKI_CERT=$work/test.pem
openssl req -new -newkey rsa:2048 -x509 -sha256 -days 1 -nodes -subj '/CN=Seven Boot Test/' \
    -keyout test.key -out test.pem 2>gen.log
virt-fw-vars -l ERROR --input "$OVMF_VARS" --output vars.fd --enroll-cert test.pem --no-microsoft \
    --microsoft-kek none --add-db 69a81ac6-7dc7-4985-9711-3e1bc16196a9 test.pem --secure-boot
mkdir -p init/{bin,dev,lib}
install -m755 "$SEVEN_BUSYBOX" init/bin/busybox
for slot in A B; do
    printf '%s\n' 'console=ttyS0,115200 loglevel=3 panic=-1' >init/lib/seven-ab.cmdline
    cat >init/init <<GUEST
#!/bin/busybox sh
/bin/busybox mount -t devtmpfs devtmpfs /dev
echo "SEVEN_COUNTER_$slot" > /dev/ttyS0
/bin/busybox poweroff -f
GUEST
    chmod 755 init/init
    (cd init;find . -print0 | cpio --null --quiet --owner=0:0 -o -H newc) |gzip -1 >init.gz
    bash "$here/scripts/seven-uki.sh" "$SEVEN_TEST_KERNEL" init.gz test.key test.pem "seven-$slot.efi" "$slot.cer"
done
bash "$here/scripts/seven-ab-esp.sh" .
sed -e 's/seven-A/seven-B/' -e 's/(A)/(B)/' -e 's/00000001/00000002/' \
    < <(mtype -i seven-efi.vfat ::/loader/entries/seven-00000001-a.conf) >entry
mcopy -i seven-efi.vfat seven-B.efi ::/EFI/Seven/
mcopy -i seven-efi.vfat entry ::/loader/entries/seven-00000002-b+3.conf
truncate -s 515M disk
printf 'label: gpt\nstart=2048,size=1048576,type=uefi\n' | sfdisk -q disk
dd if=seven-efi.vfat of=disk bs=1M seek=1 conv=sparse,notrunc status=none
for expect in B B B A; do
    echo "Esperado $expect"
    status=0
    timeout -k 3 95 qemu-system-x86_64 -accel tcg -cpu max -m 640 -machine q35,smm=on \
       -global driver=cfi.pflash01,property=secure,value=on -no-reboot -display none -nic none \
       -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE" -drive if=pflash,format=raw,file=vars.fd \
       -drive file=disk,format=raw,if=virtio -serial file:out -monitor none || status=$?
    tail -c 430 out
    mdir -i disk@@1048576 -b ::/loader/entries
    [[ $status == 0 ]] && grep -q "SEVEN_COUNTER_$expect" out || exit 1
done
echo SEVEN_AB_COUNTER_OK
