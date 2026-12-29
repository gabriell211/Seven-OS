#!/usr/bin/env bash
set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SEVEN_DIR="$ROOT_DIR/seven"
BUILD_ROOT="${SEVEN_BUILD_DIR:-${ROOT_DIR}-build}"
KERNEL_INSTALL="$BUILD_ROOT/kernel-install"
BUILDROOT_SRC="$BUILD_ROOT/buildroot"
BUILDROOT_OUT="$BUILD_ROOT/rootfs"
BUILDROOT_VERSION=2026.08
BUILDROOT_COMMIT=d5180309b1b66ef3b8eaccca70ad69be8e0729a1
JOBS="${JOBS:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || nproc 2>/dev/null || echo 2)}"
SEVEN_BUILD_ISO="${SEVEN_BUILD_ISO:-1}"

LLVM_MINGW_VERSION="20260922"
LLVM_MINGW_ARCHIVE="llvm-mingw-${LLVM_MINGW_VERSION}-ucrt-ubuntu-22.04-x86_64.tar.xz"
LLVM_MINGW_URL="https://github.com/mstorsjo/llvm-mingw/releases/download/${LLVM_MINGW_VERSION}/${LLVM_MINGW_ARCHIVE}"
LLVM_MINGW_SHA256="bb7bb7654b33d5aa8712acb837c963b2e0c56352560c76105270a3268c665c21"
LLVM_MINGW_DEFAULT_DIR="$BUILD_ROOT/${LLVM_MINGW_ARCHIVE%.tar.xz}"
LLVM_MINGW_DIR="${SEVEN_LLVM_MINGW_DIR:-$LLVM_MINGW_DEFAULT_DIR}"
DOWNLOAD_DIR="$BUILD_ROOT/downloads"

UPSTREAM_KERNEL_TAG="v7.3-rc5"
UPSTREAM_KERNEL_COMMIT="72d3fcf802c45d00b300f25b848a93c3a2bd7c7e"
UPSTREAM_KERNEL_DIR="$BUILD_ROOT/linux-upstream"

die() {
    echo "[Seven] $*" >&2
    exit 1
}

require() {
    command -v "$1" >/dev/null 2>&1 || die "Missing required command: $1"
}

verify_sha256() {
    local file="$1"
    local expected="$2"
    printf '%s  %s\n' "$expected" "$file" | sha256sum -c - >/dev/null 2>&1
}

repair_kernel_source_tree() {
    local current=""

    if [ -d "$UPSTREAM_KERNEL_DIR/.git" ]; then
        current="$(git -C "$UPSTREAM_KERNEL_DIR" rev-parse HEAD 2>/dev/null || true)"
    fi

    if [ "$current" != "$UPSTREAM_KERNEL_COMMIT" ]; then
        echo "[Seven] Fetching pinned upstream kernel $UPSTREAM_KERNEL_TAG..."
        rm -rf "$UPSTREAM_KERNEL_DIR"
        git clone --depth 1 --branch "$UPSTREAM_KERNEL_TAG" --single-branch \
            https://github.com/torvalds/linux.git "$UPSTREAM_KERNEL_DIR"

        current="$(git -C "$UPSTREAM_KERNEL_DIR" rev-parse HEAD)"
        [ "$current" = "$UPSTREAM_KERNEL_COMMIT" ] || \
            die "Upstream kernel commit mismatch: expected $UPSTREAM_KERNEL_COMMIT, got $current"
    fi

    echo "[Seven] Restoring only missing upstream kernel sources..."
    rsync -a --ignore-existing --exclude='.git/' \
        "$UPSTREAM_KERNEL_DIR/" "$ROOT_DIR/"
}

restore_source_executable_bits() {
    echo "[Seven] Restoring executable bits for imported source scripts..."

    python3 - "$ROOT_DIR" <<'PY'
from pathlib import Path
import stat
import sys

root = Path(sys.argv[1]).resolve()

for path in root.rglob("*"):
    if not path.is_file():
        continue

    try:
        relative = path.relative_to(root)
    except ValueError:
        continue

    if ".git" in relative.parts:
        continue

    try:
        with path.open("rb") as handle:
            if handle.read(2) != b"#!":
                continue

        mode = path.stat().st_mode
        wanted = mode | stat.S_IXUSR
        if wanted != mode:
            path.chmod(wanted)
    except OSError:
        continue
PY
}

