#!/bin/sh
set -eu

[ "$(id -u)" != 0 ] || { echo "Run as an unprivileged user." >&2; exit 1; }
base="$(cd "$(dirname "$0")" && pwd)"
cd "$base"
export PATH=/usr/bin:/bin
unset SEVEN_WINDOWS_PREFIX SEVEN_WINDOWS_ARCH SEVEN_WINDOWS_WINE_BINARY SEVEN_WINE_BINARY
unset WINEPREFIX WINEARCH WINEDEBUG
export WINEDLLOVERRIDES='winemenubuilder.exe,mscoree,mshtml=d'
if [ -x "$base/components/run-tests.sh" ]; then
    # Exercise the shared offline Mono installation during creation of the prefix.
    export WINEDLLOVERRIDES='winemenubuilder.exe,mshtml=d'
fi
umask 077
work="$(mktemp -d /tmp/seven-wine.XXXXXXXX)"
prefix=""
cleanup() {
    if [ -n "$prefix" ] && [ -d "$prefix" ]; then
        WINEPREFIX="$prefix" wineserver -k >/dev/null 2>&1 || true
        WINEPREFIX="$prefix" wineserver -w || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

export SEVEN_WINDOWS_PREFIX_ROOT="$work/apps"
requested_prefix="$(seven-winexec --prefix "$base/probe.msi")"
case "$requested_prefix" in
    "$work"/apps/probe.msi-*) prefix="$requested_prefix" ;;
    *) echo "Expected a private Wine prefix." >&2; exit 1 ;;
esac

echo "Seven: running Win64 probe"
SEVEN_WINDOWS_PREFIX="$prefix" seven-winexec "$base/probe64.exe" > "$work/pe64.out"
pe64="$(cat "$work/pe64.out")"
[ "$pe64" = SEVEN_PE64 ] || { echo "Missing Win64 output." >&2; exit 1; }

echo "Seven: installing Win32 probe from MSI"
installed="$prefix/drive_c/SevenSmoke/probe32.exe"
[ ! -e "$installed" ]
seven-wininstall "$base/probe.msi" /qn 'INSTALLDIR=C:\SevenSmoke'
[ -s "$installed" ] || { echo "MSI failed to install probe32.exe." >&2; exit 1; }
[ "$(seven-winexec --prefix "$installed")" = "$prefix" ]

echo "Seven: running installed Win32 probe"
seven-winexec "$installed" > "$work/pe32.out"
pe32="$(cat "$work/pe32.out")"
[ "$pe32" = SEVEN_PE32 ] || { echo "Missing Win32 output." >&2; exit 1; }

if [ -x "$base/components/run-tests.sh" ]; then
    SEVEN_WINDOWS_PREFIX="$prefix" "$base/components/run-tests.sh"
fi

trap - EXIT
cleanup
echo SEVEN_WIN_SMOKE_OK
