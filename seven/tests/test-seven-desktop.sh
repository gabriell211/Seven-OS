#!/usr/bin/env bash
# Host test (Qt 6.5+). The full compositor is exercised by the graphical VM boot.
set -Eeuo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT
export HOME="$temp/home"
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
