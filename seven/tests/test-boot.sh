#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BUILD="${SEVEN_BUILD_DIR:-$ROOT-build}"
rootfs="${SEVEN_ROOT_FS:-apfs}"
case "$rootfs" in
    apfs|ext4) ;;
    *) echo "Unsupported SEVEN_ROOT_FS: $rootfs" >&2; exit 1 ;;
esac
logs="$BUILD/logs"
mkdir -p "$logs"

check_log() {
    local log="$1" mode="$2" status="$3"
    [[ "$status" == 0 ]] || return 1
    # Reject stale markers, messages printed as part of the command line and
    # truncated runs. A timeout always fails, even after a positive marker.
    tr -d '\r' < "$log" | awk -v mode="$mode" -v rootfs="$rootfs" '
      /Kernel panic|not syncing|VFS: Unable to mount root|SEVEN_BOOT_FAILED|SEVEN_APFS_FAILED/ { failed=1 }
      # Older Live media write the first marker immediately after the
      # GRUB clear-screen + cursor/colour sequence. Strip only that prefix.
      mode == "live" && /SEVEN_INIT_STARTED live$/ {
          sub(/^.*\033\[2J(\033\[[0-9;]*[Hm])+SEVEN_INIT_STARTED /, "SEVEN_INIT_STARTED ")
      }
      $0 == "SEVEN_INIT_STARTED " mode { if (step != 0) failed=1; step=1 }
      /^SEVEN_ROOT_OK / {
          if (mode != "disk" || step != 1 || seen || $0 != "SEVEN_ROOT_OK " rootfs) failed=1
          seen=1
      }
      $0 == "SEVEN_BINDER_OK " mode && step == 1 { step=2 }
      $0 == "SEVEN_DESKTOP_OK " mode && step == 2 { step=3 }
      $0 == "SEVEN_WIN_SMOKE_OK" && step == 3 && mode == "disk" { step=4 }
      $0 == "SEVEN_BOOT_OK " mode && step == (mode == "disk" ? 4 : 3) { step=5 }
      END { exit (failed || step != 5 || (mode == "disk" && !seen)) }'
}

if [[ "${1:-}" == --check-log ]]; then
    check_log "$2" "$3" "$4"
    exit
fi

firmware="${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}"
template="${OVMF_VARS:-${firmware/OVMF_CODE/OVMF_VARS}}"
[[ "$template" != "$firmware" && -s "$firmware" && -s "$template" ]]
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# KVM access can change between the disk and ISO runs. Let QEMU try TCG
# if opening KVM fails, before firmware or guest code starts. Nehalem works
# with both accelerators and avoids masked AVX2 reads in Qt under TCG.
modes=(disk live)
if (( $# )); then
    case "$1" in
        disk|live) modes=("$1") ;;
        *) echo "Expected disk or live" >&2; exit 2 ;;
    esac
fi
result=0
for mode in "${modes[@]}"; do
    accel=(-accel "tcg,thread=multi" -cpu Nehalem)
    if [[ -r /dev/kvm && -w /dev/kvm ]]; then
        accel=(-accel kvm "${accel[@]}")
    fi
    echo "[Seven] Boot $mode: ${accel[*]}"
    log="$logs/boot-$mode.log"
    : > "$log"
    cp "$template" "$tmp/vars.fd"
    if [[ "$mode" == disk ]]; then
        media=(-drive "if=none,id=os,format=raw,snapshot=on,file=$BUILD/images/seven-os.img"
               -device "nvme,drive=os,serial=SEVENBOOT")
    else
        media=(-cdrom "$BUILD/images/seven-os-live.iso" -boot order=d)
    fi
    status=0
    timeout --kill-after=15s "${SEVEN_QEMU_TIMEOUT:-1500}s" qemu-system-x86_64 \
        "${accel[@]}" -machine q35 -m "${SEVEN_QA_RAM_MIB:-6144}" -smp 2 -display none -vga none \
        -device virtio-vga -device virtio-keyboard-pci -device virtio-tablet-pci \
        -smbios "type=1,product=SevenOS-Validation,serial=$mode" \
        -drive "if=pflash,format=raw,readonly=on,file=$firmware" \
        -drive "if=pflash,format=raw,file=$tmp/vars.fd" "${media[@]}" \
        -nic none -monitor none -serial "file:$log" -no-reboot || status=$?
    cat "$log"
    if ! check_log "$log" "$mode" "$status"; then
        echo "UEFI $mode boot did not complete successfully (QEMU status $status)." >&2
        # Preserve both diagnostics even if one medium fails its checks.
        result=1
    fi
done
exit "$result"
