#!/bin/bash
# Offline. Requires clang, GNU binutils with i386pe/i386pep, Mono mcs and the
# i386/x86_64 Wine import libraries. No Wine prefix or network is used here.
set -euo pipefail
cd "$(dirname "$0")"
export LC_ALL=C
WINEBASE=${WINEBASE:-/opt/wine-stable}
if [ -x compiler/usr/bin/clang-19 ]; then
    export LD_LIBRARY_PATH="$PWD/compiler/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    CXX=$PWD/compiler/usr/bin/clang-19
else
    CXX=${CXX:-clang-19}
fi
if [ -x compiler/usr/bin/mono-sgen ]; then
    export MONO_PATH="$PWD/compiler/usr/lib/mono/4.5"
    export MONO_CFG_DIR="$PWD/compiler/etc" LD_LIBRARY_PATH="$PWD/compiler/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    MCS=("$PWD/compiler/usr/bin/mono-sgen" "$MONO_PATH/mcs.exe")
    MONO=$PWD/compiler/usr/bin/mono-sgen
else
    MCS=(mcs)
    MONO=mono
fi
mkdir -p obj
native() {
    local bits=$1 target=$2 libdir="$WINEBASE/lib/wine/$3-windows" fmt=$4 symbol=$5
    "$CXX" --target="$target-pc-windows-msvc" -x c++ -std=c++17 -O1 -Wall -Wextra -Werror \
        -fno-exceptions -fno-rtti -fno-stack-protector -ffreestanding -fno-builtin \
        -c vc-runtime.cpp -o "obj/vc-$bits.obj"
    ld -m "$fmt" --subsystem console --no-insert-timestamp --nxcompat --dynamicbase \
        -e "$symbol" -s -o "vc-$bits.exe" "obj/vc-$bits.obj" \
        "$libdir/libmsvcp140.a" "$libdir/libvcruntime140.a" "$libdir/libkernel32.a"
    objdump -p "vc-$bits.exe" >"obj/vc-$bits.imports"
    grep -Ei 'DLL Name:|[[:space:]](memcpy|_Query_perf_frequency)$' "obj/vc-$bits.imports"
    for dll in msvcp140 vcruntime140 kernel32; do
        grep -Eiq "DLL Name: ${dll}[.]dll$" "obj/vc-$bits.imports"
    done
    grep -Eq '[[:space:]]memcpy$' "obj/vc-$bits.imports"
    grep -Eq '[[:space:]]_Query_perf_frequency$' "obj/vc-$bits.imports"
}
native x86 i686 i386 i386pe _entry
native x64 x86_64 x86_64 i386pep entry
objdump -f vc-x86.exe | grep -E "file format pei-i386$"
objdump -f vc-x64.exe | grep -E "file format pei-x86-64$"
"${MCS[@]}" -noconfig -deterministic+ -optimize+ -target:exe -platform:anycpu -out:framework.exe framework.cs
objdump -p framework.exe >obj/framework.imports
grep -Ei 'DLL Name: mscoree[.]dll' obj/framework.imports
grep -F _CorExeMain obj/framework.imports
"$MONO" framework.exe
sha256sum vc-x86.exe vc-x64.exe framework.exe
