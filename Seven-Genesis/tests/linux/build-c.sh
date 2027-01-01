#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p ../../.local/elf
export TMPDIR="$(cd ../../.local/elf && pwd)"
gcc -std=c11 -O2 -m64 -ffreestanding -nostdlib -static -no-pie -fno-pic \
    -fno-stack-protector -fno-asynchronous-unwind-tables -fno-ident \
    -Wl,--build-id=none,-z,noexecstack -o console.elf console.c
chmod 0644 console.elf
