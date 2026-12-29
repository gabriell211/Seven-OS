#!/usr/bin/env bash
# Sign the installed-system UKI only. No keys are made here and no host
# firmware variable, boot entry or filesystem on the EFI partition is changed.
set -Eeuo pipefail
umask 077

die() { echo "[Seven UKI] $*" >&2; exit 1; }
[[ $# == 6 ]] || die "Uso: seven-uki.sh KERNEL INITRAMFS.CPIO.GZ CHAVE.PEM CERTIFICADO.PEM SAIDA.EFI SAIDA.CER"
kernel=$1 initrd=$2 key=$3 cert=$4 image=$5 public=$6
stub=${SEVEN_UKI_STUB:-/usr/lib/systemd/boot/efi/linuxx64.efi.stub}
ukify=${SEVEN_UKIFY:-ukify}
check=$(dirname "$(realpath "$0")")/seven-uki-check.py
for tool in "$ukify" python3 openssl sbsign sbverify; do
    command -v "$tool" >/dev/null || die "Ferramenta ausente: $tool"
done
for input in "$kernel" "$initrd" "$key" "$cert" "$stub" "$check"; do
    [[ -f $input && -r $input && -s $input ]] || die "Arquivo de entrada ausente ou vazio."
done
[[ $(stat -Lc %u "$key") == "$EUID" && $((8#$(stat -Lc %a "$key") & 077)) == 0 ]] ||
    die "A chave privada deve pertencer ao usuário atual e ser acessível somente por ele."
for output in "$image" "$public"; do
    [[ -n $output && ! -e $output && ! -L $output ]] ||
        die "Use arquivos de saída novos."
done
[[ $(realpath -m "$image") != "$(realpath -m "$public")" ]] || die "As saídas devem ser distintas."

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
openssl x509 -in "$cert" -checkend 0 -noout >/dev/null || die "Certificado inválido ou vencido."
openssl x509 -in "$cert" -outform DER -out "$tmp/db.cer"
python3 -B "$check" extract "$stub" "$initrd" "$tmp/cmdline"
printf '%s\n' 'ID=seven' 'NAME="Seven OS"' 'PRETTY_NAME="Seven OS"' >"$tmp/os-release"
# Never import the build host's os-release, command line or default ukify config.
"$ukify" build --config=/dev/null --stub="$stub" --linux="$kernel" --initrd="$initrd" \
    --cmdline="@$tmp/cmdline" --os-release="@$tmp/os-release" --output="$tmp/unsigned.efi"
sbsign --key "$key" --cert "$cert" --output "$tmp/signed.efi" "$tmp/unsigned.efi"
sbverify --cert "$cert" "$tmp/signed.efi"
python3 -B "$check" verify "$tmp/signed.efi" "$kernel" "$initrd" "$tmp/cmdline"
# Publish only verified artifacts, never overwrite a key or an existing image.
( set -C; cat "$tmp/db.cer" >"$public"; cat "$tmp/signed.efi" >"$image" )
cmp "$tmp/db.cer" "$public"
cmp "$tmp/signed.efi" "$image"
echo "SEVEN_UKI_SIGNED_OK"
