#!/usr/bin/env bash
# Small offline disk-layout test. Use real genimage/GPT/FAT utilities and
# stand-ins for the APFS copy VM and the separately exercised UKI signer.
set -Eeuo pipefail
seven=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
export TMPDIR=$tmp
export SEVEN_PROTECTED=1 SEVEN_ROOT_FS=apfs
# Guard against a regression entering a real build or fetching sources.
(
    mkdir preflight
    ln -s "$(command -v dirname)" preflight/
    export JOBS=1 SEVEN_BUILD_DIR=$tmp/unused SEVEN_BUILD_ISO=1 SEVEN_LIVE_COMPRESSION=gzip
    unset SEVEN_CRYPT_ROOT SEVEN_VERITYSETUP SEVEN_UKI_CERT SEVEN_UKI_KEY
    reject_build() {
        if PATH=$tmp/preflight "$BASH" "$seven/build.sh" image >preflight.log 2>&1; then exit 1; fi
        grep -Fq "$1" preflight.log
    }
    SEVEN_PROTECTED= reject_build SEVEN_PROTECTED
    SEVEN_PROTECTED=no reject_build SEVEN_PROTECTED
    SEVEN_ROOT_FS=ext4 reject_build APFS
    SEVEN_LIVE_COMPRESSION=zstd reject_build gzip
    reject_build SEVEN_CRYPT_ROOT
    SEVEN_CRYPT_ROOT=$tmp reject_build SEVEN_VERITYSETUP
    SEVEN_CRYPT_ROOT=$tmp SEVEN_VERITYSETUP=true reject_build SEVEN_UKI_KEY
    [[ ! -d $SEVEN_BUILD_DIR ]]
    echo SEVEN_PROTECTED_PREFLIGHT_OK
)
export SEVEN_UKI_KEY=$tmp/mock-key SEVEN_UKI_CERT=$tmp/mock-cert
export SEVEN_CRYPT_ROOT=$tmp/crypt SEVEN_VERITYSETUP=$tmp/crypt/usr/sbin/veritysetup
mkdir -p br/{images/efi-part/EFI/BOOT,host/bin,target/etc/seven,target/usr/sbin} kernel \
    crypt/{usr/sbin,lib/x86_64-linux-gnu,lib64} src/{scripts,board/seven}
ln -s "$(command -v genimage)" br/host/bin/genimage
sed 's/size = 128M/size = 4M/' "$seven/board/seven/genimage-protected.cfg" >src/board/seven/genimage-protected.cfg
sed 's/size = 128M/size = 4M/' "$seven/board/seven/genimage-apfs.cfg" >src/board/seven/genimage-apfs.cfg
cp "$seven/board/seven/grub-apfs.cfg" src/board/seven
sed 's/truncate -s 512M/truncate -s 4M/' "$seven/scripts/create-uefi-image.sh" >create.sh
for f in crypt/usr/sbin/{cryptsetup,veritysetup} crypt/lib64/ld-linux-x86-64.so.2 br/target/usr/sbin/{cryptsetup,mkfs.ext4}; do
    printf '#!/bin/sh\nexit 91\n' >"$f"
    chmod 755 "$f"
done
echo mock >mock-key
echo mock >mock-cert
echo EFI >kernel/seven-kernel
printf 'CONFIG_%s=y\n' EFI_STUB EFIVAR_FS BLK_DEV_LOOP BLK_DEV_DM DM_CRYPT DM_VERITY \
    CRYPTO_AES CRYPTO_XTS CRYPTO_SHA256 LOCK_DOWN_KERNEL_FORCE_INTEGRITY MODULE_SIG_FORCE >kernel/kernel.config
