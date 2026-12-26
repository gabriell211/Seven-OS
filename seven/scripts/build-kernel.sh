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

"$ROOT_DIR/scripts/config" --file "$KERNEL_OUT/.config" \
    -e BLK_DEV_INITRD \
    -e DEVTMPFS \
    -e DEVTMPFS_MOUNT \
    -e TMPFS \
    -e PROC_FS \
    -e SYSFS \
    -e TTY \
    -e SERIAL_8250 \
    -e SERIAL_8250_CONSOLE \
    -e UNIX \
    -e INET \
    -e PACKET \
    -e VIRTIO \
    -e VIRTIO_PCI \
    -e VIRTIO_NET \
    -e VIRTIO_BLK \
    -e PCI \
    -e EFI \
    -e EFI_STUB \
    -e EFI_PARTITION \
    -e BLK_DEV_NVME \
    -e VMD \
    -e SCSI \
    -e BLK_DEV_SD \
    -e BLK_DEV_SR \
    -e ATA \
    -e SATA_AHCI \
    -e ISO9660_FS \
    -e USB_STORAGE \
    -e RD_GZIP \
    -e DMI \
    -e DMIID \
    -e VIRTIO_INPUT \
    -e INPUT_EVDEV \
    -e DRM \
    -e DRM_VIRTIO_GPU \
    -m DRM_I915 \
    -m DRM_XE \
    -m DRM_AMDGPU \
    -m DRM_NOUVEAU \
    -e CFG80211 \
    -e MAC80211 \
    -m IWLWIFI \
    -m RTW88_8821CE \
    -m RTW88_8821CU \
    -m RTW88_8822CE \
    -m RTW88_8822CU \
    -m RTW89_8851BE \
    -m RTW89_8852AE \
    -m RTW89_8852BE \
    -m RTW89_8852BU \
    -m RTW89_8852CE \
    -m RTW89_8852CU \
    -m RTW89_8922AE \
    -e RFKILL \
    -e BT \
    -e BT_HCIBTUSB \
    -e SND \
    -m SND_HDA_INTEL \
    -m SND_HDA_CODEC_GENERIC \
    -m SND_HDA_CODEC_HDMI \
    -m SND_USB_AUDIO \
    -e EXT4_FS \
    -e ACPI \
    -e ACPI_AC \
    -e ACPI_BATTERY \
    -e ACPI_BUTTON \
    -e ACPI_VIDEO \
    -e CPU_FREQ \
    -e CPU_FREQ_STAT \
    -e X86_INTEL_PSTATE \
    -e X86_AMD_PSTATE \
    -e PM \
    -e SUSPEND \
    -e HIBERNATION \
    -e CGROUPS \
    -e CGROUP_PIDS \
    -e CGROUP_SCHED \
    -e CGROUP_CPUACCT \
    -e INOTIFY_USER \
    -e FHANDLE \
    -e NET_NS \
    -e USER_NS \
    -e AUTOFS_FS \
    -e TMPFS_POSIX_ACL \
    -e TMPFS_XATTR \
    -e VT \
    -e VT_CONSOLE \
    -e FRAMEBUFFER_CONSOLE \
    -e BINFMT_SCRIPT \
    -e BINFMT_MISC \
    -e NTSYNC

make -C "$ROOT_DIR" O="$KERNEL_OUT" olddefconfig

for required in \
    CONFIG_EFI_PARTITION=y \
    CONFIG_BLK_DEV_NVME=y \
    CONFIG_VMD=y \
    CONFIG_EXT4_FS=y \
    CONFIG_SATA_AHCI=y \
    CONFIG_VIRTIO_BLK=y \
    CONFIG_ISO9660_FS=y \
    CONFIG_BLK_DEV_SR=y \
    CONFIG_DMIID=y \
    CONFIG_RD_GZIP=y \
    CONFIG_BINFMT_MISC=y \
    CONFIG_NTSYNC=y \
    CONFIG_DRM=y \
    CONFIG_DRM_VIRTIO_GPU=y \
    CONFIG_CGROUPS=y \
    CONFIG_INOTIFY_USER=y \
    CONFIG_FHANDLE=y \
    CONFIG_VIRTIO_INPUT=y; do
    grep -qx "$required" "$KERNEL_OUT/.config" || \
        die "Required kernel feature missing: $required"
done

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
