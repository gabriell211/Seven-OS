#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --check ]]; then
    echo "Uso: bash tools/icons.sh [--check]" >&2
    exit 2
fi
mkdir -p .local/ico
work=$(mktemp -d .local/ico/gerar.XXXXXXXX)
trap 'rm -f "$work/icons" "$work/icones.bin"; rmdir "$work"' EXIT
export TMPDIR="$PWD/$work"
if command -v pkg-config >/dev/null && pkg-config --exists 'librsvg-2.0 >= 2.46' cairo gobject-2.0; then
    read -ra libs <<<"$(pkg-config --cflags --libs librsvg-2.0 cairo gobject-2.0)"
    libs+=(-DGENESIS_HEADERS)
else
    libs=(-l:librsvg-2.so.2 -l:libcairo.so.2 -l:libgobject-2.0.so.0 -l:libglib-2.0.so.0)
fi
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra tools/icons.c -o "$work/icons" "${libs[@]}"
"$work/icons" assets/icons >"$work/icones.bin"
if [[ ${1:-} == --check ]]; then
    cmp "$work/icones.bin" assets/icones.bin
else
    chmod 0644 "$work/icones.bin"
    mv -f "$work/icones.bin" assets/icones.bin
fi
sha256sum assets/icones.bin
