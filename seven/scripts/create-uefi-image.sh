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
TARGET="$BUILDROOT_OUT/target"
input=$IMAGES
protected=${SEVEN_PROTECTED-0}
marker=$TARGET/etc/seven/encrypted-install
kernel_install="$(dirname "$KERNEL")"
die() { echo "[Seven] $*" >&2; exit 1; }

[ -x "$HOST/bin/genimage" ] || {
    echo "genimage was not built." >&2
    exit 1
}

[ -f "$IMAGES/rootfs.ext2" ] || {
    echo "rootfs.ext2 was not generated." >&2
    exit 1
}

case "$protected" in
    0)
        [[ ! -e $marker && ! -L $marker ]] || die "A mídia protegida exige SEVEN_PROTECTED=1."
        [[ -f $IMAGES/efi-part/EFI/BOOT/bootx64.efi ]] || die "GRUB EFI image was not generated."
        ;;
    1)
        [[ ${SEVEN_ROOT_FS:-apfs} == apfs ]] || die "A instalação protegida exige APFS."
        [[ -f $marker && ! -L $marker ]] || die "A mídia não contém o marcador encrypted-install."
        for tool in cryptsetup mkfs.ext4; do
            for path in "$TARGET/usr/sbin/$tool" "$TARGET/usr/bin/$tool"; do
                if [[ -f $path && -x $path && $(realpath -e "$path") == "$TARGET/"* ]]; then
                    continue 2
                fi
            done
            die "Ferramenta ausente na mídia Live: $tool"
        done
        # Check the actual Live archive too. A stale CPIO without the marker
        # would route the user through the installer for unencrypted disks.
        gzip -dc "$IMAGES/rootfs.cpio.gz" | cpio --quiet -it | awk '
            { sub(/^\.\//, "") }
            $0 == "etc/seven/encrypted-install" { marker++ }
            /^usr\/(sbin|bin)\/cryptsetup$/ { crypt++ }
            /^usr\/(sbin|bin)\/mkfs[.]ext4$/ { mkfs++ }
            END { exit !(marker == 1 && crypt && mkfs) }
        ' || die "O CPIO Live não contém o instalador protegido completo."
        for flag in EFI_STUB EFIVAR_FS BLK_DEV_LOOP BLK_DEV_DM DM_CRYPT DM_VERITY \
            CRYPTO_AES CRYPTO_XTS CRYPTO_SHA256 LOCK_DOWN_KERNEL_FORCE_INTEGRITY MODULE_SIG_FORCE; do
            grep -Fxq "CONFIG_$flag=y" "$kernel_install/kernel.config" ||
                die "A inicialização protegida exige CONFIG_$flag=y."
        done
        [[ -d ${SEVEN_CRYPT_ROOT:-} && -n ${SEVEN_VERITYSETUP:-} ]] ||
            die "Defina SEVEN_CRYPT_ROOT e SEVEN_VERITYSETUP."
        command -v "$SEVEN_VERITYSETUP" >/dev/null || die "O veritysetup de compilação está indisponível."
        crypt=$(realpath -e -- "$SEVEN_CRYPT_ROOT")
        [[ $crypt != / && -d $crypt/lib/x86_64-linux-gnu &&
            -x $crypt/lib64/ld-linux-x86-64.so.2 && -x $crypt/usr/sbin/cryptsetup &&
            -x $crypt/usr/sbin/veritysetup ]] || die "Árvore de criptografia incompleta."
        [[ -s ${SEVEN_UKI_KEY:-} && -s ${SEVEN_UKI_CERT:-} ]] ||
            die "Defina SEVEN_UKI_KEY e SEVEN_UKI_CERT."
        key=$(realpath -e -- "$SEVEN_UKI_KEY")
        export -n SEVEN_UKI_KEY
        [[ $key != "$crypt/"* && $key != "$BUILDROOT_OUT/"* ]] ||
            die "Guarde a chave privada fora da árvore da imagem."
        # Keep the legacy EFI tree completely outside genimage's inputs.
        input=$(mktemp -d "$IMAGES/.protected.XXXXXXXX")
        trap 'rm -rf -- "$input"' EXIT
        mkdir -p "$input/signed/EFI/BOOT"
        ;;
    *) die "SEVEN_PROTECTED deve ser 0 ou 1." ;;
esac

cp "$KERNEL" "$IMAGES/seven-kernel"
board="$SEVEN_DIR/board/seven"
case "${SEVEN_ROOT_FS:-apfs}" in
    apfs)
        layout=apfs
        bash "$SEVEN_DIR/scripts/populate-apfs.sh" "$kernel_install" "$IMAGES/rootfs.ext2" "$IMAGES/rootfs.apfs"
        initrd=$IMAGES/seven-root.cpio.gz
        args=("$kernel_install/apfs.ko" "$initrd")
        if (( protected )); then
            # Measure exactly the final APFS bytes, then sign the tree, root
            # hash and boot policy together with the kernel in one UKI.
            layout=protected
            args+=("$IMAGES/rootfs.apfs")
        fi
        bash "$SEVEN_DIR/scripts/build-apfs-initramfs.sh" "${args[@]}"
        if (( protected )); then
            uki=$input/signed/EFI/BOOT/BOOTX64.EFI
            bash "$SEVEN_DIR/scripts/seven-uki.sh" "$KERNEL" "$initrd" \
                "$key" "$SEVEN_UKI_CERT" "$uki" "$input/seven-db.cer"
            ln -s "$IMAGES/rootfs.apfs" "$input/rootfs.apfs"
            ln -s "$IMAGES/seven-data.ext4" "$input/seven-data.ext4"
        fi
        # The Live installer expands this empty partition and formats it as
        # LUKS2 with the owner's passphrase before creating the inner ext4.
        rm -f "$IMAGES/seven-data.ext4"
        truncate -s 512M "$IMAGES/seven-data.ext4"
        mke2fs -q -t ext4 -L SEVENDATA -m 0 -F "$IMAGES/seven-data.ext4"
        ;;
    ext4) layout=efi ;;
    *) echo "Invalid SEVEN_ROOT_FS" >&2; exit 2 ;;
