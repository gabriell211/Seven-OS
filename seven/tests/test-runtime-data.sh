#!/usr/bin/env bash
set -Eeuo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
check() { bash "$root/scripts/check-runtime-data.sh" "$tmp" "$@"; }
reject() {
    if check "${@:2}" 2>"$tmp/error"; then
        echo "Accepted missing runtime file: $1" >&2
        exit 1
    fi
    grep -Fq "/$1" "$tmp/error"
}
wine=usr/share/wine/nls
xkb=usr/share/X11/xkb
mkdir -p "$tmp/$wine" "$tmp/$xkb"/{rules,keycodes,types,compat,symbols}
reject "$wine/l_intl.nls" wine
for table in l_intl locale sortdefault normnfc c_1252 c_437 c_850; do
    echo data > "$tmp/$wine/$table.nls"
done
check wine
reject "$xkb/rules/evdev"
for file in rules/evdev keycodes/evdev types/complete compat/complete symbols/{pc,br,us}; do
    echo data > "$tmp/$xkb/$file"
done
check
: > "$tmp/$xkb/symbols/br"
reject "$xkb/symbols/br"
rm "$tmp/$wine/l_intl.nls"
reject "$wine/l_intl.nls"
echo "Wine and keyboard data checks: PASS"
