#!/usr/bin/env bash
# Build with tiny inert ELF fixtures and run the actual early userspace helpers
# under the selected BusyBox. No device, real mount, TTY or VM is involved.
set -Eeuo pipefail
export LC_ALL=C SOURCE_DATE_EPOCH=1700000000
seven="$(cd "$(dirname "$0")/.." && pwd)"
build="$seven/scripts/build-apfs-initramfs.sh"
export SEVEN_BUSYBOX
SEVEN_BUSYBOX=$(realpath -e "${SEVEN_BUSYBOX:-$(command -v busybox)}")
unset SEVEN_APFS_EXPECTED_SHA256 SEVEN_APFS_EXPECTED_SIZE SEVEN_APFS_VERITY_ROOT SEVEN_APFS_VERITY_TREE
verity=${SEVEN_VERITYSETUP:-veritysetup}
command -v "$verity" >/dev/null || { echo "Install veritysetup or set SEVEN_VERITYSETUP." >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
export TMPDIR=$tmp
export SEVEN_CRYPT_ROOT=$tmp/crypt
mkdir -p crypt/usr/sbin crypt/usr/lib unpacked only
ln -s usr/lib crypt/lib
printf 'dependency\n' >crypt/usr/lib/libfixture.so
printf '.section .modinfo,"a"\n.asciz "name=apfs"\n.asciz "depends="\n' |
    as --64 -o apfs.ko
printf '.globl _start\n_start: ud2\n' | as --64 -o inert.o
ld -m elf_x86_64 -static -o crypt/usr/sbin/cryptsetup inert.o
cp crypt/usr/sbin/{cryptsetup,veritysetup}
# 129 blocks exercise two tree levels and zero-filled data.
truncate -s $((129 * 4096)) rootfs.apfs
printf 'test' 1<>rootfs.apfs
digest=$(sha256sum <rootfs.apfs)
digest=${digest%% *}

reject_build() {
    if "$build" apfs.ko archive.gz "$@" 2>/dev/null; then
        echo "Accepted invalid protected build" >&2
        exit 1
    fi
}
printf 'previous\n' >archive.gz
reject_build --expected
reject_build missing.apfs
ln -s /usr/bin/sh crypt/usr/lib/escape
reject_build rootfs.apfs
unlink crypt/usr/lib/escape
SEVEN_CRYPT_ROOT="$tmp/empty" reject_build rootfs.apfs
SEVEN_APFS_EXPECTED_SHA256="$digest" SEVEN_APFS_EXPECTED_SIZE=0 reject_build --expected
SEVEN_APFS_EXPECTED_SHA256="bad" SEVEN_APFS_EXPECTED_SIZE=4096 reject_build --expected
SEVEN_APFS_EXPECTED_SHA256="$digest" SEVEN_APFS_EXPECTED_SIZE=4096 reject_build
SEVEN_APFS_EXPECTED_SHA256="$digest" SEVEN_APFS_EXPECTED_SIZE=4096 reject_build rootfs.apfs
mv crypt/usr/sbin/veritysetup missing
reject_build rootfs.apfs
mv missing crypt/usr/sbin/veritysetup
[[ $(cat archive.gz) = previous ]]

"$build" apfs.ko archive.gz rootfs.apfs
original=$(sha256sum <archive.gz)
gzip -cd archive.gz | (cd unpacked && cpio --quiet --no-absolute-filenames -id \
    init lib/abnt2.bmap usr/sbin/{cryptsetup,veritysetup} 'lib/seven-apfs.*' lib/libfixture.so usr/lib/libfixture.so \
    bin/{sh,mount,blockdev,sha256sum,cmp,od,umount,setsid,cp,mv,mktemp,rmdir,losetup,loadkmap})
# The UKI verifier requires literal lib/seven-apfs.* entries in the archive.
policy=unpacked/lib
cmp crypt/usr/lib/libfixture.so unpacked/lib/libfixture.so
cmp crypt/usr/sbin/cryptsetup unpacked/usr/sbin/cryptsetup
cmp crypt/usr/sbin/veritysetup unpacked/usr/sbin/veritysetup
cmp "$seven/board/seven/apfs/abnt2.bmap" unpacked/lib/abnt2.bmap
grep -Fq 'loadkmap </lib/abnt2.bmap >/dev/tty1' unpacked/init
python3 - <<'KEYS'
import struct
from pathlib import Path
data = Path("unpacked/lib/abnt2.bmap").read_bytes()
assert data[:7] == b"bkeymap" and data[7:10] == b"\x01"*3
plain, shifted, altgr = (struct.unpack_from("<128H", data, 263+256*i) for i in range(3))
assert plain[39] == 0xbe7 and shifted[39] == 0xbc7
assert [plain[k] for k in (27, 43, 53, 86, 89)] == [91, 93, 59, 92, 47]
assert [shifted[k] for k in (27, 43, 53, 86, 89)] == [123, 125, 58, 124, 63]
assert (altgr[16], altgr[17]) == (47, 63)
print("PASS ABNT2, cedilha, punctuation, Shift and AltGr")
KEYS
grep -Fxq protected=1 unpacked/init
[[ $(cat "$policy/seven-apfs.bytes") = $((129 * 4096)) ]]
[[ $(cat "$policy/seven-apfs.sha256") = "$digest" ]]
for cmd in sh mount blockdev sha256sum cmp od umount setsid cp mv mktemp rmdir losetup loadkmap; do
    [[ $(readlink "unpacked/bin/$cmd") = busybox ]]
done
"$SEVEN_BUSYBOX" sh -n unpacked/init
sed -n 's/^    linux \/seven-kernel \(.*quiet loglevel=3\)$/\1/p' \
    "$seven/board/seven/grub-apfs.cfg" >cmdline
cmp cmdline "$policy/seven-apfs.cmdline"
grep -Fq 'cmp -s /proc/cmdline /lib/seven-apfs.cmdline || fail cmdline' unpacked/init
grep -Fq 'setsid -c /usr/sbin/cryptsetup open --type luks2' unpacked/init
grep -Fq '</dev/tty1 >/dev/tty1 2>&1' unpacked/init
grep -Fq 'root_dev=/dev/mapper/seven-system' unpacked/init
grep -Fq 'losetup -r ' unpacked/init
[[ $(grep -n 'verify_root .*|| fail root-integrity' unpacked/init | cut -d: -f1) -lt \
   $(grep -n 'unlock_data .*|| fail unlock' unpacked/init | cut -d: -f1) ]]
unlink archive.gz
tree=$policy/seven-apfs.tree
root_hash=$(cat "$policy/seven-apfs.root")
[[ $(stat -c %s "$tree") = 12288 ]]
opts=(--no-superblock --format=1 --hash=sha256 --data-block-size=4096
      --hash-block-size=4096 --salt="$digest" --data-blocks=129)
"$verity" verify "${opts[@]}" rootfs.apfs "$tree" "$root_hash"
cp "$tree" damaged
truncate -s 0 damaged
truncate -s 12288 damaged
if "$verity" verify "${opts[@]}" rootfs.apfs damaged "$root_hash" 2>/dev/null; then exit 1; fi
cp --sparse=always rootfs.apfs altered
printf x | dd of=altered bs=1 seek=524288 conv=notrunc status=none
if "$verity" verify "${opts[@]}" altered "$tree" "$root_hash" 2>/dev/null; then exit 1; fi
echo "PASS veritysetup verified the tree and rejected changed tree and data"
export SEVEN_APFS_EXPECTED_SHA256="$digest" SEVEN_APFS_EXPECTED_SIZE=$((129 * 4096))
export SEVEN_APFS_VERITY_ROOT="$root_hash" SEVEN_APFS_VERITY_TREE="$tree"
SEVEN_APFS_VERITY_TREE=altered reject_build --expected
SEVEN_APFS_VERITY_ROOT=bad reject_build --expected
SEVEN_APFS_EXPECTED_SIZE=12345 reject_build --expected
"$build" apfs.ko archive.gz --expected
[[ $(sha256sum <archive.gz) = "$original" ]]
unlink archive.gz
echo "PASS UKI inputs, exact command line, LUKS2 console wiring and reproducible initramfs"

# Keep the helper shell isolated from all host utilities including mount and
# blockdev. Source the definitions only, never the PID 1 entry point.
sed '/^boot() {/,$d' unpacked/init >helpers
for cmd in cat cmp cp mkdir mktemp mv od rmdir sha256sum stat ln grep; do
    ln -s "$SEVEN_BUSYBOX" "only/$cmd"
done
"$SEVEN_BUSYBOX" sh -eu -s "$tmp" "$policy" <<'CHECK'
tmp=$1
policy=$2
. ./helpers
PATH=$tmp/only
export PATH
reject() {
    if "$@"; then echo "Unexpected acceptance by $1" >&2; exit 1; fi
}
mkdir vars
guid=8be4df61-93ca-11d2-aa0d-00e098032b8c
sb=vars/SecureBoot-$guid
sm=vars/SetupMode-$guid
printf '\006\000\000\000\001' > "$sb"
printf '\006\000\000\000\000' > "$sm"
secure_boot vars
reject secure_boot absent 2>/dev/null
printf '\006\000\000\000\001' > "$sm"
reject secure_boot vars
printf '\006\000\000\000\000' > "$sm"
printf '\006\000\000\000\000' > "$sb"
reject secure_boot vars
printf '\006\000\000\000\001\000' > "$sb"
reject secure_boot vars
for extra in 'rw' 'init=/bin/sh' 'rdinit=/bin/sh' 'rootflags=x' 'seven.recovery=1' \
             'systemd.unit=rescue.target' 'console=ttyS0' 'seven.protected=0'; do
    printf '%s %s\n' "$(cat cmdline)" "$extra" > altered
    reject cmp -s altered "$policy/seven-apfs.cmdline"
done
printf '%s\ninit=/bin/sh\n' "$(cat cmdline)" > altered
reject cmp -s altered "$policy/seven-apfs.cmdline"
echo "PASS EFI states and rejected command-line changes"

readonly_value=1
blockdev() {
    case "$1" in
        --getro) echo "$readonly_value" ;;
        --getsize64) stat -c %s "$2" ;;
        *) return 1 ;;
    esac
}
read_policy "$policy"
verify_root rootfs.apfs
readonly_value=0
reject verify_root rootfs.apfs
readonly_value=1
printf x >short
reject verify_root short
printf x 1<>rootfs.apfs
reject verify_root rootfs.apfs
echo "PASS read-only, exact size and one-byte APFS tampering"

