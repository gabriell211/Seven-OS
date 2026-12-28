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

# A GRUB screen reset is a line boundary. Arbitrary text, failure
# records and an incomplete sequence must not satisfy the first marker.
live_log() {
    printf '%bSEVEN_INIT_STARTED live\r\n' "$1" > "$tmp/log"
    printf '%s\r\n' 'SEVEN_BINDER_OK live' 'SEVEN_DESKTOP_OK live' 'SEVEN_BOOT_OK live' >> "$tmp/log"
}
clear='\033[2J\033[01;01H\033[0m\033[37m\033[40m'
live_log "GRUB countdown 0s.${clear}"
check live 0
reject live 1
live_log "Kernel command line: "
reject live 0
live_log "SEVEN_BOOT_FAILED live${clear}"
reject live 0
live_log "GRUB countdown 0s.\033[2J"
reject live 0
live_log "${clear}unexpected text "
reject live 0

# Exercise mode selection and failure aggregation without opening disks.
export OVMF_CODE="$tmp/OVMF_CODE.fd" OVMF_VARS="$tmp/OVMF_VARS.fd"
printf 'firmware' > "$OVMF_CODE"
printf 'vars' > "$OVMF_VARS"
mkdir "$tmp/bin"
export PATH="$tmp/bin:$PATH"
cat > "$tmp/bin/qemu-system-x86_64" <<'QEMU'
#!/usr/bin/env bash
set -eu
mode=disk
for arg; do
    case "$arg" in
        -cdrom) mode=live ;;
        file:*) log="${arg#file:}" ;;
    esac
done
[[ " $* " == *" -accel tcg,thread=multi -cpu Nehalem "* ]]
echo "$mode" >> "$SEVEN_BUILD_DIR/order"
exec > "$log"
echo "SEVEN_INIT_STARTED $mode"
if [[ "$mode" == "${FAILED_MODE:-}" ]]; then echo "SEVEN_BOOT_FAILED $mode"; exit 0; fi
if [[ "$mode" == disk ]]; then echo 'SEVEN_ROOT_OK apfs'; fi
echo "SEVEN_BINDER_OK $mode"
echo "SEVEN_DESKTOP_OK $mode"
if [[ "$mode" == disk ]]; then echo SEVEN_WIN_SMOKE_OK; fi
echo "SEVEN_BOOT_OK $mode"
QEMU
chmod +x "$tmp/bin/qemu-system-x86_64"
SEVEN_ROOT_FS=apfs bash "$here/test-boot.sh" live > "$tmp/output"
[[ "$(cat "$tmp/order")" == live ]]
: > "$tmp/order"
if SEVEN_ROOT_FS=apfs FAILED_MODE=disk bash "$here/test-boot.sh" > "$tmp/output" 2>&1; then
    echo "Failed disk boot was hidden by Live success" >&2
    exit 1
fi
[[ "$(cat "$tmp/order")" == $'disk\nlive' ]]
grep -q 'UEFI disk boot did not complete' "$tmp/output"
grep -qx 'SEVEN_BOOT_OK live' "$tmp/logs/boot-live.log"
echo 'Boot runner checks: PASS'
