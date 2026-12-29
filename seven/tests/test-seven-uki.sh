#!/usr/bin/env bash
# Isolated OVMF smoke test. No host EFI access, network or persistent test keys.
# Usage: test-seven-uki.sh KERNEL-INSTALL [--build-only]
set -Eeuo pipefail
umask 077
ulimit -c 0
[[ $# == 1 || ( $# == 2 && $2 == --build-only ) ]] || exit 2
kernel=$(realpath "$1")
seven=$(cd "$(dirname "$0")/.." && pwd)
builder=$seven/scripts/seven-uki.sh
busybox=${SEVEN_BUSYBOX:-$(command -v busybox)}
code=${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.secboot.fd}
template=${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}
[[ -s "$kernel/seven-kernel" && -x "$busybox" && -s "$template" ]]
[[ $(stat -fc %T /dev/shm) == tmpfs ]] || { echo "O teste requer memória temporária." >&2; exit 2; }
work=$(mktemp -d /dev/shm/seven-uki-test.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
export TMPDIR=$work HOME=$work
cd "$work"
# A and B are independent image signers. The test platform has a separate
# management key. Only one signer belongs in the allow-list of each VM.
for key in platform A B; do
    openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 2 -subj "/CN=Seven UKI test $key/" \
        -keyout "$key.key" -out "$key.pem" 2>/dev/null
done
mkdir -p tree/{bin,dev,proc,sys,lib}
install -m755 "$busybox" tree/bin/busybox
for name in sh mount insmod cmp od poweroff; do ln -s busybox "tree/bin/$name"; done
if grep -Fxq 'CONFIG_EFIVAR_FS=m' "$kernel/kernel.config"; then
    cp "$kernel"/lib/modules/*/kernel/fs/efivarfs/efivarfs.ko tree/lib/
else
    grep -Fxq 'CONFIG_EFIVAR_FS=y' "$kernel/kernel.config"
fi
cat >tree/init <<'INIT'
#!/bin/sh
PATH=/bin
export PATH
mount -t devtmpfs devtmpfs /dev
exec </dev/console >/dev/console 2>&1
fail() { echo "SEVEN_UKI_GUEST_FAILED $1"; poweroff -f; }
mount -t proc proc /proc || fail proc
mount -t sysfs sysfs /sys || fail sysfs
if [ -f /lib/efivarfs.ko ]; then insmod /lib/efivarfs.ko || fail efivarfs; fi
vars=/sys/firmware/efi/efivars
mount -t efivarfs -o ro,nodev,nosuid,noexec efivarfs "$vars" || fail mount
guid=8be4df61-93ca-11d2-aa0d-00e098032b8c
# Read the attributes and value together. An offset read from efivarfs may
# behave differently from seeking in an ordinary file.
secure=$(od -An -tu1 "$vars/SecureBoot-$guid") || fail SecureBoot
setup=$(od -An -tu1 "$vars/SetupMode-$guid") || fail SetupMode
echo "SEVEN_UKI_EFIVARS SecureBoot=$secure SetupMode=$setup"
set -- $secure
[ "$#" = 5 ] && [ "$5" = 1 ] || fail SecureBoot
set -- $setup
[ "$#" = 5 ] && [ "$5" = 0 ] || fail SetupMode
cmp -s /proc/cmdline /lib/seven-apfs.cmdline || fail cmdline
read -r line </proc/cmdline || fail read
echo "SEVEN_UKI_GUEST_OK SecureBoot=1 SetupMode=0 cmdline=exact signer=${line##*=}"
poweroff -f
INIT
chmod 755 tree/init
archive() {
    (cd tree && find . -print0 | sort -z | cpio --quiet -0 -o -H newc --owner=0:0) | gzip -n >"$1"
}
archive missing.gz
if bash "$builder" "$kernel/seven-kernel" missing.gz A.key A.pem bad.efi bad.cer 2>reject.log; then
    echo "Falha ao recusar initramfs sem configuração." >&2
    exit 1
fi
grep -q 'seven-apfs.cmdline' reject.log
[[ ! -e bad.efi && ! -e bad.cer ]]
printf 'console=ttyS0\nunexpected=1\n' >tree/lib/seven-apfs.cmdline
archive multiline.gz
if bash "$builder" "$kernel/seven-kernel" multiline.gz A.key A.pem bad.efi bad.cer 2>reject.log; then
    echo "A linha de inicialização inválida foi aceita." >&2
    exit 1
fi
grep -q 'única linha' reject.log
[[ ! -e bad.efi && ! -e bad.cer ]]
for signer in A B; do
    printf 'console=ttyS0,115200 panic=-1 seven.uki.probe=%s\n' "$signer" >tree/lib/seven-apfs.cmdline
    archive "$signer.gz"
    bash "$builder" "$kernel/seven-kernel" "$signer.gz" "$signer.key" "$signer.pem" "$signer.efi" "$signer.cer"
    openssl x509 -inform der -in "$signer.cer" -outform PEM | cmp - "$signer.pem"
    virt-fw-vars -l ERROR --input "$template" --output "$signer.fd" \
        --enroll-cert platform.pem --no-microsoft --microsoft-kek none \
        --add-db 69a81ac6-7dc7-4985-9711-3e1bc16196a9 "$signer.pem" --secure-boot
done
if SEVEN_UKI_STUB="$kernel/seven-kernel" bash "$builder" "$kernel/seven-kernel" A.gz A.key A.pem bad.efi bad.cer 2>reject.log; then
    echo "Uma aplicação EFI sem systemd-stub foi aceita." >&2
    exit 1
fi
grep -Eq 'sdmagic|systemd-stub' reject.log
[[ ! -e bad.efi && ! -e bad.cer ]]
if sbverify --cert A.pem B.efi >/dev/null 2>&1 || sbverify --cert B.pem A.efi >/dev/null 2>&1; then
    echo "Assinatura aceita por certificado incorreto." >&2
    exit 1
fi
echo SEVEN_UKI_TWO_KEYS_OK
[[ ${2:-} != --build-only ]] || exit 0
for signer in A B; do
    truncate -s 48M "$signer.img"
    mformat -i "$signer.img" ::
    mmd -i "$signer.img" ::/EFI ::/EFI/BOOT
    mcopy -i "$signer.img" "$signer.efi" ::/EFI/BOOT/BOOTX64.EFI
done
# A is always first. A firmware store trusting only B must skip A and boot B.
for trusted in A B; do
    status=0
    timeout --kill-after=5s 110s qemu-system-x86_64 -nodefaults -no-reboot -nic none \
        -machine q35,smm=on,accel=tcg -cpu max -m 512 -smp 1 \
        -global driver=cfi.pflash01,property=secure,value=on \
        -drive "if=pflash,unit=0,format=raw,readonly=on,file=$code" \
        -drive "if=pflash,unit=1,format=raw,file=$trusted.fd" \
        -drive if=none,id=A,format=raw,readonly=on,file=A.img -device virtio-blk-pci,drive=A,bootindex=1 \
        -drive if=none,id=B,format=raw,readonly=on,file=B.img -device virtio-blk-pci,drive=B,bootindex=2 \
        -display none -monitor none -serial stdio >"$trusted.log" 2>&1 || status=$?
    if [[ $status != 0 ]] || ! grep -Fq "SEVEN_UKI_GUEST_OK SecureBoot=1 SetupMode=0 cmdline=exact signer=$trusted" "$trusted.log"; then
        grep -iE 'BdsDxe|denied|efi: |secure boot|Command line:|SEVEN_UKI_|panic' "$trusted.log" >&2 || :
        tail -40 "$trusted.log" >&2
        exit 1
    fi
    if [[ $trusted == B ]] && ! grep -Eq 'Access Denied|Security Violation' "$trusted.log"; then
        echo "O firmware não confirmou a recusa da primeira imagem." >&2
        exit 1
    fi
    grep -E 'SEVEN_UKI_(GUEST_OK|EFIVARS)|Secure boot enabled|Access Denied|Security Violation' "$trusted.log"
done
echo SEVEN_UKI_OVMF_OK
