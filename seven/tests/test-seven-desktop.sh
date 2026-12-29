#!/usr/bin/env bash
# Host test (Qt 6.5+). The full compositor is exercised by the graphical VM boot.
set -Eeuo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
grub="$root/board/seven/grub-live.cfg"
grep -qx 'set default=0' "$grub"
[[ "$(grep -m1 '^menuentry ' "$grub")" == 'menuentry "Seven OS Live" {' ]]
[[ "$(grep -c 'seven.setup=1' "$grub")" == 1 ]]
menu() {
    awk -v title="$1" '$0 == "menuentry \"" title "\" {" { found=1 }
        found { print }
        found && /^}/ { exit }' "$grub"
}
menu "Instalar Seven OS" | grep -Fq 'seven.live=1 seven.setup=1'
menu "Seven OS Live (vídeo básico)" | grep -Fq 'seven.live=1 nomodeset'
if menu "Seven OS Live" | grep -qw nomodeset; then exit 1; fi
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT
export HOME="$temp/home"
export XDG_CONFIG_HOME="$temp/config"
export XDG_RUNTIME_DIR="$temp/runtime"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"

for package in desktop core-apps; do
    cmake -S "$root/package/seven-$package/files" -B "$temp/$package"
    cmake --build "$temp/$package" --parallel "${JOBS:-2}"
done

export QT_QPA_PLATFORM=offscreen
export QT_QUICK_BACKEND=software
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$temp/no-system-bus"
sh "$root/tests/check-app-frames.sh" "$temp/core-apps"

cmake -S "$root/tests/desktop" -B "$temp/shell-test"
cmake --build "$temp/shell-test" --parallel "${JOBS:-2}"
"$temp/shell-test/shell-test" 2>&1 | tee "$temp/shell.log"
"$temp/shell-test/shell-test" --live 2>&1 | tee -a "$temp/shell.log"
if grep -Eq 'ReferenceError|TypeError|failed to load|Binding loop|Unable to assign|Cannot open' "$temp/shell.log"; then
    exit 1
fi
bash "$root/tests/test-system-bridge.sh"
bash "$root/tests/test-games.sh"
