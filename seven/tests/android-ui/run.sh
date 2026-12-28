#!/usr/bin/env bash
set -Eeuo pipefail
tests="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
umask 077
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_RUNTIME_DIR="$tmp/runtime"
export XDG_DATA_HOME="$tmp/data" XDG_CACHE_HOME="$tmp/cache"
mkdir -m 700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
export DBUS_SESSION_BUS_ADDRESS="unix:path=$tmp/no-session-bus"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$tmp/no-system-bus"
cmake -S "$tests" -B "$tmp/build"
cmake --build "$tmp/build" --parallel "${JOBS:-2}"
fixtures=("$tmp/Calculadora.apk" "$tmp/Calculadora-arm.apk" "$tmp/Futuro.apk")
python3 "$tests/fixture.py" "${fixtures[@]}"
"$tmp/build/android-ui-test" "${fixtures[@]}"
