#!/usr/bin/env bash
# Recompila core e alloc com o mesmo ABI x86-64/SSE2 do kernel e do TLS.
# O modo "preparar" busca as dependências de rust-src uma vez.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-build}
args=(-Zjson-target-spec --target boot/x86_64-genesis.json --release --locked)
if [[ ${GENESIS_LAB:-0} == 1 ]]; then args+=(--features laboratorio); fi
case "$mode" in
    preparar) mode=check ;;
    build|clippy) args+=(--offline) ;;
    *) exit 2 ;;
esac
if [[ $mode = clippy ]]; then args+=(-- -D warnings); fi
RUSTC_BOOTSTRAP=1 cargo "$mode" -Zbuild-std=core,alloc,compiler_builtins \
    -Zbuild-std-features=compiler-builtins-mem "${args[@]}"
