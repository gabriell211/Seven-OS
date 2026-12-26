#!/usr/bin/env bash
set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BUILD_ROOT="${SEVEN_BUILD_DIR:-${ROOT_DIR}-build}"
KERNEL_OUT="$BUILD_ROOT/kernel"
OUTPUT="$BUILD_ROOT/kernel-install"
JOBS="${JOBS:-$(nproc)}"
die() { echo "[Seven] $*" >&2; exit 1; }
mkdir -p "$KERNEL_OUT"

echo "[Seven] Configuring kernel..."
make -C "$ROOT_DIR" O="$KERNEL_OUT" x86_64_defconfig

builtins=(
    BLK_DEV_INITRD DEVTMPFS DEVTMPFS_MOUNT TMPFS PROC_FS
    SYSFS TTY SERIAL_8250 SERIAL_8250_CONSOLE UNIX
    INET PACKET VIRTIO VIRTIO_PCI VIRTIO_NET
    VIRTIO_BLK PCI EFI EFI_STUB EFI_PARTITION
    BLK_DEV_NVME VMD SCSI BLK_DEV_SD BLK_DEV_SR
    ATA SATA_AHCI ISO9660_FS USB_STORAGE RD_GZIP
    DMI DMIID VIRTIO_INPUT INPUT_EVDEV DRM
    DRM_VIRTIO_GPU DRM_FBDEV_EMULATION CFG80211 MAC80211 RFKILL
    BT BT_HCIBTUSB SND EXT4_FS ACPI
    ACPI_AC ACPI_BATTERY ACPI_BUTTON ACPI_VIDEO CPU_FREQ
    CPU_FREQ_STAT X86_INTEL_PSTATE X86_AMD_PSTATE PM SUSPEND
    HIBERNATION CGROUPS CGROUP_PIDS CGROUP_SCHED CGROUP_CPUACCT
    INOTIFY_USER FHANDLE NET_NS USER_NS AUTOFS_FS
    TMPFS_POSIX_ACL TMPFS_XATTR VT VT_CONSOLE FRAMEBUFFER_CONSOLE
    BINFMT_SCRIPT BINFMT_MISC NTSYNC
    VIRTUALIZATION SECCOMP SECCOMP_FILTER
)
modules=(
    KVM KVM_INTEL KVM_AMD
    DRM_I915 DRM_XE DRM_AMDGPU DRM_NOUVEAU IWLWIFI
    IWLMVM IWLMLD RTW88 RTW89 RTW88_8821CE
    RTW88_8821CU RTW88_8822CE RTW88_8822CU RTW89_8851BE RTW89_8852AE
    RTW89_8852BE RTW89_8852BU RTW89_8852CE RTW89_8852CU RTW89_8922AE
    SND_HDA_INTEL SND_HDA_GENERIC SND_HDA_CODEC_REALTEK SND_HDA_CODEC_HDMI SND_USB_AUDIO
)

options=()
for name in "${builtins[@]}"; do options+=(-e "$name"); done
for name in "${modules[@]}"; do options+=(-m "$name"); done
"$ROOT_DIR/scripts/config" --file "$KERNEL_OUT/.config" "${options[@]}"
make -C "$ROOT_DIR" O="$KERNEL_OUT" olddefconfig

# Kconfig silently drops symbols with missing parents or obsolete names.
verify_options() {
    local value="$1" name
    shift
    for name in "$@"; do
        grep -Fxq "CONFIG_$name=$value" "$KERNEL_OUT/.config" ||
            die "Kernel did not retain CONFIG_$name=$value"
    done
}
verify_options y "${builtins[@]}"
verify_options m "${modules[@]}"

if [[ "${1:-}" == config ]]; then exit 0; fi

echo "[Seven] Building Seven Kernel and modules..."
make -C "$ROOT_DIR" O="$KERNEL_OUT" -j"$JOBS" bzImage modules

release="$(make -s --no-print-directory -C "$ROOT_DIR" O="$KERNEL_OUT" kernelrelease)"
mkdir -p "$OUTPUT"
install -m 0644 "$KERNEL_OUT/arch/x86/boot/bzImage" "$OUTPUT/seven-kernel"
cp "$KERNEL_OUT/.config" "$OUTPUT/kernel.config"
make -C "$ROOT_DIR" O="$KERNEL_OUT" INSTALL_MOD_PATH="$OUTPUT" \
    INSTALL_MOD_STRIP=1 DEPMOD=true modules_install
rm -f "$OUTPUT/lib/modules/$release/build" "$OUTPUT/lib/modules/$release/source"
printf '%s\n' "$release" > "$OUTPUT/kernel.release"
