#!/usr/bin/env bash
# Keep the historical CI entry point. No display server or Android image is needed.
set -Eeuo pipefail
tests="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
umask 077
# Redirect dependencies in a disposable copy only. The production executable
# has no switches, environment overrides or test mode to bypass Seven Guard.
cp -R "$tests/../../package/seven-android/files" "$tmp/source"
sed -i -e "s|/usr/bin/waydroid|$tmp/waydroid|g" -e "s|/var/lib/waydroid|$tmp/state|g" \
       -e "s|/usr/share/waydroid-extra/images|$tmp/images|g" -e "s|/usr/bin/systemctl|$tmp/prepare|g" \
       -e 's/90000 /180 /g;s/paused(750)/paused(20)/g' "$tmp/source/src/Device.cpp"
sed -i "s|/usr/bin/seven-scan|$tmp/seven-scan|g" "$tmp/source/src/Phone.cpp"
cmake -S "$tmp/source" -B "$tmp/build"
cmake --build "$tmp/build" --parallel "${JOBS:-2}"
if readelf -d "$tmp/build/seven-android" | grep -E 'libQt6(Gui|Quick|Qml|Widgets)'; then
    echo 'Unexpected GUI dependency' >&2
    exit 1
fi
install -m700 "$tests/../android-info/waydroid-test.sh" "$tmp/waydroid"
# Use the same system Python bindings as the D-Bus service tests.
/usr/bin/python3 -B "$tests/test.py" "$tmp"
