#!/usr/bin/env bash
# Host test (Qt 6.5+). The full compositor is exercised by the graphical VM boot.
set -Eeuo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp="$(mktemp -d)"
pid=""
cleanup() {
    if [[ -n "$pid" ]]; then
        kill "$pid" 2>/dev/null || :
        wait "$pid" 2>/dev/null || :
    fi
    rm -rf -- "$temp"
}
trap cleanup EXIT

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
for app in seven-files seven-settings seven-store seven-monitor; do
    log="$temp/$app.log"
    : > "$log"
    : >"$log"
    "$temp/core-apps/$app" >"$log" 2>&1 &
    pid=$!
    for attempt in {1..150}; do
        if grep -Fq "SEVEN_APP_FRAME_READY $app" "$log" || ! kill -0 "$pid" 2>/dev/null; then
            break
        fi
        sleep 0.1
    done
    cat "$log"
    grep -Fq "SEVEN_APP_FRAME_READY $app" "$log"
    if grep -Eq 'ReferenceError|TypeError|failed to load|Binding loop|Unable to assign' "$log"; then
        exit 1
    fi
    kill "$pid"
    wait "$pid" || [[ "$?" == 143 ]]
    pid=""
done
