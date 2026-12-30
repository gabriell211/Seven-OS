#!/usr/bin/env bash
set -Eeuo pipefail
tests="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
src="$tests/../package/seven-desktop/files/src"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_RUNTIME_DIR="$tmp/runtime"
export QT_QPA_PLATFORM=offscreen
mkdir -m 700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR" "$tmp/bin"

# No real network, audio or application commands are allowed during this test.
cp "$src/SystemBridge.hpp" "$tests/test-system-bridge.cpp" "$tmp/"
store="$tests/../package/seven-core-apps/files/src"
for module in Catalog Steam Transfer; do
    cp "$store/$module.hpp" "$tmp/"
    sed "s|/usr/bin/|$tmp/bin/|g" "$store/$module.cpp" > "$tmp/$module.cpp"
done
sed -e "s|/usr/bin/|$tmp/bin/|g" -e "s|/proc/cmdline|$tmp/home/cmdline|g" \
    -e "s|/sys/class/dmi/id/product_name|$tmp/home/product|g" \
    -e "s|/var/lib/seven/first-boot|$tmp/home/first-boot|g" \
    "$src/SystemBridge.cpp" > "$tmp/SystemBridge.cpp"
cat > "$tmp/bin/tool" <<'TOOL'
#!/bin/sh
set -eu
case "${0##*/}" in
    seven-catalog)
        case "$*" in
            list)
                installed=false
                if test -e "$HOME/installed"; then installed=true; fi
                echo '{"ok":true,"live":false,"apps":[{"id":"galculator","title":"Galculator","category":"Utilitários","installed":'"$installed"',"updateAvailable":true}]}' ;;
            "install galculator")
                if test ! -e "$HOME/online"; then echo '{"ok":false}'; exit 1; fi
                touch "$HOME/installed"
                echo '{"ok":true}' ;;
            "update galculator"|refresh) echo '{"ok":true}' ;;
            "launch galculator")
                test "$#" = 2 && test "$QT_QPA_PLATFORM" = wayland && test "$WAYLAND_DISPLAY" = wayland-0
                touch "$HOME/galculator-launched" ;;
            *) exit 2 ;;
        esac ;;
    seven-steam)
        case "$*" in
            status) exit 1 ;;
            prepare) echo "Pronto" ;;
            launch) touch "$HOME/steam-launched" ;;
            *) exit 2 ;;
        esac ;;
    nmcli)
        [ "$LC_ALL" = C ]
        case "$1" in
            radio) [ "$2" = wifi ] && [ "$3" = off ]; echo disabled > "$HOME/wifi" ;;
            --terse) echo "enabled:$(cat "$HOME/wifi")" ;;
            *) exit 1 ;;
        esac ;;
    wpctl)
        [ "$LC_ALL" = C ]
        case "$1" in
            set-mute) echo '[MUTED]' > "$HOME/mute" ;;
            set-volume)
                [ "$2" = --limit ] && [ "$3" = 1.0 ] && [ "$4" = '@DEFAULT_AUDIO_SINK@' ]
                echo "$5" >> "$HOME/requests"
                [ "$5" = '73%' ] || exit 1
                echo 0.73 > "$HOME/volume" ;;
            get-volume) echo "Volume: $(cat "$HOME/volume") $(cat "$HOME/mute")" ;;
            *) exit 1 ;;
        esac ;;
    seven-android)
        [ "$#" = 2 ] && [ "$1" = --launch ] || exit 1
        printf '%s\n' "$2" > "$HOME/android-package" ;;
    seven-setup)
        [ "$#" = 1 ] && [ "$QT_QPA_PLATFORM" = wayland ] && [ "$WAYLAND_DISPLAY" = wayland-0 ] || exit 1
        printf '%s\n' "$1" > "$HOME/setup-request" ;;
    seven-browser|seven-files) exit 0 ;;
    *) exit 1 ;;
esac
TOOL
chmod +x "$tmp/bin/tool"
for command in nmcli wpctl seven-browser seven-files seven-android seven-setup seven-catalog seven-steam; do
    ln -s tool "$tmp/bin/$command"
done
echo enabled > "$HOME/wifi"
echo 0.30 > "$HOME/volume"
: > "$HOME/mute"
cat > "$tmp/CMakeLists.txt" <<'CMAKE'
cmake_minimum_required(VERSION 3.21)
project(SevenBridgeTest LANGUAGES CXX)
set(CMAKE_AUTOMOC ON)
find_package(Qt6 REQUIRED COMPONENTS Core DBus Gui)
add_executable(bridge-test test-system-bridge.cpp SystemBridge.cpp SystemBridge.hpp
    Catalog.cpp Catalog.hpp Steam.cpp Steam.hpp Transfer.cpp Transfer.hpp)
target_compile_features(bridge-test PRIVATE cxx_std_20)
target_link_libraries(bridge-test PRIVATE Qt6::Core Qt6::DBus Qt6::Gui)
CMAKE
cmake -S "$tmp" -B "$tmp/build"
cmake --build "$tmp/build" --parallel "${JOBS:-2}"
"$tmp/build/bridge-test"
if command -v dbus-run-session >/dev/null; then
    dbus-run-session -- "$tmp/build/bridge-test" android-notices
fi
mkdir -p "$tmp/item-test/config"
HOME="$tmp/item-test" XDG_CONFIG_HOME="$tmp/item-test/config" XDG_DATA_HOME="$tmp/item-test/data" "$tmp/build/bridge-test" desktop-items
mkdir -p "$tmp/store-test/config"
HOME="$tmp/store-test" XDG_CONFIG_HOME="$tmp/store-test/config" XDG_DATA_HOME="$tmp/store-test/data" "$tmp/build/bridge-test" store-shortcuts
cp "$tmp/build/bridge-test" "$tmp/bin/seven-desktop"
XDG_CONFIG_HOME="$HOME/.config" XDG_CURRENT_DESKTOP=Seven XDG_SESSION_TYPE=wayland "$tmp/bin/seven-desktop" session
