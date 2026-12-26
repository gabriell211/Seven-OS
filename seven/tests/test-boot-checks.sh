#!/usr/bin/env bash
set -Eeuo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export SEVEN_BUILD_DIR="$tmp"
check() { bash "$here/test-boot.sh" --check-log "$tmp/log" "$1" "$2"; }
reject() {
    if check "$@"; then echo "Unexpected boot success: $*" >&2; exit 1; fi
}
echo 'Kernel command line: Seven OS systemd.unit=multi-user.target' > "$tmp/log"
reject disk 0
reject disk 124
printf 'SEVEN_INIT_STARTED disk\r\nSEVEN_DESKTOP_OK disk\r\nSEVEN_BOOT_OK disk\r\n' > "$tmp/log"
reject disk 0
sed -i '3i SEVEN_WIN_SMOKE_OK' "$tmp/log"
reject disk 0
sed -i '2i SEVEN_BINDER_OK disk' "$tmp/log"
check disk 0
reject live 0
reject disk 124
reject disk 1
echo 'Kernel panic - not syncing' >> "$tmp/log"
reject disk 0
printf 'SEVEN_INIT_STARTED live\nSEVEN_DESKTOP_OK live\nSEVEN_BOOT_OK live\n' > "$tmp/log"
reject live 0
sed -i '2i SEVEN_BINDER_OK live' "$tmp/log"
check live 0
echo 'SEVEN_BOOT_FAILED live' >> "$tmp/log"
reject live 0
echo 'Boot log checks: PASS'
