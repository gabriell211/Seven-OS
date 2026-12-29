#!/usr/bin/env bash
# Integrate the real Qt controller and view with a private, offline helper.
set -Eeuo pipefail
tests="$(cd "$(dirname "$0")" && pwd)"
src="$tests/../package/seven-core-apps/files"
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT
export HOME="$temp/home" XDG_CONFIG_HOME="$temp/config" XDG_RUNTIME_DIR="$temp/runtime"
mkdir -m 700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"
export XDG_CACHE_HOME="$temp/cache" XDG_DATA_HOME="$temp/data"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$temp/no-session-bus" DBUS_SYSTEM_BUS_ADDRESS="unix:path=$temp/no-system-bus"
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
cat >"$temp/seven-steam" <<'HELPER'
#!/bin/sh
set -eu
echo "$*" >> "$HOME/commands"
case "$1" in
    games)
        if [ -f "$HOME/broken" ]; then echo '!'; exit 0; fi
        cat "$HOME/library" ;;
    play)
        test "$#" = 2
        case "$2" in
            1024) exit 0 ;;
            2048) exit 1 ;;
            *) exit 5 ;;
        esac ;;
    status)
        if [ -f "$HOME/blocked" ]; then echo "Sessão Live"; exit 2; fi
        if [ -f "$HOME/ready" ]; then echo "Pronto"; exit 0; fi
        echo "Prepare a Steam"; exit 1 ;;
    prepare)
        echo "Instalando bibliotecas…"; sleep 0.2
        if [ -f "$HOME/offline" ]; then echo 'Verifique a rede.' >&2; exit 2; fi
        touch "$HOME/ready"; echo 'Pronto' ;;
    launch)
        test -f "$HOME/ready"
        sleep 0.2
        if [ -f "$HOME/launch-error" ]; then echo "Falha ao abrir." >&2; exit 2; fi ;;
    *) exit 3 ;;
esac
HELPER
chmod +x "$temp/seven-steam"
sed "s|/usr/bin/seven-steam|$temp/seven-steam|" "$src/src/Steam.cpp" > "$temp/Steam.cpp"
cp "$src/src/Steam.hpp" "$tests/test-games.cpp" "$temp"
cat > "$temp/CMakeLists.txt" <<'CMAKE'
cmake_minimum_required(VERSION 3.21)
project(SevenGamesTest LANGUAGES CXX)
set(CMAKE_AUTOMOC ON)
find_package(Qt6 REQUIRED COMPONENTS Core Gui DBus Quick Qml Test)
qt_add_executable(games-test test-games.cpp Steam.cpp Steam.hpp
    "${art}/src/SystemBridge.cpp" "${art}/src/SystemBridge.hpp")
target_compile_features(games-test PRIVATE cxx_std_20)
target_include_directories(games-test PRIVATE "${art}/src")
target_link_libraries(games-test PRIVATE Qt6::Core Qt6::Gui Qt6::DBus Qt6::Quick Qt6::Qml Qt6::Test)
qt_add_resources(games-test "games" PREFIX "/seven" BASE "${art}"
    FILES "${art}/icons/seven-games.svg" "${art}/icons/search.svg"
          "${art}/icons/search-dark.svg" "${art}/icons/play-dark.svg")
CMAKE
cmake -S "$temp" -B "$temp/build" -Dart="$(realpath "$src/../../seven-desktop/files")"
cmake --build "$temp/build" --parallel "${JOBS:-2}"
"$temp/build/games-test" "$src/qml/Games.qml"
