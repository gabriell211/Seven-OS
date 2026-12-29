#!/usr/bin/env bash
# Build the out-of-tree APFS module for this exact kernel, plus host image tools.
set -Eeuo pipefail

die() { echo "[Seven] $*" >&2; exit 1; }
[[ $# == 3 && -n "$3" ]] || die "Usage: $0 <kernel-source> <kernel-output> <kernel-install>"
[[ $(uname -m) == x86_64 ]] || die "The APFS image builder requires an x86_64 host"
source_dir="$(realpath -e -- "$1")"
output_dir="$(realpath -e -- "$2")"
install_dir="$(realpath -m -- "$3")"
jobs="${JOBS:-$(nproc)}"
[[ -s "$output_dir/Module.symvers" && -s "$output_dir/include/config/kernel.release" ]] ||
    die "Build the kernel and modules before building APFS"
release="$(cat "$output_dir/include/config/kernel.release")"

driver_commit=9b5630a00531b96db73a3fee9dcae1011ed24ff6
driver_sha256=d3d39a042a2c4529ae84e56ff81dd4526bb23ecede992f0210427e79aa373c03
tools_commit=b9c4cb404f88ffab6c4f260bbab29a8fb4784907
tools_sha256=d2acd91f47c568a8fa6e5173f4232f8b4e666b686ca1425f61b7cd23a6cb83f6

TMPDIR="$(realpath -e -- "${TMPDIR:-/tmp}")"
export TMPDIR
work="$(mktemp -d "$TMPDIR/seven-apfs-build.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
fetch() {
    local name="$1" commit="$2" digest="$3"
    local archive="$work/$name.tar.gz"
    echo "[Seven] Fetching $name at $commit..."
    curl --fail --silent --show-error --location --proto '=https' --retry 3 \
        --connect-timeout 20 --max-time 120 "https://codeload.github.com/linux-apfs/$name/tar.gz/$commit" \
        --output "$archive"
    printf '%s  %s\n' "$digest" "$archive" | sha256sum -c --status - ||
        die "SHA-256 mismatch for $name"
    mkdir "$work/$name"
    tar -xzf "$archive" --strip-components=1 --no-same-owner -C "$work/$name"
}

fetch linux-apfs-rw "$driver_commit" "$driver_sha256"
fetch apfsprogs "$tools_commit" "$tools_sha256"

driver="$work/linux-apfs-rw"
# Use the pinned revision in place of genver.sh's Git metadata lookup.
printf '#define GIT_COMMIT "%s"\n' "${driver_commit:0:12}" > "$driver/version.h"
# Retain upstream's read-only default. Only the image builder opts in to writes.
make -C "$source_dir" O="$output_dir" M="$driver" -j"$jobs" APFS_CONFIG= modules
if grep -qx CONFIG_MODULE_SIG_FORCE=y "$output_dir/.config"; then
    "$output_dir/scripts/sign-file" sha256 "$output_dir/certs/signing_key.pem" \
        "$output_dir/certs/signing_key.x509" "$driver/apfs.ko"
fi
grep -aFq "vermagic=$release " "$driver/apfs.ko" ||
    die "APFS module does not match kernel release $release"

for tool in mkapfs apfsck; do
    make -C "$work/apfsprogs/$tool" -j"$jobs" GIT_COMMIT="${tools_commit:0:12}" \
        CFLAGS=-O2 LDFLAGS=-static
    "$work/apfsprogs/$tool/$tool" -v
done

install -Dm0644 "$driver/apfs.ko" "$install_dir/apfs.ko"
for tool in mkapfs apfsck; do
    install -Dm0755 "$work/apfsprogs/$tool/$tool" "$install_dir/apfs-tools/$tool"
done
echo "[Seven] APFS module and host utilities ready for $release"
