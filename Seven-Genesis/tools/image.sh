#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 022
dest=${GENESIS_OUT:-out}
resolution=${GENESIS_RESOLUTION:-1024x768}
case "$resolution" in
    800x600|1024x768|1280x720|1280x800|1366x768) ;;
    *) printf 'Resolução não suportada: %s\n' "$resolution" >&2; exit 2 ;;
esac
mkdir -p "$dest"
(cd boot/limine && sha256sum -c SHA256SUMS)
if [[ -n ${GENESIS_KERNEL:-} ]]; then
    elf=$GENESIS_KERNEL
else
    bash tools/kernel.sh build
    elf=${CARGO_TARGET_DIR:-target}/x86_64-genesis/release/seven-genesis
fi
# A cópia da ISO não precisa das tabelas de nomes do depurador.
# Conservar intacto o ELF de desenvolvimento no diretório de compilação.
strip --strip-all -o "$dest/genesis.elf" "$elf"
chmod 0644 "$dest/genesis.elf"
# ISO óptica, sem tabela de partições de disco rígido.
root=$(mktemp -d "$dest"/iso.XXXXXXXX)
trap 'rm -rf -- "$root"' EXIT
mkdir -p "$root"/{Seven/{Nucleo,Aplicativos,Inicio},EFI/BOOT}
cp "$dest/genesis.elf" "$root/Seven/Nucleo/Genesis.elf"
cp "${GENESIS_ELF:-tests/linux/saida.elf}" "$root/Seven/Aplicativos/teste.elf"
cp "${GENESIS_PE:-tests/windows/saida.exe}" "$root/Seven/Aplicativos/teste.exe"
cp "${GENESIS_APK:-tests/android/saida.apk}" "$root/Seven/Aplicativos/teste.apk"
sed -E "s/^([[:space:]]*resolution:).*/\1 ${resolution}x32/" boot/limine.conf > "$root/limine.conf"
grep -Eq "^[[:space:]]*resolution: ${resolution}x32$" "$root/limine.conf"
cp boot/limine/limine-*-cd.bin boot/limine/LICENSE "$root/Seven/Inicio/"
cp boot/limine/limine-bios.sys "$root/"
cp drivers/COPYING-MIT "$root/"
cp third_party/AVISOS.txt "$root/"
if [[ -f assets/FONT-LICENSE ]]; then
    cp assets/FONT-LICENSE "$root/"
fi
cp boot/limine/BOOTX64.EFI "$root/EFI/BOOT/"
# Gere o disco antes de identificar a mídia óptica como instalador.
if [[ ${GENESIS_INSTALLER:-1} == 1 ]]; then
    python3 -B tools/install_image.py "$root" "$root/sistema.raw"
    mv "$root/Seven/Nucleo" "$root/Seven/Instalacao"
    sed -i 's|/Seven/Nucleo/Genesis.elf|/Seven/Instalacao/Genesis.elf|' "$root/limine.conf"
    grep -Fqx '    path: boot():/Seven/Instalacao/Genesis.elf' "$root/limine.conf"
    python3 -B tools/load_image.py "$root/sistema.raw" "$root/Seven/Instalacao/Genesis.elf" "$root/Seven/Instalacao/instalar.bin"
    if [[ ${GENESIS_LAB:-0} == 0 ]]; then
        # O temporário pertence à árvore exclusiva descartada antes do xorriso.
        stage="$root/modelo"
        mkdir "$stage"
        zstd -dq tests/zfs/genesis.raw.zst -o "$stage/genesis.raw"
        (cd "$stage" && sha256sum --quiet -c "$OLDPWD/tests/zfs/raw.sha256")
        zstd -dq assets/dados/pessoas.raw.zst -o "$stage/pessoas.raw"
        (cd "$stage" && sha256sum --quiet -c "$OLDPWD/assets/dados/raw.sha256")
        python3 -B tools/seven_disk.py laboratorio --dados "$stage/pessoas.raw" --kernel "$dest/genesis.elf" \
            --zfs "$stage/genesis.raw" --saida "$stage/sistema-gpt.raw" >"$stage/plano-gpt.json"
        module="$root/Seven/Instalacao/instalar.bin"
        python3 -B tools/pack_gpt.py "$module" "$stage/sistema-gpt.raw" "$dest/genesis.elf" "$stage/v3.bin"
        mv -- "$stage/v3.bin" "$module"
        mv -- "$stage/sistema-gpt.raw" "$stage/plano-gpt.json" "$dest/"
        rm -- "$stage/genesis.raw" "$stage/pessoas.raw"
        rmdir -- "$stage"
    fi
    printf '    module_path: boot():/Seven/Instalacao/instalar.bin\n' >> "$root/limine.conf"
    mv -- "$root/sistema.raw" "$dest/sistema.raw"
fi
xorriso -as mkisofs -quiet -V SEVEN_GENESIS -R -J \
    -b Seven/Inicio/limine-bios-cd.bin -no-emul-boot -boot-load-size 4 \
    -boot-info-table --efi-boot Seven/Inicio/limine-uefi-cd.bin \
    -efi-boot-part --efi-boot-image --protective-msdos-label \
    -o "$dest/seven-genesis.iso" "$root"
(cd "$dest" && sha256sum genesis.elf seven-genesis.iso >SHA256SUMS)
if [[ ${GENESIS_INSTALLER:-1} == 1 ]]; then
    (cd "$dest" && sha256sum sistema.raw >>SHA256SUMS)
    if [[ ${GENESIS_LAB:-0} == 0 ]]; then
        (cd "$dest" && sha256sum sistema-gpt.raw plano-gpt.json >>SHA256SUMS)
    fi
fi
