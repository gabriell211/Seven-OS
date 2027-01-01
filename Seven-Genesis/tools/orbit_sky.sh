#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
cc -std=c11 -Wall -Wextra -O2 tools/lake.c -o "$dir/read" -l:libcairo.so.2
"$dir/read" assets/orbit.png > "$dir/raw"
rustc -O --edition=2021 tools/orbit_sky.rs -o "$dir/pack"
"$dir/pack" "$dir/raw" "$dir/orbit.slk"
if [[ ${1:-} == --check ]];then
    cmp "$dir/orbit.slk" assets/orbit.slk
else
    install -m 0644 "$dir/orbit.slk" assets/orbit.slk
fi
sha256sum assets/orbit.slk