esac
config="$board/genimage-$layout.cfg"
if (( ! protected )); then
    grub="$board/grub-$layout.cfg"
    cp "$grub" "$IMAGES/efi-part/EFI/BOOT/grub.cfg"
fi

rm -rf "$TMP"
rm -f "$IMAGES/seven-efi.vfat" "$IMAGES/seven-os.img"

export PATH="$HOST/bin:$HOST/sbin:$PATH"
"$HOST/bin/genimage" \
    --rootpath "$BUILDROOT_OUT/target" \
    --tmppath "$TMP" \
    --inputpath "$input" \
    --outputpath "$IMAGES" \
    --config "$config"

disk="$IMAGES/seven-os.img"
validate_partition() {
    local part=$1 key=$2 expected_type=$3 uuid type
    uuid="$(sfdisk --part-uuid "$disk" "$part")"
    type="$(sfdisk --part-type "$disk" "$part")"
    [[ -n $uuid && ${type,,} == "$expected_type" ]] || die "Invalid GPT type or UUID for partition $part."
    if (( protected )); then
        [[ " $cmdline " == *" $key=PARTUUID=${uuid,,} "* ]] ||
            die "O identificador da partição $part diverge da configuração assinada."
    else
        [[ $(grep -Fc "$key=PARTUUID=${uuid,,} " "$grub") == 3 ]] ||
            die "Invalid GRUB PARTUUID for partition $part."
    fi
}
if (( protected )); then
    cmdline=$(gzip -dc "$initrd" | cpio --quiet -i --to-stdout lib/seven-apfs.cmdline)
    esp="$disk@@1048576"
    files=$(mdir -i "$esp" -b -s ::/ | sed '/\/$/d')
    [[ ${files^^} == ::/EFI/BOOT/BOOTX64.EFI ]] || die "Conteúdo inesperado na partição EFI."
    mcopy -i "$esp" ::/EFI/BOOT/BOOTX64.EFI - | cmp - "$uki"
    # An aligned or truncated p2 would be rejected by the protected initramfs.
    expected=$(gzip -dc "$initrd" | cpio --quiet -i --to-stdout lib/seven-apfs.sha256)
    sfdisk --json "$disk" | python3 -c '
import hashlib, json, sys
table = json.load(sys.stdin)["partitiontable"]
part = table["partitions"][1]
sector = table["sectorsize"]
length = part["size"] * sector
digest = hashlib.sha256()
with open(sys.argv[1], "rb") as disk:
    disk.seek(part["start"] * sector)
    while length:
        block = disk.read(min(length, 4 * 1024 * 1024))
        if not block:
            sys.exit("Partição APFS truncada.")
        digest.update(block)
        length -= len(block)
if digest.hexdigest() != sys.argv[2]:
    sys.exit("O APFS no disco diverge da imagem assinada.")
' "$disk" "$expected"
fi
if [[ "$layout" == apfs || "$layout" == protected ]]; then
    validate_partition 2 root 7c3457ef-0000-11aa-aa11-00306543ecac
    validate_partition 3 seven.data 0fc63daf-8483-4772-8e79-3d69d8477de4
    if (( protected )); then
        install -m 0644 "$input/seven-db.cer" "$IMAGES/seven-db.cer"
        echo SEVEN_PROTECTED_DISK_OK
    else
        [[ "$(grep -Fc 'initrd /seven-root.cpio.gz' "$grub")" == 3 ]]
    fi
else
    validate_partition 2 root 4f68bce3-e8cd-4db1-96e7-fbcaf984b709
fi
echo "[Seven] UEFI disk image: $disk"
