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
    # Early KMS for VirtualBox, including Live boot without a module loader.
    HYPERVISOR_GUEST VIRT_DRIVERS DRM_VBOXVIDEO DRM_VMWGFX DRM_EFIDRM DRM_VESADRM DRM_BOCHS
    ATA_PIIX PCNET32 E1000
    # Unlock the LUKS2 data device in early userspace and enforce signed modules.
    EFIVAR_FS MD BLK_DEV_DM DM_CRYPT DM_VERITY CRYPTO_AES CRYPTO_XTS
    CRYPTO_SHA256 CRYPTO_HMAC CRYPTO_USER_API_HASH CRYPTO_USER_API_SKCIPHER
    SECURITY SECURITY_LOCKDOWN_LSM SECURITY_LOCKDOWN_LSM_EARLY
    LOCK_DOWN_KERNEL_FORCE_INTEGRITY MODULE_SIG MODULE_SIG_FORCE MODULE_SIG_ALL
    BT BT_HCIBTUSB SND EXT4_FS ACPI
    ACPI_AC ACPI_BATTERY ACPI_BUTTON ACPI_VIDEO CPU_FREQ
    CPU_FREQ_STAT X86_INTEL_PSTATE X86_AMD_PSTATE PM SUSPEND
    HIBERNATION
    INOTIFY_USER FANOTIFY FANOTIFY_ACCESS_PERMISSIONS FHANDLE NET_NS USER_NS AUTOFS_FS
    TMPFS_POSIX_ACL TMPFS_XATTR VT VT_CONSOLE FRAMEBUFFER_CONSOLE
    BINFMT_SCRIPT BINFMT_MISC NTSYNC

    # Waydroid runs Android on this kernel. LXC uses namespaces, seccomp
    # and a cgroup v2 device filter implemented with BPF.
    NAMESPACES IPC_NS PID_NS UTS_NS TIME_NS SYSVIPC POSIX_MQUEUE UNIX98_PTYS
    SECCOMP SECCOMP_FILTER CGROUP_DEVICE CPUSETS
    BPF_SYSCALL BPF_UNPRIV_DEFAULT_OFF
    BLK_DEV_LOOP OVERLAY_FS FUSE_FS EXT4_FS_SECURITY
    EROFS_FS EROFS_FS_XATTR EROFS_FS_SECURITY EROFS_FS_ZIP EROFS_FS_ZIP_ZSTD
    BTRFS_FS BTRFS_FS_POSIX_ACL VFAT_FS NLS_CODEPAGE_437 NLS_ISO8859_1
    INPUT_UINPUT UHID TUN

    # waydroid-net.sh uses iptables-legacy, including DHCP checksum repair.
    VETH BRIDGE NETFILTER NETFILTER_ADVANCED BRIDGE_NETFILTER
    IP_ADVANCED_ROUTER IP_MULTIPLE_TABLES IPV6 IPV6_MULTIPLE_TABLES
    NF_CONNTRACK NF_NAT NETFILTER_XTABLES NETFILTER_XTABLES_LEGACY
    IP_NF_IPTABLES IP_NF_IPTABLES_LEGACY IP_NF_FILTER IP_NF_NAT IP_NF_MANGLE
    IP6_NF_IPTABLES IP6_NF_IPTABLES_LEGACY IP6_NF_FILTER IP6_NF_MANGLE
    NETFILTER_XT_MARK NETFILTER_XT_MATCH_OWNER
    NETFILTER_XT_MATCH_CONNTRACK NETFILTER_XT_TARGET_MASQUERADE
    NETFILTER_XT_TARGET_CHECKSUM
)
modules=(
    VBOXGUEST SND_INTEL8X0
    DRM_I915 DRM_XE DRM_AMDGPU DRM_NOUVEAU IWLWIFI
    IWLMVM IWLMLD RTW88 RTW89 RTW88_8821CE
    RTW88_8821CU RTW88_8822CE RTW88_8822CU RTW89_8851BE RTW89_8852AE
    RTW89_8852BE RTW89_8852BU RTW89_8852CE RTW89_8852CU RTW89_8922AE
    SND_HDA_INTEL SND_HDA_GENERIC SND_HDA_CODEC_REALTEK SND_HDA_CODEC_HDMI SND_USB_AUDIO
)

while IFS='=' read -r symbol value; do
    [[ "$symbol" == CONFIG_* ]] || continue
    case "$value" in
        y) builtins+=("${symbol#CONFIG_}") ;;
        m) modules+=("${symbol#CONFIG_}") ;;
        *) die "Invalid gamepad configuration" ;;
    esac
done < "$ROOT_DIR/seven/configs/gamepads.config"
options=()
for name in "${builtins[@]}"; do options+=(-e "$name"); done
for name in "${modules[@]}"; do options+=(-m "$name"); done
"$ROOT_DIR/scripts/config" --file "$KERNEL_OUT/.config" "${options[@]}"
android="$ROOT_DIR/seven/configs/android-x86_64.config"
"$ROOT_DIR/scripts/kconfig/merge_config.sh" -m -O "$KERNEL_OUT" "$KERNEL_OUT/.config" "$android"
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
while IFS= read -r line; do
    [[ "$line" == CONFIG_*=* ]] || continue
    grep -Fxq "$line" "$KERNEL_OUT/.config" || die "Kernel did not retain $line"
done < "$android"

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
