#!/bin/bash
# Os diretórios simulados permitem testar a seleção do Mesa sem uma GPU virtual.
set -euo pipefail
seven=$(cd "$(dirname "$0")/.." && pwd)
if [[ -n ${1:-} ]]; then set -- "$(realpath -e -- "$1")"; fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
mkdir -p run sys/class/{drm/card2/device,dmi/id} dev
# Execute o trecho real de seleção do compositor em uma árvore de teste.
sed -n '/^# VirtualBox can expose/,/^fi$/p' "$seven/package/seven-desktop/files/seven-session" |
    sed 's|/sys/|./sys/|g;s|/dev/vboxguest|./dev/vboxguest|g' >choose.sh
test -s choose.sh
check() (
    unset QT_QPA_EGLFS_KMS_CONFIG LIBGL_ALWAYS_SOFTWARE
    export XDG_RUNTIME_DIR="$PWD/run"
    if [ "$1" = override ]; then
        export LIBGL_ALWAYS_SOFTWARE=0 QT_QPA_EGLFS_KMS_CONFIG="$PWD/custom.json"
        echo '{}' > custom.json
    fi
    . ./choose.sh
    case "$1" in
        native) [[ -z ${LIBGL_ALWAYS_SOFTWARE+x} && -z ${QT_QPA_EGLFS_KMS_CONFIG+x} ]] ;;
        override) [[ $LIBGL_ALWAYS_SOFTWARE == 0 && $QT_QPA_EGLFS_KMS_CONFIG == "$PWD/custom.json" ]]
                  grep -Fxq '{}' custom.json ;;
        vbox) [[ $LIBGL_ALWAYS_SOFTWARE == 1 && $QT_QPA_EGLFS_KMS_CONFIG == "$PWD"/run/seven-kms.* ]]
              [[ $(stat -c %a "$QT_QPA_EGLFS_KMS_CONFIG") == 600 ]]
              grep -Fxq '{"hwcursor":false}' "$QT_QPA_EGLFS_KMS_CONFIG" ;;
    esac
)
check native
echo 0x15ad >sys/class/drm/card2/device/vendor
check native
echo VirtualBox >sys/class/dmi/id/product_name
check vbox
check override
echo personalizado >sys/class/dmi/id/product_name
echo 0x80ee >sys/class/drm/card2/device/vendor
check vbox
if [[ -n ${1:-} ]]; then
    for key in DRM_VBOXVIDEO DRM_VMWGFX DRM_EFIDRM DRM_VESADRM DRM_BOCHS DRM_VIRTIO_GPU ATA_PIIX PCNET32 E1000; do
        grep -Fxq "CONFIG_$key=y" "$1"
    done
    for key in SND_INTEL8X0 VBOXGUEST; do grep -Fxq "CONFIG_$key=m" "$1"; done
fi
echo 'SEVEN_VIRTUALBOX_SESSION_OK'
