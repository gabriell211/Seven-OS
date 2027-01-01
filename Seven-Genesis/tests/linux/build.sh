#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p ../../.local/linux
tmp=$(mktemp -d ../../.local/linux/tmp.XXXXXXXX)
trap 'rm -f "$tmp/prova.o" "$tmp/normal.o"; rmdir "$tmp"' EXIT
for variant in prova saida; do
    set --
    if [ "$variant" = saida ]; then set -- --defsym SAIDA=1; fi
    as --64 "$@" -o "$tmp/prova.o" prova.s
ld -m elf_x86_64 -static --build-id=none -z noexecstack -z nosectionheader \
    -z max-page-size=4096 -s -T prova.ld -o "$variant.elf" "$tmp/prova.o"
chmod 0644 "$variant.elf"
done

# Layout convencional com seções. Sem script de ligação nem flags especiais.
as --64 -o "$tmp/normal.o" normal.s
ld -m elf_x86_64 -o normal.elf "$tmp/normal.o"
chmod 0644 normal.elf
