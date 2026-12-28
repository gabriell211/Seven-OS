#!/usr/bin/env bash
set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
FILES="$ROOT_DIR/seven/package/seven-win/files"
TMP="$(mktemp -d)"

cleanup() {
    rm -rf "$TMP"
}
trap cleanup EXIT

mkdir -p "$TMP/bin" "$TMP/home" "$TMP/apps" "$TMP/etc/seven"
WINEXEC="$TMP/bin/seven-winexec"
WININSTALL="$TMP/bin/seven-wininstall"
cp "$FILES/seven-windows.conf" "$TMP/etc/seven/"
# Relocate only the absolute paths to this disposable package root.
sed 's|^CONFIG_FILE="/etc/|CONFIG_FILE="$(dirname "$0")/../etc/|' \
    "$FILES/seven-winexec" > "$WINEXEC"
sed 's|/usr/bin/seven-winexec|"$(dirname "$0")/seven-winexec"|' \
    "$FILES/seven-wininstall" > "$WININSTALL"
chmod +x "$WINEXEC" "$WININSTALL"

cat > "$TMP/bin/wine" <<'EOF'
#!/bin/sh
if [ "$1" = winepath.exe ]; then
    [ "$2" = -w ] && [ -f "$3" ] || exit 5
    printf 'Z:%s\n' "$3"
    exit 0
fi
printf '%s\n' "WINEPREFIX=$WINEPREFIX"
printf '%s\n' "WINEARCH=${WINEARCH-}"
printf '%s\n' "WINEDEBUG=$WINEDEBUG"
printf '%s\n' "SOFTWARE=${LIBGL_ALWAYS_SOFTWARE-}"
printf 'ARGS='
printf '<%s>' "$@"
printf '\n'
EOF
chmod +x "$TMP/bin/wine"

printf 'MZfake-pe\n' > "$TMP/apps/demo.exe"
printf 'fake-msi\n' > "$TMP/apps/setup.msi"
cp "$TMP/apps/setup.msi" "$TMP/apps/setup with spaces.MsI"
touch "$TMP/apps/not-an-installer.txt"

export PATH="$TMP/bin:$PATH"
export HOME="$TMP/home"
unset XDG_DATA_HOME SEVEN_WINE_BINARY SEVEN_WINDOWS_ENABLED SEVEN_WINDOWS_WINE_BINARY
unset SEVEN_WINDOWS_PREFIX SEVEN_WINDOWS_PREFIX_ROOT SEVEN_WINDOWS_ARCH SEVEN_WINDOWS_DEBUG WINEDEBUG

expect_failure() {
    if "$@" >/dev/null 2>&1; then
        echo "Unexpected success: $*" >&2
        exit 1
    fi
}

unset SEVEN_WINDOWS_DISPLAY LIBGL_ALWAYS_SOFTWARE
expect_failure env SEVEN_WINDOWS_DISPLAY=broken "$WINEXEC" "$TMP/apps/demo.exe"
software="$("$WINEXEC" --software "$TMP/apps/demo.exe" --x11)"
grep -Fxq 'SOFTWARE=1' <<<"$software"
grep -Fq '<--x11>' <<<"$software"
grep -Fxq 'Display: x11' <<<"$("$WINEXEC" --x11 --status)"
grep -Fxq 'Display: auto' <<<"$("$WINEXEC" --status)"
expect_failure "$WININSTALL" ""
expect_failure "$WININSTALL" "$TMP/apps/not-an-installer.txt"
expect_failure "$WINEXEC" "$TMP/apps/missing.exe"
expect_failure env SEVEN_WINDOWS_ENABLED=0 "$WINEXEC" "$TMP/apps/demo.exe"
expect_failure env SEVEN_WINDOWS_WINE_BINARY=missing-wine "$WINEXEC" "$TMP/apps/demo.exe"
expect_failure env SEVEN_WINDOWS_PREFIX=relative "$WINEXEC" "$TMP/apps/demo.exe"

exe_output="$("$WINEXEC" "$TMP/apps/demo.exe" --hello "Seven OS")"
msi_output="$("$WINEXEC" "$TMP/apps/setup.msi" /quiet)"
mixed_output="$("$WININSTALL" "$TMP/apps/setup with spaces.MsI" /qn)"
prefix_one="$("$WINEXEC" --prefix "$TMP/apps/demo.exe")"
prefix_two="$("$WINEXEC" --prefix "$TMP/apps/demo.exe")"

grep -q '^WINEARCH=$' <<<"$exe_output"
grep -q '<.*demo.exe><--hello><Seven OS>' <<<"$exe_output"
grep -Fq "<msiexec></i><Z:$TMP/apps/setup.msi></quiet>" <<<"$msi_output"
grep -Fq "<msiexec></i><Z:$TMP/apps/setup with spaces.MsI></qn>" <<<"$mixed_output"

[[ "$prefix_one" == "$prefix_two" ]]
[[ "$prefix_one" == *"/seven/windows/apps/demo.exe-"* ]]

override_prefix="$TMP/custom-prefix"
override_output="$(SEVEN_WINDOWS_PREFIX="$override_prefix" "$WINEXEC" "$TMP/apps/demo.exe")"
grep -q "^WINEPREFIX=$override_prefix$" <<<"$override_output"

forced_output="$(SEVEN_WINDOWS_ARCH=wow64 SEVEN_WINDOWS_DEBUG=+warn \
    SEVEN_WINDOWS_PREFIX_ROOT="$TMP/private" "$WINEXEC" "$TMP/apps/demo.exe")"
grep -q '^WINEARCH=wow64$' <<<"$forced_output"
grep -q '^WINEDEBUG=+warn$' <<<"$forced_output"
grep -Fq "WINEPREFIX=$TMP/private/demo.exe-" <<<"$forced_output"

installer_prefix="$("$WINEXEC" --prefix "$TMP/apps/setup.msi")"
mkdir -p "$installer_prefix/drive_c/Program Files/Seven Test"
printf 'MZinstalled\n' > "$installer_prefix/drive_c/Program Files/Seven Test/installed.exe"

installed_prefix="$("$WINEXEC" --prefix "$installer_prefix/drive_c/Program Files/Seven Test/installed.exe")"
[[ "$installed_prefix" == "$installer_prefix" ]]

installed_output="$("$WINEXEC" "$installer_prefix/drive_c/Program Files/Seven Test/installed.exe")"
grep -q "^WINEPREFIX=$installer_prefix$" <<<"$installed_output"

# Verify that the test actually sources the packaged config.
printf '\nSEVEN_WINDOWS_ENABLED=0\n' >> "$TMP/etc/seven/seven-windows.conf"
expect_failure "$WINEXEC" "$TMP/apps/demo.exe"
printf 'seven-win launcher unit tests: PASS\n'
