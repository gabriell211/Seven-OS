#!/bin/bash
# Standalone PE32 + PE32+ probes. Offline, no Wine prefix required.
set -euo pipefail
cd "$(dirname "$0")"
export LC_ALL=C
WINEBASE=${WINEBASE:-/opt/wine-stable}
COMPILER_ROOT=${COMPILER_ROOT:-"$PWD/compiler"}
if [ -x "$COMPILER_ROOT/usr/bin/clang-19" ]; then
    export LD_LIBRARY_PATH="$COMPILER_ROOT/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    CXX="$COMPILER_ROOT/usr/bin/clang-19"
else
    CXX=${CXX:-clang-19}
fi
mkdir -p obj
native() {
    local bits=$1 target=$2 libdir="$WINEBASE/lib/wine/$3-windows" fmt=$4 symbol=$5 variant name
    local -a flags
    for variant in dx render; do
        flags=()
        if [ "$variant" = render ]; then flags=(-DRENDER); fi
        name=$variant-$bits
        "$CXX" --target="$target-pc-windows-msvc" -x c++ -std=c++17 -O1 -Wall -Wextra -Werror \
            -fno-exceptions -fno-rtti -fno-stack-protector -ffreestanding -fno-builtin \
            "${flags[@]}" -c directx.cpp -o "obj/$name.obj"
        ld -m "$fmt" --subsystem console --no-insert-timestamp --nxcompat --dynamicbase \
            -e "$symbol" -s -o "$name.exe" "obj/$name.obj" "$libdir/libkernel32.a"
        objdump -p "$name.exe" >"obj/$name.imports"
        test "$(grep -ic 'DLL Name:' "obj/$name.imports")" -eq 1
        grep -Eiq 'DLL Name: kernel32[.]dll$' "obj/$name.imports"
        objdump -f "$name.exe" | grep 'file format'
    done
}
native x86 i686 i386 i386pe _entry
native x64 x86_64 x86_64 i386pep entry
sha256sum dx-{x86,x64}.exe render-{x86,x64}.exe > SHA256SUMS