base=$tmp/root
system=$base/system
data=$base/data
target=$tmp/target
mkdir -p "$system/home/seven" "$data/upper/usr/bin" "$target/home"
echo ok > "$system/home/seven/seed"
echo altered > "$data/upper/usr/bin/service"
mount() { echo "$*" >>mounts-called; }
printf 'mapper %s/home ext4 rw,nosuid,nodev 0 0\n' "$target" >table
protected_layers "$target" table
grep -Fq "upperdir=$base/session/upper,workdir=$base/session/work" mounts-called
grep -Fq "bind $data/home $target/home" mounts-called
reject grep -Fq "$data/upper" mounts-called
[ "$(cat "$data/home/seven/seed")" = ok ]
echo retained > "$data/home/seven/seed"
prepare_home "$system" "$data"
[ "$(cat "$data/home/seven/seed")" = retained ]
for flags in rw rw,nosuid rw,nodev; do
    printf 'mapper %s/home ext4 %s 0 0\n' "$target" "$flags" >table
    reject home_mount_safe "$target" table
done
mkdir unsafe
ln -s "$system/home" unsafe/home
reject prepare_home "$system" unsafe
mkdir -p unsafe2/home
ln -s "$system" unsafe2/home/seven
reject prepare_home "$system" unsafe2
echo "PASS ephemeral overlay, persistent home only, nodev/nosuid, rejected symlinks"
CHECK
