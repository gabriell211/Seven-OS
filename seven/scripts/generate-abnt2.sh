#!/usr/bin/env bash
# Rebuild the binary map used by BusyBox on the x86-64 early console.
# ckbcomp (console-setup), xkb-data and kbd/loadkeys, on a little-endian host.
set -euo pipefail
export LC_ALL=C
target="$(dirname "$0")/../board/seven/apfs/abnt2.bmap"
tmp=$(mktemp)
trap 'rm -f -- "$tmp"' EXIT
# The password editor accepts printable ASCII. Keep Latin-1 keys including Ç,
# dead keys and control sequences. Drop Unicode-only typographic symbols that
# the kernel binary map cannot represent in the VT's Latin key tables.
ckbcomp -model abnt2 -layout br -variant abnt2 |
    sed -E 's/\+?U\+([1-9a-fA-F][0-9a-fA-F]|[0-9a-fA-F][1-9a-fA-F])[0-9a-fA-F]{2}/VoidSymbol/g' |
    loadkeys -b > "$tmp"
[[ $(head -c 7 "$tmp") == bkeymap && $(stat -c %s "$tmp") == 33031 ]]
install -m 0644 "$tmp" "$target"