touch br/target/etc/seven/encrypted-install
live() { (cd br/target; find . -print | cpio --quiet -o -H newc | gzip -n >../images/rootfs.cpio.gz); }
live
echo 'GRUB must stay out of this ESP' >br/images/efi-part/EFI/BOOT/bootx64.efi
echo 'not a boot menu' >br/images/efi-part/EFI/BOOT/grub.cfg
truncate -s 1M br/images/rootfs.ext2
cat >src/scripts/populate-apfs.sh <<'FIXTURE'
set -eu
cp "$2" "$3"
printf 'fixture\n' 1<>"$3"
FIXTURE
cat >src/scripts/build-apfs-initramfs.sh <<'FIXTURE'
set -eu
if [[ $# == 2 && $SEVEN_PROTECTED == 0 ]]; then
    echo legacy >"$2"
    exit
fi
test -s "$3"
mkdir -p lib
sha256sum < "$3" | cut -d' ' -f1 >lib/seven-apfs.sha256
echo 'root=PARTUUID=4e34a8f4-7ef0-48c8-b16a-860bd251e70a rootwait ro rootfstype=apfs seven.data=PARTUUID=913470cf-3cb8-461c-858e-d5d38b0e869b quiet' >lib/seven-apfs.cmdline
find lib -print | cpio --quiet -o -H newc | gzip -n >"$2"
if [[ -e mutate ]]; then printf 'changed' 1<>"$3"; fi
FIXTURE
cat >src/scripts/seven-uki.sh <<'FIXTURE'
set -eu
test -s "$1" && test -s "$2" && test -s "$3" && test -s "$4"
echo UKI >"$5"
echo PUBLIC >"$6"
FIXTURE
create() { bash create.sh "$tmp/br" "$tmp/kernel/seven-kernel" "$tmp/src"; }
reject() {
    if create >failure.log 2>&1; then echo "Accepted invalid layout: $1" >&2; exit 1; fi
    grep -q "$1" failure.log || { cat failure.log >&2; exit 1; }
}
SEVEN_PROTECTED=0 reject SEVEN_PROTECTED
SEVEN_ROOT_FS=ext4 reject APFS
SEVEN_UKI_KEY= reject SEVEN_UKI_KEY
SEVEN_UKI_CERT= reject SEVEN_UKI_CERT
SEVEN_CRYPT_ROOT= reject SEVEN_CRYPT_ROOT
SEVEN_VERITYSETUP= reject SEVEN_VERITYSETUP
unlink br/target/etc/seven/encrypted-install
reject encrypted-install
live
touch br/target/etc/seven/encrypted-install
reject 'CPIO Live'
live
sed -i '/CONFIG_MODULE_SIG_FORCE=/d' kernel/kernel.config
reject MODULE_SIG_FORCE
echo CONFIG_MODULE_SIG_FORCE=y >>kernel/kernel.config
for cmd in cryptsetup mkfs.ext4; do
    chmod 644 "br/target/usr/sbin/$cmd"
    reject "$cmd"
    chmod 755 "br/target/usr/sbin/$cmd"
done
[[ ! -e br/images/seven-os.img ]]
create >pack.log 2>&1 || { cat pack.log >&2; exit 1; }
grep -Fxq SEVEN_PROTECTED_DISK_OK pack.log
[[ $(cat br/images/seven-db.cer) == PUBLIC ]]
esp=br/images/seven-os.img@@1048576
[[ $(mtype -i "$esp" ::/EFI/BOOT/BOOTX64.EFI) == UKI ]]
if mtype -i "$esp" ::/EFI/BOOT/grub.cfg >/dev/null 2>&1; then exit 1; fi
touch mutate
reject 'APFS no disco'
# The unprotected APFS path still needs GRUB and the external initrd.
unlink br/target/etc/seven/encrypted-install
export SEVEN_PROTECTED=0
unset SEVEN_UKI_KEY SEVEN_UKI_CERT SEVEN_CRYPT_ROOT SEVEN_VERITYSETUP
create >legacy.log 2>&1 || { cat legacy.log >&2; exit 1; }
mtype -i "$esp" ::/EFI/BOOT/grub.cfg | cmp - src/board/seven/grub-apfs.cfg
[[ $(mtype -i "$esp" ::/seven-root.cpio.gz) == legacy ]]
echo SEVEN_UKI_IMAGE_LAYOUT_OK
