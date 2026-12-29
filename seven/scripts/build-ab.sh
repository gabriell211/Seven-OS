#!/usr/bin/env bash
# Builds the A/B variant from a dedicated, populated Seven userspace with
# final ownership, signed modules, setup binary, and the matching kernel.
set -Eeuo pipefail
umask 022
fail() { echo "[Seven A/B] $*" >&2; exit 1; }
seven=$(cd "$(dirname "$0")/.." && pwd)
: "${SEVEN_AB_ROOT:?Indique a árvore preparada do Seven OS}"
: "${SEVEN_BUILD_DIR:?Indique a pasta de saída}"
: "${SEVEN_UKI_CERT:?}" "${SEVEN_UKI_KEY:?}"
root=$(realpath -e "$SEVEN_AB_ROOT")
mkdir -p "$SEVEN_BUILD_DIR/images"
SEVEN_BUILD_DIR=$(realpath -e "$SEVEN_BUILD_DIR")
export SEVEN_BUILD_DIR
images=$SEVEN_BUILD_DIR/images
k=${SEVEN_KERNEL_INSTALL:-$SEVEN_BUILD_DIR/kernel-install}
[[ $root != / && $images != "$root"/* && $root != "$images" ]] || fail "Use uma árvore de origem separada."
[[ $(realpath -e "$SEVEN_UKI_KEY") != "$root"/* && $(realpath -e "$SEVEN_UKI_KEY") != "$images"/* ]] ||
    fail "Mantenha a chave privada fora das imagens e da origem."
[[ ! -e $images/rootfs.erofs && ! -L $images/rootfs.erofs && ! -e $images/seven-os.img ]] ||
    fail "Escolha uma pasta de imagens vazia."
grep -q '^ID=seven$' "$root/etc/os-release" || fail "Confira a pasta de origem."
for directory in etc usr/bin usr/sbin usr/lib usr/libexec usr/share opt; do
    [[ $(realpath -e "$root/$directory") == "$root"/* ]] || fail "Caminho de destino fora da origem."
done
for name in BTRFS_FS VFAT_FS EROFS_FS EROFS_FS_ZIP_ZSTD OVERLAY_FS BLK_DEV_DM BLK_DEV_LOOP \
            DM_CRYPT DM_VERITY CRYPTO_XTS CRYPTO_AES CRYPTO_SHA256 EFIVAR_FS EFI_STUB \
            MODULE_SIG_FORCE LOCK_DOWN_KERNEL_FORCE_INTEGRITY; do
    grep -qx "CONFIG_$name=y" "$k/kernel.config" || fail "Falta CONFIG_$name=y."
done
for file in usr/bin/{python3,openssl,sbverify,btrfs,seven-setup,seven-desktop,dd,mount,findmnt} \
            usr/sbin/{sfdisk,sgdisk,parted,mkfs.btrfs,blkid,cryptsetup,veritysetup}; do
    [[ -x $root/$file ]] || fail "Componente necessário ausente em /$file."
done
[[ $(stat -c %u "$root/home/seven") == 1000 && $(stat -c %u "$root") == 0 ]] ||
    fail "Ajuste os donos da origem antes de empacotar."
test -s "$root/usr/lib/modules/$(cat "$k/kernel.release")/modules.dep"
tools=$seven/package/seven-system-tools/files
for file in seven-install seven-catalog seven-snapshots seven-update; do
    install -Dm755 "$tools/$file" "$root/usr/bin/$file"
done
install -Dm755 "$tools/seven-maintenance" "$root/usr/libexec/seven-maintenance"
install -Dm755 "$seven/package/seven-setup/files/service/seven-installer" "$root/usr/libexec/seven-installer"
install -Dm644 "$seven/board/seven/apfs/abnt2.bmap" "$root/usr/share/seven/abnt2.bmap"
install -Dm644 "${SEVEN_CRYPT_ROOT:?}/usr/share/locale/pt_BR/LC_MESSAGES/cryptsetup.mo" \
    "$root/usr/share/locale/pt_BR/LC_MESSAGES/cryptsetup.mo"
mkdir -p "$root/opt/seven-apps" "$root/etc/systemd/system-generators"
# The installer and signed init own every mount, including the normally unmounted ESP.
ln -sfn /dev/null "$root/etc/systemd/system-generators/systemd-gpt-auto-generator"
for unit in seven-boot-confirm.service seven-maintenance.service seven-rescue.service; do
    group=multi-user
    [[ $unit != seven-boot-confirm.service ]] || group=graphical
    install -Dm644 "$tools/$unit" "$root/usr/lib/systemd/system/$unit"
    mkdir -p "$root/etc/systemd/system/$group.target.wants"
    ln -sfn "/usr/lib/systemd/system/$unit" "$root/etc/systemd/system/$group.target.wants/$unit"
done
install -Dm644 /dev/null "$root/etc/seven/ab-install"
install -Dm644 /dev/null "$root/etc/seven/encrypted-install"
openssl x509 -in "$SEVEN_UKI_CERT" -out "$root/etc/seven/release.pem"
openssl x509 -in "$SEVEN_UKI_CERT" -outform DER -out "$root/etc/seven/release.cer"
openssl x509 -in "$SEVEN_UKI_CERT" -pubkey -noout >"$root/etc/seven/release.pub"
install -m644 "$k/seven-kernel" "$images/seven-kernel"
mkfs.erofs --quiet --workers="${JOBS:-3}" -L SEVEN_OS_AB -C131072 -zzstd,level=12 "$images/rootfs.erofs" "$root"
dump.erofs --path=/home/seven "$images/rootfs.erofs" | grep -Eq 'Uid: +1000 ' || fail "Perfil com dono inválido."
if [[ ${SEVEN_AB_STAGE_ONLY:-0} != 1 ]]; then
    bash "$seven/scripts/build-ab-media.sh"
fi
