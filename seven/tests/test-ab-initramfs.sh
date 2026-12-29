#!/usr/bin/env bash
# Offline unit tests with a synthetic EROFS header and inert x86-64 binaries.
# Exercise the real veritysetup algorithm and BusyBox policy without mounts.
set -Eeuo pipefail
export LC_ALL=C SOURCE_DATE_EPOCH=1700000000
seven=$(cd "$(dirname "$0")/.." && pwd)
build=$seven/scripts/build-ab-initramfs.sh
export SEVEN_BUSYBOX
SEVEN_BUSYBOX=$(realpath -e "${SEVEN_BUSYBOX:-$(command -v busybox)}")
verity=${SEVEN_VERITYSETUP:-veritysetup}
command -v "$verity" >/dev/null
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
export TMPDIR=$tmp SEVEN_CRYPT_ROOT=$tmp/crypt
mkdir -p crypt/usr/{sbin,lib} only A B
ln -s usr/lib crypt/lib
printf '.globl _start\n_start: ud2\n' | as --64 -o inert.o
ld -m elf_x86_64 -static -o crypt/usr/sbin/cryptsetup inert.o
cp crypt/usr/sbin/{cryptsetup,veritysetup}
# 129 blocks exercise two levels in the hash tree.
truncate -s $((129 * 4096)) rootfs.erofs
printf '\342\341\365\340' | dd of=rootfs.erofs conv=notrunc bs=1 seek=1024 status=none
digest=$(sha256sum <rootfs.erofs)
digest=${digest%% *}
reject() {
    if "$@" >rejected.log 2>&1; then echo "Unexpected acceptance by $1" >&2; exit 1; fi
}
echo previous >archive.gz
reject bash "$build" C archive.gz rootfs.erofs
reject bash "$build" A archive.gz missing
reject bash "$build" A rootfs.erofs rootfs.erofs
truncate -s 8192 invalid
reject bash "$build" A archive.gz invalid
cp rootfs.erofs invalid
truncate -s +1 invalid
reject bash "$build" A archive.gz invalid
truncate -s $((4608 * 1048576 + 4096)) invalid
reject bash "$build" A archive.gz invalid
ln -s /usr/bin/sh crypt/usr/lib/escape
reject bash "$build" B archive.gz rootfs.erofs
unlink crypt/usr/lib/escape
touch crypt/usr/lib/seven-apfs.cmdline
reject bash "$build" A archive.gz rootfs.erofs
unlink crypt/usr/lib/seven-apfs.cmdline
mv crypt/usr/sbin/veritysetup held
reject bash "$build" A archive.gz rootfs.erofs
mv held crypt/usr/sbin/veritysetup
[[ $(cat archive.gz) == previous ]]
for slot in A B; do
    bash "$build" "$slot" "$slot.gz" rootfs.erofs
    gzip -dc "$slot.gz" | (cd "$slot"; cpio --quiet --no-absolute-filenames -id)
    "$SEVEN_BUSYBOX" sh -n "$slot/init"
    grep -Fxq "slot=$slot" "$slot/init"
    cmp "$seven/board/seven/apfs/abnt2.bmap" "$slot/lib/abnt2.bmap"
    grep -Fq 'loadkmap </lib/abnt2.bmap >/dev/tty1' "$slot/init"
    grep -Fq 'setsid -c /usr/sbin/cryptsetup open --type luks2' "$slot/init"
    # Inspect the literal expression in the archived init.
    # shellcheck disable=SC2016
    grep -Fq -- '--data-blocks="$((bytes / 4096))"' "$slot/init"
    [[ $(grep -n 'verify_root .*|| fail root-integrity' "$slot/init" | cut -d: -f1) -lt \
       $(grep -n 'unlock_data .*|| fail unlock' "$slot/init" | cut -d: -f1) ]]
    [[ $(cat "$slot/lib/seven-ab.sha256") == "$digest" ]]
    [[ $(cat "$slot/lib/seven-ab.bytes") == $((129 * 4096)) ]]
    [[ $(stat -c %s "$slot/lib/seven-ab.tree") == 12288 ]]
    [[ ! -e $slot/lib/apfs.ko && ! -e $slot/lib/seven-apfs.cmdline ]]
    sed '/^boot() {/,$d' "$slot/init" >"$slot/helpers"
