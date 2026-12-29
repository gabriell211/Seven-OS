#!/usr/bin/env bash
# Laboratório descartável. A única saída permanente é o que o operador salvar de stdout.
set +x
set -eo pipefail
if [[ $# != 1 ]]; then
    echo "Uso: bash run.sh <kernel-install>" >&2
    exit 2
fi
export K
K=$(realpath -e -- "$1")
shift
export REPO
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
: "${SEVEN_CRYPT_ROOT:?Informe o caminho absoluto das dependências do desbloqueio}"
export SEVEN_CRYPT_ROOT
SEVEN_CRYPT_ROOT=$(realpath -e -- "$SEVEN_CRYPT_ROOT")
export SEVEN_VERITYSETUP=${SEVEN_VERITYSETUP:-veritysetup}
export SEVEN_BUSYBOX=${SEVEN_BUSYBOX:-$(command -v busybox)}
export SEVEN_UKI_STUB=${SEVEN_UKI_STUB:-/usr/lib/systemd/boot/efi/linuxx64.efi.stub}
export OVMF_CODE=${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.secboot.fd}
export OVMF_VARS=${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}
export TMPDIR=${TMPDIR:-/dev/shm}
set -u
umask 077
ulimit -c 0
here=$(cd "$(dirname "$0")" && pwd)
scripts=$REPO/seven/scripts
[[ $# -eq 0 && -d $TMPDIR && $(stat -fc %T "$TMPDIR") == tmpfs ]] || exit 2
for file in "$K"/{kernel.config,seven-kernel,apfs.ko,apfs-tools/{mkapfs,apfsck}} \
    "$SEVEN_CRYPT_ROOT"/usr/sbin/{cryptsetup,veritysetup} "$SEVEN_BUSYBOX" \
    "$SEVEN_UKI_STUB" "$OVMF_CODE" "$OVMF_VARS"; do
    [[ -s $file ]] || { echo "Falta $(basename "$file")." >&2; exit 2; }
done
for option in EFIVAR_FS DM_CRYPT DM_VERITY BLK_DEV_LOOP SERIAL_8250_CONSOLE KEYBOARD_ATKBD; do
    grep -qx "CONFIG_$option=y" "$K/kernel.config" || { echo "Falta CONFIG_$option=y." >&2; exit 2; }
done
for tool in "$SEVEN_VERITYSETUP" openssl virt-fw-vars ukify sbverify sbsign mformat mmd mcopy mke2fs sfdisk \
    qemu-system-x86_64 cpio gzip python3; do command -v "$tool" >/dev/null; done
lab=$(mktemp -d "$TMPDIR/bootlab.XXXXXXXX")
trap 'rm -rf -- "$lab"' EXIT
export TMPDIR=$lab HOME=$lab XDG_CACHE_HOME=$lab/cache
cd "$lab"
trap 'echo "BOOTLAB_FAILED line=$LINENO" >&2' ERR
echo 'BOOTLAB_CREATE APFS'
mkdir -p tree/{dev,proc,sys,run,home/seven,etc,usr/bin,usr/sbin,usr/lib/systemd}
ln -s usr/bin tree/bin
ln -s usr/sbin tree/sbin
install -m 0755 "$SEVEN_BUSYBOX" tree/usr/bin/busybox
ln -s busybox tree/usr/bin/sh
ln -s /usr/lib/systemd/systemd tree/usr/sbin/init
install -m 0755 "$here/check-guest" tree/usr/lib/systemd/systemd
echo base >tree/etc/marker
echo seeded >tree/home/seven/seed
truncate -s 64M rootfs.ext2
mke2fs -q -F -t ext4 -d tree rootfs.ext2
bash "$scripts/populate-apfs.sh" "$K" rootfs.ext2 rootfs.apfs >populate.log 2>&1 || {
    grep -E '^(SEVEN_APFS_|\[Seven|/.*: error:)' populate.log >&2 || :
    exit 1
}
grep -q SEVEN_APFS_POPULATED populate.log
rm -f rootfs.ext2
bytes=$(stat -c %s rootfs.apfs)
(( bytes == 176 * 1048576 ))
sha256sum rootfs.apfs "$K"/{seven-kernel,apfs.ko} "$REPO/seven/board/seven/apfs/init" \
    | sed 's|  .*/|  |'
mapfile -t uuid < <(sed -n 's/.*partition-uuid = "\([^"]*\)".*/\1/p' \
    "$REPO/seven/board/seven/genimage-apfs.cfg")
# One disk, including the ESP. No loop, mount, mapper or physical device on the host.
truncate -s 308M disk.img
sfdisk -q disk.img <<LAYOUT
label: gpt
start=1MiB, size=64MiB, type=uefi
start=65MiB, size=176MiB, type=7c3457ef-0000-11aa-aa11-00306543ecac, uuid=${uuid[0]}
start=241MiB, size=64MiB, type=linux, uuid=${uuid[1]}
LAYOUT
dd if=rootfs.apfs of=disk.img bs=1M seek=65 conv=sparse,notrunc status=none
echo 'BOOTLAB_CREATE LUKS2'
# The one-time passphrase is absent from argv, the environment, the UKI and the test disk.
mkdir -p prep/{bin,dev,sys,proc,run,tmp}
cp -a "$SEVEN_CRYPT_ROOT"/. prep/
install -m 0755 "$SEVEN_BUSYBOX" prep/bin/busybox
install -m 0755 "$here/format-guest" prep/init
python3 -B - <<'PY'
from pathlib import Path
from secrets import choice
from string import ascii_lowercase
Path("prep/secret").write_bytes("".join(choice(ascii_lowercase) for _ in range(12)).encode()+b"2;[]")
PY
truncate -s 40M prep/clear.ext4
mke2fs -q -F -m 0 -L SEVENDATA -t ext4 prep/clear.ext4
(cd prep; find . -print0 | cpio --null -o -H newc --quiet --owner=0:0) | gzip -1 >prep.gz
timeout -k 5s 200s qemu-system-x86_64 -nodefaults -no-reboot -display none -monitor none \
    -serial file:format.log -nic none -machine q35,accel=tcg -cpu max -m 512 -smp 1 \
    -kernel "$K/seven-kernel" -initrd prep.gz -append 'console=ttyS0,115200 loglevel=3 panic=1' \
    -drive file=disk.img,format=raw,if=virtio
if ! grep -q SEVEN_LUKS_READY format.log; then
    grep -E 'SEVEN_LUKS_STEP [a-z0-9_-]+' -o format.log >&2 || :
    echo 'Falha ao criar o volume LUKS2 no convidado.' >&2
    exit 1
fi
echo 'SEVEN_LUKS_READY argon2id 8192KiB (TCG)'
mv prep/secret secret
rm -rf -- prep prep.gz
echo 'BOOTLAB_SIGN UKI'
bash "$scripts/build-apfs-initramfs.sh" "$K/apfs.ko" sealed.gz rootfs.apfs
for key in platform signer; do
    openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 2 -subj "/CN=Seven Bootlab $key/" \
        -keyout "$key.key" -out "$key.pem" 2>/dev/null
done
bash "$scripts/seven-uki.sh" "$K/seven-kernel" sealed.gz signer.key signer.pem boot.efi boot.cer
virt-fw-vars -l ERROR --input "$OVMF_VARS" --output template.fd \
    --enroll-cert platform.pem --no-microsoft --microsoft-kek none \
    --add-db 69a81ac6-7dc7-4985-9711-3e1bc16196a9 signer.pem --secure-boot
rm -f platform.key signer.key
truncate -s 64M esp.img
mformat -i esp.img -F ::
mmd -i esp.img ::/EFI ::/EFI/BOOT
mcopy -i esp.img boot.efi ::/EFI/BOOT/BOOTX64.EFI
dd if=esp.img of=disk.img bs=1M seek=1 conv=sparse,notrunc status=none
rm -f esp.img boot.efi sealed.gz
python3 -B -u "$here/boot.py"
echo SEVEN_BOOTLAB_ALL_OK
