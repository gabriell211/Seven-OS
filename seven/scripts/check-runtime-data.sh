#!/usr/bin/env bash
set -Eeuo pipefail

target="${1:?Expected a Buildroot target directory}"
check() {
    local file
    for file in "$@"; do
        if [[ ! -f "$target/$file" || ! -s "$target/$file" ]]; then
            echo "[Seven] Missing or empty runtime file: /$file" >&2
            exit 1
        fi
    done
}

check usr/share/wine/nls/{l_intl,locale,sortdefault,normnfc,c_1252,c_437,c_850}.nls
# The intermediate Wine checkpoint can precede the final keyboard package.
if [[ "${2:-all}" != wine ]]; then
    check usr/share/X11/xkb/{rules/evdev,keycodes/evdev,types/complete,compat/complete,symbols/{pc,br,us}}
fi
