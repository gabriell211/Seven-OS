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
    "$tests/probe.cpp" "$src/ApkInfo.cpp" "${qt_flags[@]}" -o "$tmp/probe"
python3 "$tests/prepare.py"
python3 "$tests/test.py" "$tmp/probe" "$@"
# Use the production command builder and process handling with an isolated fixture.
install -m 700 "$tests/waydroid-test.sh" "$tmp/waydroid-test"
mkdir -p "$tmp/state/rootfs" "$tmp/images" "$tmp/Folder with spaces"
touch "$tmp/state/waydroid.cfg" "$tmp/images/system.img" "$tmp/images/vendor.img" "$tmp/Folder with spaces/package.apk"
echo seven-android-1 > "$tmp/state/.seven-ready"
sed -e "s|/usr/bin/waydroid|$tmp/waydroid-test|g" -e "s|/var/lib/waydroid|$tmp/state|g" \
    -e "s|/usr/share/waydroid-extra/images|$tmp/images|g" -e 's/90000 /130 /g;s/paused(750)/paused(15)/g' \
    "$src/Device.cpp" > "$tmp/Device.cpp"
"$(pkg-config --variable=libexecdir Qt6Core)/moc" "$src/Phone.hpp" -o "$tmp/moc_Phone.cpp"
"${CXX:-c++}" -std=c++20 -Wall -Wextra -Werror -fPIC -I"$src" \
    "$tests/device.cpp" "$tmp/Device.cpp" "$src/Phone.cpp" "$src/ApkInfo.cpp" "$tmp/moc_Phone.cpp" \
    "${qt_flags[@]}" -o "$tmp/device"
python3 "$tests/../android-ui/fixture.py" "$tmp/native.apk" "$tmp/arm.apk" "$tmp/newer.apk"
DEVICE_LOG="$tmp/calls" timeout 30 "$tmp/device" "$tmp/arm.apk"
