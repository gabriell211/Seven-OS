#!/usr/bin/env bash
set -Eeuo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export SEVEN_BUILD_DIR="$tmp"
check() { SEVEN_ROOT_FS="${3:-apfs}" bash "$here/test-boot.sh" --check-log "$tmp/log" "$1" "$2"; }
reject() {
    if check "$@"; then echo "Unexpected boot success: $*" >&2; exit 1; fi
}
disk_log() {
    printf '%s\r\n' 'SEVEN_INIT_STARTED disk' "$@" 'SEVEN_DESKTOP_OK disk' \
        'SEVEN_WIN_SMOKE_OK' 'SEVEN_BOOT_OK disk' > "$tmp/log"
}
echo 'Kernel command line: Seven OS systemd.unit=multi-user.target' > "$tmp/log"
reject disk 0
reject disk 124
disk_log 'SEVEN_ROOT_OK apfs'
reject disk 0
disk_log 'SEVEN_BINDER_OK disk'
reject disk 0
reject disk 0 ext4
disk_log 'SEVEN_BINDER_OK disk' 'SEVEN_ROOT_OK apfs'
reject disk 0
disk_log 'SEVEN_ROOT_OK ext4' 'SEVEN_ROOT_OK ext4' 'SEVEN_BINDER_OK disk'
reject disk 0 ext4
disk_log 'SEVEN_ROOT_OK ext4' 'SEVEN_BINDER_OK disk'
check disk 0 ext4
reject disk 0
disk_log 'SEVEN_ROOT_OK apfs' 'SEVEN_BINDER_OK disk'
check disk 0
reject disk 0 ext4
reject live 0
reject disk 124
reject disk 1
sed -i '/SEVEN_WIN_SMOKE_OK/d' "$tmp/log"
reject disk 0
for failure in 'SEVEN_APFS_FAILED missing-partitions' 'Kernel panic - not syncing'; do
    disk_log 'SEVEN_ROOT_OK apfs' 'SEVEN_BINDER_OK disk'
    echo "$failure" >> "$tmp/log"
    reject disk 0
done
printf 'SEVEN_INIT_STARTED live\nSEVEN_DESKTOP_OK live\nSEVEN_BOOT_OK live\n' > "$tmp/log"
reject live 0
sed -i '2i SEVEN_BINDER_OK live' "$tmp/log"
check live 0
check live 0 ext4
sed -i '2i SEVEN_ROOT_OK apfs' "$tmp/log"
reject live 0
sed -i '2d' "$tmp/log"
echo 'SEVEN_BOOT_FAILED live' >> "$tmp/log"
reject live 0
echo 'Boot log checks: PASS'
