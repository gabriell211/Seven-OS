#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --check ]]; then
    echo "Uso: bash tools/lake.sh [--check]" >&2
    exit 2
fi
mkdir -p .local/lake
work=$(mktemp -d .local/lake/gerar.XXXXXXXX)
trap 'rm -f "$work/lake" "$work/lake.rgb"; rmdir "$work"' EXIT
export TMPDIR="$PWD/$work"
if command -v pkg-config >/dev/null && pkg-config --exists cairo; then
    read -ra libs <<<"$(pkg-config --cflags --libs cairo)"
    libs+=(-DGENESIS_HEADERS)
else
    libs=(-l:libcairo.so.2)
fi
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra tools/lake.c -o "$work/lake" "${libs[@]}"
"$work/lake" assets/lake.png >"$work/lake.rgb"
if [[ ${1:-} == --check ]]; then
    cmp "$work/lake.rgb" assets/lake.rgb
else
    chmod 0644 "$work/lake.rgb"
    mv -f "$work/lake.rgb" assets/lake.rgb
fi
sha256sum assets/lake.rgb