prepare_llvm_mingw() {
    if [ -n "${SEVEN_LLVM_MINGW_DIR:-}" ]; then
        echo "[Seven] Using custom LLVM-MinGW: $LLVM_MINGW_DIR"
    else
        local archive="$DOWNLOAD_DIR/$LLVM_MINGW_ARCHIVE"

        mkdir -p "$DOWNLOAD_DIR"

        if [ -f "$archive" ] && ! verify_sha256 "$archive" "$LLVM_MINGW_SHA256"; then
            echo "[Seven] Cached LLVM-MinGW checksum mismatch; downloading it again."
            rm -f "$archive"
        fi

        if [ ! -f "$archive" ]; then
            echo "[Seven] Fetching LLVM-MinGW $LLVM_MINGW_VERSION..."
            rm -f "$archive.part"
            wget -O "$archive.part" "$LLVM_MINGW_URL"
            mv "$archive.part" "$archive"
        fi

        verify_sha256 "$archive" "$LLVM_MINGW_SHA256" || {
            rm -f "$archive"
            die "LLVM-MinGW SHA-256 verification failed."
        }

        if [ ! -x "$LLVM_MINGW_DIR/bin/i686-w64-mingw32-clang" ] || \
           [ ! -x "$LLVM_MINGW_DIR/bin/x86_64-w64-mingw32-clang" ]; then
            echo "[Seven] Extracting LLVM-MinGW..."
            rm -rf "$LLVM_MINGW_DIR"
            tar -xJf "$archive" -C "$BUILD_ROOT"
        fi
    fi

    [ -x "$LLVM_MINGW_DIR/bin/i686-w64-mingw32-clang" ] || \
        die "LLVM-MinGW i686 compiler not found in $LLVM_MINGW_DIR"
    [ -x "$LLVM_MINGW_DIR/bin/x86_64-w64-mingw32-clang" ] || \
        die "LLVM-MinGW x86_64 compiler not found in $LLVM_MINGW_DIR"

    export SEVEN_LLVM_MINGW_DIR="$LLVM_MINGW_DIR"
}

stage="${1:-all}"
if [[ $stage == ab ]]; then exec bash "$SEVEN_DIR/scripts/build-ab.sh"; fi
case "$stage" in
    all|kernel|configure|base|tools|llvm|graphics|qt-tools|desktop|web-deps|webkit|wine|image) ;;
    *) die "Unknown build stage: $stage" ;;
