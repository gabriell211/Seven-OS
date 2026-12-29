#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export LC_ALL=C
R=${WINEBASE:-/opt/wine-stable}/share/wine/mono/wine-mono-10.4.1/lib/mono
compiler=("${MCS:-mcs}")
if [ -n "${MONO_COMPILER_ROOT:-}" ]; then
    export MONO_PATH="$MONO_COMPILER_ROOT/usr/lib/mono/4.5"
    export MONO_CFG_DIR="$MONO_COMPILER_ROOT/etc"
    export LD_LIBRARY_PATH="$MONO_COMPILER_ROOT/usr/lib"
    compiler=("$MONO_COMPILER_ROOT/usr/bin/mono-sgen" "$MONO_PATH/mcs.exe")
fi
mkdir -p bin
for version in 2.0 3.0 3.5 4.0 4.5 4.5.1 4.5.2 4.6; do
    id=$(echo "$version" | tr -d .)
    ref="$R/$version-api"
    refs=()
    case "$version" in
      2.0) ;;
      3.0) ref="$R/2.0-api"; refs=(-r:"$ref/System.Runtime.Serialization.dll" -r:"$ref/System.Xml.dll");;
      3.5) ref="$R/2.0-api"; refs=(-r:"$ref/System.Core.dll");;
    esac
    echo "$version -> $ref"
    "${compiler[@]}" -noconfig -nostdlib -deterministic+ -optimize+ -warnaserror -target:library -platform:anycpu -r:"$ref/mscorlib.dll" "${refs[@]}" -define:"NET$id" -out:"bin/net$id.dll" Profile.cs
    case "$version" in
        2.0|4.0)
            major=$(echo "$version" | cut -c1)
            "${compiler[@]}" -noconfig -nostdlib -deterministic+ -optimize+ -warnaserror -target:exe -platform:anycpu -r:"$ref/mscorlib.dll" -define:"CLR$major" -out:"bin/range-clr$major.exe" Range.cs ;;
    esac
done
