#!/usr/bin/env bash
# Uso na raiz do repositório: bash tools/orbit_icons.sh [--check]
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --check ]]; then
    echo "Uso: bash tools/orbit_icons.sh [--check]" >&2
    exit 2
fi
mkdir -p .local/orbit
work=$(mktemp -d .local/orbit/gerar.XXXXXXXX)
trap 'rm -f "$work/raster" "$work/orbit.bin"; rmdir "$work"' EXIT
export TMPDIR="$PWD/$work"
if command -v pkg-config >/dev/null && pkg-config --exists 'librsvg-2.0 >= 2.46' cairo gobject-2.0; then
    read -ra libs <<<"$(pkg-config --cflags --libs librsvg-2.0 cairo gobject-2.0)"
    libs+=(-DGENESIS_HEADERS)
else
    libs=(-l:librsvg-2.so.2 -l:libcairo.so.2 -l:libgobject-2.0.so.0 -l:libglib-2.0.so.0)
fi
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra tools/orbit_icons.c -o "$work/raster" "${libs[@]}"
"$work/raster" > "$work/orbit.bin"
if [[ ${1:-} == --check ]]; then
    cmp "$work/orbit.bin" assets/orbit.bin
else
    chmod 0644 "$work/orbit.bin"
    mv -f "$work/orbit.bin" assets/orbit.bin
fi
sha256sum assets/orbit.bin