esac
[[ "$JOBS" =~ ^[1-9][0-9]*$ ]] || die "JOBS must be a positive integer."
[[ "$BUILD_ROOT" = /* && "$BUILD_ROOT" != / ]] || die "Use an absolute SEVEN_BUILD_DIR."
export SEVEN_ROOT_FS="${SEVEN_ROOT_FS:-apfs}"
case "$SEVEN_ROOT_FS" in apfs|ext4) ;; *) die "SEVEN_ROOT_FS must be apfs or ext4." ;; esac
export SEVEN_PROTECTED="${SEVEN_PROTECTED-0}"
case "$SEVEN_PROTECTED" in
    0) ;;
    1)
        [[ $SEVEN_ROOT_FS == apfs ]] || die "A instalação protegida exige APFS."
        if [[ $stage == all || $stage == image ]]; then
            # This pipeline produces only a gzip Live CPIO. Never pick up a
            # stale zstd archive from a previous, potentially unprotected build.
            [[ $SEVEN_BUILD_ISO != 1 || ${SEVEN_LIVE_COMPRESSION:-gzip} == gzip ]] ||
                die "O Buildroot desta imagem protegida gera a mídia Live em gzip."
            [[ -d ${SEVEN_CRYPT_ROOT:-} ]] || die "Defina SEVEN_CRYPT_ROOT para o sistema inicial."
            [[ -n ${SEVEN_VERITYSETUP:-} ]] || die "Defina SEVEN_VERITYSETUP para o gerador de integridade."
            require "$SEVEN_VERITYSETUP"
            [[ -s ${SEVEN_UKI_KEY:-} && -s ${SEVEN_UKI_CERT:-} ]] ||
                die "Forneça SEVEN_UKI_KEY e SEVEN_UKI_CERT para assinar a inicialização."
            for tool in "${SEVEN_UKIFY:-ukify}" openssl sbsign sbverify sfdisk mke2fs; do require "$tool"; done
            # Keep the signing key outside all trees that will become image content.
            key=$(realpath -e -- "$SEVEN_UKI_KEY")
            for tree in "$ROOT_DIR" "$BUILD_ROOT" "$SEVEN_CRYPT_ROOT"; do
                [[ $key != "$(realpath -m -- "$tree")/"* ]] ||
                    die "Guarde a chave privada fora das árvores de compilação."
            done
        fi
        ;;
    *) die "SEVEN_PROTECTED deve ser 0 ou 1." ;;
esac
# Only the disk image stage needs the key path.
export -n SEVEN_UKI_KEY
export JOBS SEVEN_BUILD_DIR="$BUILD_ROOT"
mkdir -p "$BUILD_ROOT"

for cmd in git make gcc g++ bc bison flex perl python3 rsync cpio gzip patch tar wget file sha256sum xz; do
    require "$cmd"
done

if [[ "$stage" == kernel || "$stage" == all ]]; then
    repair_kernel_source_tree
    restore_source_executable_bits
    bash "$SEVEN_DIR/scripts/build-kernel.sh"
    if [[ "$SEVEN_ROOT_FS" == apfs ]]; then
        bash "$SEVEN_DIR/scripts/build-apfs-tools.sh" "$ROOT_DIR" "$BUILD_ROOT/kernel" "$KERNEL_INSTALL"
    fi
    if [[ "$stage" == kernel ]]; then exit 0; fi
fi

if [[ ! -d "$BUILDROOT_SRC/.git" ]]; then
    git clone --depth 1 --branch "$BUILDROOT_VERSION" \
        https://github.com/buildroot/buildroot.git "$BUILDROOT_SRC"
fi
[[ "$(git -C "$BUILDROOT_SRC" rev-parse HEAD)" == "$BUILDROOT_COMMIT" ]] ||
    die "Buildroot checkout does not match $BUILDROOT_VERSION. Use a fresh SEVEN_BUILD_DIR."

# Buildroot reads its own parallelism setting. Keep the outer make serial:
# package-level parallel builds require per-package directories.
br() {
    make -C "$BUILDROOT_SRC" O="$BUILDROOT_OUT" BR2_EXTERNAL="$SEVEN_DIR" BR2_JLEVEL="$JOBS" "$@"
}

build_webkit() {
    # WebCore's large translation units can exhaust a runner at full parallelism.
    # Limit this invocation only, including Buildroot's explicit cmake --build -j.
    JOBS=$(( JOBS > 2 ? 2 : JOBS )) MALLOC_ARENA_MAX=2 br webkitgtk
}

python3 "$SEVEN_DIR/scripts/patch-buildroot-wine.py" "$BUILDROOT_SRC"
br seven_x86_64_defconfig
config="$BUILDROOT_OUT/.config"
if [[ $SEVEN_PROTECTED == 1 ]]; then
    # cryptsetup selects libargon2. e2fsprogs supplies mkfs.ext4 and its
    # resizer is also checked by the shared Live installer before writing.
    for symbol in CRYPTSETUP OPENSSL E2FSPROGS_RESIZE2FS; do
        sed -i "/^BR2_PACKAGE_${symbol}=/d; /^# BR2_PACKAGE_${symbol} is not set$/d" "$config"
        printf 'BR2_PACKAGE_%s=y\n' "$symbol" >>"$config"
    done
    br olddefconfig
    for symbol in CRYPTSETUP LIBARGON2 OPENSSL E2FSPROGS E2FSPROGS_RESIZE2FS; do
        grep -Fxq "BR2_PACKAGE_$symbol=y" "$config" ||
            die "O Buildroot não habilitou BR2_PACKAGE_$symbol."
    done
fi
while IFS= read -r setting; do
    [[ "$setting" == BR2_*=* ]] || continue
    grep -Fxq "$setting" "$config" || die "Buildroot did not retain: $setting"
done < "$SEVEN_DIR/configs/seven_x86_64_defconfig"
if [[ "$stage" == configure ]]; then exit 0; fi

# Each phase can resume from the preceding Buildroot output in the same path.
case "$stage" in
    base) br toolchain host-cmake host-kmod host-genimage host-dosfstools host-mtools systemd; exit ;;
    tools) br host-llvm host-clang; exit ;;
    llvm) br llvm clang; exit ;;
    graphics) br mesa3d; exit ;;
    qt-tools) br host-qt6declarative qt6base; exit ;;
    desktop) br seven-desktop seven-core-apps seven-system-tools seven-android seven-setup seven-steam; exit ;;
    web-deps)
        br webkitgtk-depends librsvg glib-networking ca-certificates bubblewrap xdg-dbus-proxy \
            gst1-plugins-good pipewire adwaita-icon-theme hicolor-icon-theme cantarell shared-mime-info
        exit ;;
    webkit) build_webkit; br seven-browser; exit ;;
    all|image) br webkitgtk-depends; build_webkit ;;
esac

prepare_llvm_mingw
# Buildroot preserves package stamps across local upgrades. Re-extract an
# old Wine tree if it predates the Wayland protocol fix.
for stamp in "$BUILDROOT_OUT"/build/wine-[0-9]*/.stamp_patched; do
    [[ -f "$stamp" ]] || continue
    if ! grep -Fq '/0001-wayland-data-device-v1.patch' "${stamp%/*}/.applied_patches_list"; then
        br wine-dirclean
    elif [[ ! -s "$BUILDROOT_OUT/target/usr/share/wine/nls/l_intl.nls" ]]; then
        br wine-reconfigure
    fi
    break
done
if [[ "$stage" == wine ]]; then
    br wine seven-win
    bash "$SEVEN_DIR/scripts/check-runtime-data.sh" "$BUILDROOT_OUT/target" wine
    exit
fi

# Package the separately built kernel before the first filesystem is generated.
release="$(cat "$KERNEL_INSTALL/kernel.release")"
[[ "$release" =~ ^[0-9][a-zA-Z0-9._+-]*$ ]] || die "Invalid kernel release."
[[ -s "$KERNEL_INSTALL/seven-kernel" && -d "$KERNEL_INSTALL/lib/modules/$release" ]] ||
    die "Kernel artifact is missing."
br host-kmod
target="$BUILDROOT_OUT/target"
marker="$target/etc/seven/encrypted-install"
if [[ $SEVEN_PROTECTED == 1 ]]; then
    # Stage this before Buildroot creates *both* the Live CPIO and the APFS source.
    [[ ! -L $marker ]] || die "Marcador de instalação inválido."
    install -D -m 0644 /dev/null "$marker"
elif [[ -e $marker || -L $marker ]]; then
    die "Use uma árvore de compilação limpa ao desativar a instalação protegida."
fi
install -D -m 0644 "$KERNEL_INSTALL/seven-kernel" "$target/boot/seven-kernel"
mkdir -p "$target/usr/lib/modules/$release"
rsync -a --delete "$KERNEL_INSTALL/lib/modules/$release/" "$target/usr/lib/modules/$release/"
if [[ "$SEVEN_ROOT_FS" == apfs ]]; then
    install -D -m 0644 "$KERNEL_INSTALL/apfs.ko" "$target/usr/lib/modules/$release/extra/apfs.ko"
fi
depmod="$BUILDROOT_OUT/host/sbin/depmod"
if [[ ! -x "$depmod" ]]; then depmod="$BUILDROOT_OUT/host/bin/depmod"; fi
[[ -x "$depmod" ]] || die "Missing host depmod."
"$depmod" -b "$target/usr" "$release"

if [[ "${SEVEN_VALIDATE_VM:-0}" == 1 ]]; then
    bash "$SEVEN_DIR/tests/build-win-smoke.sh" "$LLVM_MINGW_DIR" "$target/usr/libexec/seven-win-smoke"
    install -D -m 0755 "$SEVEN_DIR/tests/check-app-frames.sh" "$target/usr/libexec/seven-check-apps"
    install -D -m 0755 "$SEVEN_DIR/tests/guest-smoke.sh" "$target/usr/libexec/seven-guest-smoke"
    install -D -m 0644 "$SEVEN_DIR/tests/seven-smoke.service" "$target/usr/lib/systemd/system/seven-smoke.service"
    mkdir -p "$target/etc/systemd/system/graphical.target.wants"
    ln -sfn /usr/lib/systemd/system/seven-smoke.service "$target/etc/systemd/system/graphical.target.wants/seven-smoke.service"
elif [[ -e "$target/usr/libexec/seven-guest-smoke" ]]; then
    die "Use a fresh SEVEN_BUILD_DIR for a build without test fixtures."
fi

# Local Buildroot packages use stamp files. Refresh these after source edits.
for pkg in waydroid seven-win seven-system-tools seven-core-apps seven-desktop seven-browser seven-mail seven-android seven-setup seven-steam; do
    if compgen -G "$BUILDROOT_OUT/build/$pkg-[0-9]*" >/dev/null; then br "$pkg-dirclean"; fi
done
br
bash "$SEVEN_DIR/scripts/check-runtime-data.sh" "$target"
for executable in wine wineserver seven-winexec seven-wininstall seven-guard seven-guard-run unshare seven-steam seven-desktop seven-session \
    seven-files seven-settings seven-monitor seven-store seven-games seven-terminal seven-install seven-setup \
    seven-doctor seven-recovery seven-image-install seven-image-verify dbus-run-session dbus-daemon \
    nmcli wpctl dd flock lsblk blkid findmnt sfdisk blockdev sgdisk parted e2fsck resize2fs setpriv journalctl; do
    [[ -x "$target/usr/bin/$executable" || -x "$target/usr/sbin/$executable" ]] ||
        die "Required runtime command missing: $executable"
done
for executable in usr/bin/{seven-browser,seven-mail,bwrap,xdg-dbus-proxy,gio,xdg-open} usr/libexec/gio-launch-desktop \
    usr/libexec/webkit2gtk-4.1/{WebKitWebProcess,WebKitNetworkProcess}; do
    [[ -x "$target/$executable" ]] || die "Missing browser executable: /$executable"
done
for resource in etc/ssl/certs/ca-certificates.crt etc/xdg/mimeapps.list \
    usr/lib/seven-browser/extensions/seven-guard.so usr/share/applications/{seven-browser,seven-mail}.desktop usr/share/seven-browser/{style.css,horizonte.jpg} \
    usr/share/icons/hicolor/scalable/apps/seven-browser.svg; do
    [[ -s "$target/$resource" ]] || die "Missing browser resource: /$resource"
done
waydroid_network="$target/usr/lib/waydroid/data/scripts/waydroid-net.sh"
[[ -s "$waydroid_network" && $(grep -Ec ' -A (INPUT|FORWARD) ' "$waydroid_network") -eq 6 ]] ||
    die "Waydroid must append its bridge rules behind Seven Guard."
for executable in usr/libexec/seven-steam-{prepare,session}; do
    [[ -x "$target/$executable" ]] || die "Missing Steam executable: /$executable"
done
for resource in usr/lib/systemd/system/seven-steam-prepare.service etc/polkit-1/rules.d/49-seven-steam.rules; do
    [[ -s "$target/$resource" ]] || die "Missing Steam resource: /$resource"
done
for executable in usr/bin/{seven-android,waydroid,python3,lxc-start,lxc-attach,pipewire-pulse} \
    usr/libexec/seven-android-prepare; do
    [[ -x "$target/$executable" ]] || die "Missing Android executable: /$executable"
done
for resource in usr/lib/systemd/system/{waydroid-container,seven-android-prepare}.service \
    usr/share/dbus-1/system-services/id.waydro.Container.service usr/share/dbus-1/system.d/id.waydro.Container.conf \
    usr/share/applications/seven-android.desktop usr/share/icons/hicolor/scalable/apps/seven-android.svg \
    usr/lib/{libgbinder.so.1,libglibutil.so.1} etc/polkit-1/rules.d/49-seven-android.rules; do
    [[ -s "$target/$resource" ]] || die "Missing Android resource: /$resource"
done
compgen -G "$target/usr/lib/python3.*/site-packages/gbinder*.so" >/dev/null || die "Missing Python Binder module."
[[ -x "$target/usr/bin/dd" && ! -L "$target/usr/bin/dd" ]] ||
    die "The installer requires the individual coreutils dd binary in /usr/bin."
[[ -x "$target/usr/libexec/seven-installer" && -f "$target/usr/share/dbus-1/system.d/org.seven.Installer.conf" && -f "$target/var/lib/seven/first-boot" ]] || die "Missing graphical installer files."
for unit in seven-session-runtime seven-desktop seven-installer seven-guard seven-guard-control; do
    [[ -s "$target/usr/lib/systemd/system/$unit.service" ]] || die "Missing $unit.service"
done
[[ -s "$target/usr/lib/modules/$release/modules.dep" ]] || die "Missing module index."

SEVEN_UKI_KEY="${SEVEN_UKI_KEY:-}" bash "$SEVEN_DIR/scripts/create-uefi-image.sh" \
    "$BUILDROOT_OUT" "$KERNEL_INSTALL/seven-kernel" "$SEVEN_DIR"
images="$BUILD_ROOT/images"
mkdir -p "$images"
if [[ $SEVEN_PROTECTED == 1 ]]; then
    install -m 0644 "$BUILDROOT_OUT/images/seven-db.cer" "$images/seven-db.cer"
fi
cp "$KERNEL_INSTALL/seven-kernel" "$images/"
cp "$BUILDROOT_OUT/images/rootfs.cpio.gz" "$images/seven-initramfs.cpio.gz"
cp --sparse=always "$BUILDROOT_OUT/images/"{rootfs.ext2,seven-os.img} "$images/"
(cd "$images" && sha256sum seven-os.img > seven-os.img.sha256)
if [[ "$SEVEN_BUILD_ISO" == 1 ]]; then bash "$SEVEN_DIR/make-iso.sh"; fi
echo "[Seven] Images: $images"
