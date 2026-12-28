#!/bin/sh
# Run as a normal user, either against the host's offscreen platform or a
# running Wayland compositor in the guest.
set -eu
dir="${1:-/usr/bin}"
work="$(mktemp -d)"
pids=""
close_apps() {
    for pid in $pids; do
        kill "$pid" 2>/dev/null || true
        wait "$pid" || [ "$?" = 143 ] || return 1
    done
    pids=""
}
cleanup() {
    close_apps || true
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP

for app in seven-files seven-settings seven-monitor seven-store seven-games; do
    log="$work/$app.log"
    : > "$log"
    "$dir/$app" > "$log" 2>&1 &
    pid=$!
    pids="$pids $pid"
    count=0
    while ! grep -Fq "SEVEN_APP_FRAME_READY $app" "$log"; do
        kill -0 "$pid" 2>/dev/null && [ "$count" -lt 90 ] || break
        sleep 1
        count=$((count + 1))
    done
    cat "$log"
    grep -Fq "SEVEN_APP_FRAME_READY $app" "$log"
    if grep -Eq 'ReferenceError|TypeError|failed to load|Binding loop|Unable to assign' "$log"; then
        exit 1
    fi
done

for pid in $pids; do kill -0 "$pid"; done
close_apps
echo SEVEN_CLIENTS_OK
