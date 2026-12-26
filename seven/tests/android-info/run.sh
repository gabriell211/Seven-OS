#!/usr/bin/env bash
# Dependencies: C++20, pkg-config, Qt 6 Core, libarchive and Python 3.
# Optional arguments: paths to additional local APKs to inspect without installing.
set -Eeuo pipefail
tests="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
src="$tests/../../package/seven-android/files/src"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
flags="$(pkg-config --cflags --libs Qt6Core libarchive)"
read -ra qt_flags <<< "$flags"
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -fPIC -I"$src" \
    "$tests/probe.cpp" "$src/ApkInfo.cpp" "$src/AndroidImage.cpp" "${qt_flags[@]}" -o "$tmp/probe"
"$tmp/probe"
python3 "$tests/test.py" "$tmp/probe" "$@"
# Use the production command builder and process handling with an isolated fixture.
install -m 700 "$tests/adb-test.sh" "$tmp/adb-test"
sed "s|/usr/bin/adb|$tmp/adb-test|g" "$src/Device.cpp" > "$tmp/Device.cpp"
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -fPIC -I"$src" \
    "$tests/device.cpp" "$tmp/Device.cpp" "${qt_flags[@]}" -o "$tmp/device"
DEVICE_LOG="$tmp/calls" timeout 30 "$tmp/device"
