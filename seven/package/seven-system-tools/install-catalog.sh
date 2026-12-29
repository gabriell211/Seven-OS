#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Optional Debian overlay. Do not enable the package manager on Buildroot.
set -euo pipefail
root=$(realpath -e "${1:?Informe o diretório raiz da imagem do Seven OS}")
here=$(cd "$(dirname "$0")/files" && pwd)
[[ "$root" != / && -d "$root" ]] || exit 1
for file in usr/bin/{apt-get,apt-cache,dpkg,dpkg-query,python3,gio} usr/lib/apt/methods/https; do
    if [[ ! -x "$root/$file" ]]; then
        echo "Seven Store exige o componente /$file na imagem." >&2
        exit 1
    fi
done
for file in var/lib/dpkg/status usr/share/keyrings/debian-archive-keyring.pgp etc/ssl/certs/ca-certificates.crt; do
    [[ -s "$root/$file" ]] || { echo "Arquivo ausente na imagem: /$file" >&2; exit 1; }
done
install -Dm755 "$here/seven-catalog" "$root/usr/bin/seven-catalog"
# TryExec hides the shortcut until the native IDLE package is present.
install -Dm644 "$here/seven-python.desktop" "$root/usr/local/share/applications/idle.desktop"
install -Dm644 "$here/seven-python.png" "$root/usr/share/icons/hicolor/256x256/apps/seven-python.png"
for source in Python.ico OpenJDK.ico Python.md OpenJDK.md; do
    install -Dm644 "$here/python-jdk/$source" "$root/usr/share/doc/seven-os/icones/$source"
done
install -Dm755 "$here/seven-discord" "$root/usr/libexec/seven-discord"
install -Dm755 "$here/seven-nodejs" "$root/usr/libexec/seven-nodejs"
install -Dm644 "$here/vendor-keys/node-release.gpg" "$root/usr/share/seven-store/keyrings/node-release.gpg"
for command in node npm npx; do
    install -Dm755 "$here/seven-node-command" "$root/usr/local/bin/$command"
done
install -Dm755 "$here/seven-text" "$root/usr/libexec/seven-text"
install -Dm755 "$here/seven-desk" "$root/usr/libexec/seven-desk"
for name in anydesk teamviewer code brave-browser google-chrome-stable; do
    install -Dm644 "$here/vendor-keys/$name.asc" "$root/usr/share/seven-store/keyrings/$name.asc"
done
install -Dm644 "$here/seven-catalog.service" "$root/usr/lib/systemd/system/seven-catalog.service"
wanted="$root/etc/systemd/system/multi-user.target.wants"
install -d -m755 "$wanted"
ln -sfn /usr/lib/systemd/system/seven-catalog.service "$wanted/seven-catalog.service"