done
bash "$build" A archive.gz rootfs.erofs
cmp A.gz archive.gz
cmp A/lib/seven-ab.tree B/lib/seven-ab.tree
reject cmp A/lib/seven-ab.cmdline B/lib/seven-ab.cmdline

# UKI parser accepts either single policy and rejects a mixed command line.
python3 -B - "$seven/scripts/seven-uki-check.py" <<'PY'
import gzip, pathlib, runpy, subprocess, sys
from types import ModuleType
# command_line reads CPIO only and has no dependency on a PE parser.
sys.modules['pefile'] = ModuleType('pefile')
read = runpy.run_path(sys.argv[1])['command_line']
for slot in ('A', 'B'):
    assert read(slot + '.gz') + b'\n' == pathlib.Path(slot + '/lib/seven-ab.cmdline').read_bytes()
pathlib.Path('lib').mkdir()
pathlib.Path('lib/seven-apfs.cmdline').write_bytes(b'old\n')
pathlib.Path('lib/seven-ab.cmdline').write_bytes(b'new\n')
for names in (['apfs'], ['apfs','ab'], ['ab','ab'], []):
    paths = ''.join('lib/seven-' + name + '.cmdline\n' for name in names)
    raw = subprocess.check_output(['cpio','--quiet','-o','-H','newc'], input=paths.encode())
    pathlib.Path('cmd.gz').write_bytes(gzip.compress(raw))
    if len(names) == 1:
        assert read('cmd.gz') == b'old'
        continue
    try:
        read('cmd.gz')
    except ValueError:
        pass
    else:
        raise AssertionError('missing or duplicate policy')
PY
echo 'PASS A/B, ABNT2, reproducible CPIO and unique UKI command line'
tree=A/lib/seven-ab.tree
hash=$(cat A/lib/seven-ab.root)
opts=(--no-superblock --format=1 --hash=sha256 --data-block-size=4096
      --hash-block-size=4096 --salt="$digest" --data-blocks=129)
cp rootfs.erofs padded
truncate -s 4608M padded
printf 'outside' | dd of=padded bs=1 seek=$((129 * 4096)) conv=notrunc status=none
"$verity" verify "${opts[@]}" padded "$tree" "$hash"
truncate -s 12288 damaged
reject "$verity" verify "${opts[@]}" padded damaged "$hash"
printf 'x' | dd of=padded bs=1 seek=524288 conv=notrunc status=none
reject "$verity" verify "${opts[@]}" padded "$tree" "$hash"
echo 'PASS real veritysetup, fixed slot, data limit, tree and data corruption'

for cmd in cat cmp cp mkdir mktemp mv od rmdir sha256sum stat ln grep rm; do
    ln -s "$SEVEN_BUSYBOX" "only/$cmd"
done
"$SEVEN_BUSYBOX" sh -eu -s "$tmp" <<'CHECK'
tmp=$1
reject() { if "$@"; then echo "Unexpected acceptance by $1" >&2; exit 1; fi; }
for boot_slot in A B; do
    . "./$boot_slot/helpers"
    PATH=$tmp/only
    export PATH
    policy=$boot_slot/lib
    cmd=$policy/seven-ab.cmdline
    check_cmdline "$cmd" "$cmd"
    printf '%s init=/bin/sh\n' "$(cat "$cmd")" >extra
    reject check_cmdline extra "$cmd"
    reject check_cmdline extra extra
    reject check_cmdline A/lib/seven-ab.cmdline B/lib/seven-ab.cmdline
    if [ "$slot" = A ]; then
        reject check_cmdline B/lib/seven-ab.cmdline B/lib/seven-ab.cmdline
    else
        reject check_cmdline A/lib/seven-ab.cmdline A/lib/seven-ab.cmdline
    fi
    for number in 2 3 4; do
        dir=block/vda/vda$number
        mkdir -p "$dir"
        echo "$number" >"$dir/partition"
        case "$number" in 2) id=$a_id ;; 3) id=$b_id ;; 4) id=$data_id ;; esac
        echo "PARTUUID=$id" >"$dir/uevent"
    done
    scan block
    if [ "$slot" = A ]; then [ "$root_dev" = /dev/vda2 ]; else [ "$root_dev" = /dev/vda3 ]; fi
    [ "$data_dev" = /dev/vda4 ]
    mkdir -p block/vdb
    mv block/vda/vda3 block/vdb/vdb3
    reject scan block
    cp -a block/vdb/vdb3 block/vda/vda3
    reject scan block
    rm -r block/vdb/vdb3
    echo 3 >block/vda/vda4/partition
    reject scan block
