#!/usr/bin/env bash
set -Eeuo pipefail

if [[ $# != 2 || -z "$1" || -z "$2" ]]; then
    echo "usage: build-win-smoke.sh <llvm-mingw> <output-directory>" >&2
    exit 2
fi
src="$(cd "$(dirname "${BASH_SOURCE[0]}")/win-smoke" && pwd)"
toolchain="$(cd "$1" && pwd)"
out="$2"
command -v wixl >/dev/null || { echo "Install wixl to build the test MSI." >&2; exit 1; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for target in x86_64:64 i686:32; do
    "$toolchain/bin/${target%:*}-w64-mingw32-clang" \
        -std=c11 -Wall -Wextra -Werror -Os -s "$src/probe.c" -o "$work/probe${target#*:}.exe"
done
cp "$src/probe.wxs" "$work/"
(cd "$work" && wixl -o probe.msi probe.wxs)

# Only the MSI contains the Win32 executable in the VM.
install -d "$out"
install -m 0644 "$work/probe64.exe" "$work/probe.msi" "$out/"
install -m 0755 "$src/run.sh" "$out/run.sh"