done
mkdir vars
guid=8be4df61-93ca-11d2-aa0d-00e098032b8c
printf '\006\000\000\000\001' >vars/SecureBoot-$guid
printf '\006\000\000\000\000' >vars/SetupMode-$guid
secure_boot vars
printf '\006\000\000\000\001' >vars/SetupMode-$guid
reject secure_boot vars
echo 'PASS fixed slot bindings, GPT conflicts, EFI state and exact command line'

blockdev() {
    case "$1" in
        --getro) echo "$ro_value" ;;
        --getsize64) stat -c %s "$2" ;;
        *) return 1 ;;
    esac
}
ro_value=1
cp -a "$policy" broken
for size in 0 4095 4831842304; do
    echo "$size" >broken/seven-ab.bytes
    reject read_policy broken
done
read_policy "$policy"
readonly_image padded "$slot_bytes"
reject verify_root padded
verify_root rootfs.erofs
ro_value=0
reject verify_root rootfs.erofs
ro_value=1
echo changed 1<>rootfs.erofs
reject verify_root rootfs.erofs

base=$tmp/runtime
system=$base/system
data=$base/data
target=$tmp/target
mkdir -p "$system/home/seven" "$data/@home" "$data/@apps" "$data/@snapshots" "$target/home"
echo seed >"$system/home/seven/file"
stat() { if [ "$2" = %i ]; then echo 256; else "$tmp/only/stat" "$@"; fi; }
mount() { echo "$*" >>mounts; }
chown() { echo "$*" >>owners; }
chmod() { echo "$*" >>modes; }
printf 'mapper %s btrfs rw,nosuid,nodev,noexec,subvolid=5,subvol=/ 0 0\n' "$data" >table
printf 'mapper %s/home btrfs rw,nosuid,nodev,subvol=/@home 0 0\n' "$target" >>table
printf 'mapper %s/opt/seven-apps btrfs rw,nosuid,nodev,subvol=/@apps 0 0\n' "$target" >>table
protected_layers "$target" table
grep -Fq "upperdir=$base/session/upper,workdir=$base/session/work" mounts
grep -Fq "0700 $data" modes
grep -Fq "0755 $target/home" modes
grep -Fq "subvol=/@apps /dev/mapper/seven-data $target/opt/seven-apps" mounts
reject grep -Fq "$data/upper" mounts
[ "$(cat "$target/home/seven/file")" = seed ]
echo persisted >"$target/home/seven/file"
prepare_home "$system" "$target/home"
[ "$(cat "$target/home/seven/file")" = persisted ]
mkdir unsafe
ln -s "$system/home/seven" unsafe/seven
reject prepare_home "$system" unsafe
for flags in rw rw,nosuid rw,nodev ro,nosuid,nodev; do
    printf 'mapper %s/home btrfs %s,subvol=/@home 0 0\n' "$target" "$flags" >bad
    reject check_btrfs "$target/home" subvol=/@home bad
done
reject check_btrfs "$target/home" subvol=/@apps table
marker=$data/@snapshots/.restaurando
mv "$data/@home" "$data/old"
mkdir "$marker"
if check_subvolumes "$data"; then exit 1; else [ "$?" = 2 ]; fi
rmdir "$marker"
ln -s missing "$marker"
if check_subvolumes "$data"; then exit 1; else [ "$?" = 2 ]; fi
rm "$marker"
reject check_subvolumes "$data"
mv "$data/old" "$data/@home"
echo interrupted >"$marker"
reject check_subvolumes "$data"
rm "$marker"
check_subvolumes "$data"
stat() { echo 300; }
reject check_subvolumes "$data"
echo 'PASS mapping size, SHA-256, ephemeral overlay, Btrfs mounts, seeding and interrupted restore'
CHECK
echo SEVEN_AB_INITRAMFS_OK
