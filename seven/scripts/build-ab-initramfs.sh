#!/usr/bin/env bash
# Build one signed-UKI input. The EROFS image must not include slot padding.
set -Eeuo pipefail
export LC_ALL=C
umask 022

fail() { echo "[Seven A/B] $*" >&2; exit 1; }
if [[ $# != 3 || ! $1 =~ ^[AB]$ || -z $2 ]]; then
    echo "Uso: build-ab-initramfs.sh A|B SAIDA.cpio.gz rootfs.erofs" >&2
    exit 2
fi
seven="$(cd "$(dirname "$0")/.." && pwd)"
slot=$1 out=$2 image=$3
init=$seven/board/seven/ab/init
map=$seven/board/seven/apfs/abnt2.bmap
busybox=${SEVEN_BUSYBOX:-$(command -v busybox || true)}
verity=${SEVEN_VERITYSETUP:-veritysetup}
for tool in "$verity" readelf cpio gzip; do
    command -v "$tool" >/dev/null || fail "Missing $tool"
done
[[ -f $busybox && -x $busybox ]] || fail "Install busybox-static or set SEVEN_BUSYBOX"
[[ -f $image && -s $image ]] || fail "Missing EROFS image"
[[ ! -L $out && ( ! -e $out || -f $out ) && ! $out -ef $image &&
    ! $out -ef $init && ! $out -ef $map && ! $out -ef $busybox ]] || fail "Invalid output path"
[[ -n ${SEVEN_CRYPT_ROOT:-} && -d $SEVEN_CRYPT_ROOT ]] || fail "Set SEVEN_CRYPT_ROOT"
crypt=$(realpath -e -- "$SEVEN_CRYPT_ROOT")
[[ $crypt != / && $(realpath -m -- "$out") != "$crypt/"* ]] || fail "Use an isolated cryptsetup tree"
[[ $(head -c 7 "$map") == bkeymap && $(stat -c %s "$map") == 33031 ]] ||
    fail "Mapa ABNT2 ausente ou inválido"
image=$(realpath -e -- "$image")
before=$(stat -Lc '%d:%i:%s:%y:%z' -- "$image")
bytes=$(stat -Lc %s -- "$image")
(( bytes >= 4096 && bytes <= 4608 * 1024 * 1024 && bytes % 4096 == 0 )) ||
    fail "Expected complete 4096-byte EROFS blocks within a 4608 MiB slot"
[[ $(od -An -tx1 -j1024 -N4 "$image" | tr -d '[:space:]') == e2e1f5e0 ]] ||
    fail "Missing EROFS superblock magic"

header=$(readelf -h -- "$busybox")
[[ $header == *ELF64* && $header == *X86-64* ]] || fail "Expected x86-64 BusyBox"
segments=$(readelf -l -- "$busybox")
[[ $segments != *INTERP* ]] || fail "Use a statically linked BusyBox"
applets=$("$busybox" --list)
commands=(sh mount mkdir blockdev sleep sync poweroff switch_root sha256sum cmp od
          umount setsid cp mv mktemp rmdir losetup loadkmap chmod chown stat)
for cmd in "${commands[@]}"; do
    grep -Fxq "$cmd" <<<"$applets" || fail "BusyBox lacks $cmd"
done

tmp=$(mktemp -d)
archive=
trap 'rm -rf -- "$tmp"; if [[ -n $archive ]]; then rm -f -- "$archive"; fi' EXIT
[[ $(realpath -e -- "$tmp") != "$crypt/"* ]] || fail "Use a TMPDIR outside SEVEN_CRYPT_ROOT"
mkdir -p -- "$(dirname -- "$out")"
archive=$(mktemp -- "$out.tmp.XXXXXX")

# Accept a minimal dependency tree, never a root filesystem with boot
# scripts, devices or files shadowing the trusted BusyBox and policy.
find "$crypt" -mindepth 1 -print0 >"$tmp/.crypt-files"
while IFS= read -r -d '' entry; do
    case "${entry#"$crypt"/}/" in
        usr/*|lib/*|lib64/*|etc/*) ;;
        *) fail "Unexpected path in cryptsetup tree" ;;
    esac
    if [[ -L $entry ]]; then
        [[ $(readlink -- "$entry") != /* && $(realpath -e -- "$entry") == "$crypt"/* ]] ||
            fail "External or dangling cryptsetup dependency"
    elif [[ ! -f $entry && ! -d $entry ]]; then
        fail "Unsupported cryptsetup dependency"
    fi
done <"$tmp/.crypt-files"
rm -f -- "$tmp/.crypt-files"
for tool in cryptsetup veritysetup; do
    binary=$crypt/usr/sbin/$tool
    [[ -f $binary && -x $binary ]] || fail "Missing /usr/sbin/$tool in dependency tree"
    header=$(readelf -h -- "$binary")
    [[ $header == *ELF64* && $header == *X86-64* ]] || fail "Expected x86-64 $tool"
    interpreter=$(readelf -l -- "$binary" |
        sed -n 's/.*Requesting program interpreter: \([^]]*\)\].*/\1/p')
    if [[ -n $interpreter ]]; then
        [[ $interpreter == /* && -x $crypt$interpreter ]] ||
            fail "Missing $tool interpreter"
    fi
done
for name in abnt2.bmap seven-apfs.cmdline seven-ab.{sha256,bytes,cmdline,tree,root}; do
    [[ ! -e $crypt/lib/$name && ! -L $crypt/lib/$name ]] ||
        fail "Cryptsetup dependency conflicts with boot policy"
done
cp -a -- "$crypt"/. "$tmp"/
# Keep lib/seven-ab.* as regular newc entries even if the dependency
# tree uses a merged /usr. The UKI verifier reads the CPIO without following
# symlinks. Forward the original library paths without duplicating them.
if [[ -L $tmp/lib ]]; then
    [[ $(realpath -e "$tmp/lib") == "$(realpath -e "$tmp/usr/lib")" ]] ||
        fail "Unsupported cryptsetup library layout"
    unlink "$tmp/lib"
    mkdir "$tmp/lib"
    for item in "$tmp/usr/lib/"*; do
        [[ -e $item || -L $item ]] || continue
        ln -s "../usr/lib/${item##*/}" "$tmp/lib/"
    done
fi
mkdir -p "$tmp"/{bin,lib,dev,proc,sys,run,newroot}
install -m 0755 -- "$busybox" "$tmp/bin/busybox"
for cmd in "${commands[@]}"; do ln -s busybox "$tmp/bin/$cmd"; done
install -m 0644 "$map" "$tmp/lib/abnt2.bmap"
sed "s/^slot=UNSET$/slot=$slot/" "$init" > "$tmp/init"
grep -Fxq "slot=$slot" "$tmp/init" || fail "Missing slot policy"
chmod 0755 "$tmp/init"

# Sign the complete N-byte filesystem, leaving unused slot space outside the
# mapping. Each 4 KiB format-1 hash block holds 128 SHA-256 digests.
digest=$(sha256sum < "$image")
digest=${digest%% *}
[[ $digest =~ ^[a-f0-9]{64}$ ]] || fail "Invalid EROFS SHA-256"
blocks=$((bytes / 4096))
tree=$tmp/lib/seven-ab.tree
"$verity" format --no-superblock --format=1 --hash=sha256 --salt="$digest" \
    --data-block-size=4096 --hash-block-size=4096 --data-blocks="$blocks" \
    --root-hash-file="$tmp/.root-hash" "$image" "$tree" >/dev/null
[[ $(stat -Lc '%d:%i:%s:%y:%z' -- "$image") == "$before" ]] ||
    fail "EROFS image changed during measurement"
verity_root=$(<"$tmp/.root-hash")
rm -f -- "$tmp/.root-hash"
[[ $verity_root =~ ^[0-9a-f]{64}$ ]] || fail "Invalid dm-verity root hash"
tree_bytes=0
while (( blocks > 1 )); do
    blocks=$(((blocks + 127) / 128))
    tree_bytes=$((tree_bytes + 4096 * blocks))
done
[[ $(stat -Lc %s -- "$tree") == "$tree_bytes" ]] || fail "Incorrect dm-verity tree size"
# A one-block filesystem has no intermediate digests. Supply a nonempty
# read-only loop backing file even in this case, for the hash device.
if (( tree_bytes == 0 )); then truncate -s 4096 "$tree"; fi
chmod 0644 "$tree"

printf '%s\n' "$verity_root" >"$tmp/lib/seven-ab.root"
printf '%s\n' "$digest" >"$tmp/lib/seven-ab.sha256"
printf '%s\n' "$bytes" >"$tmp/lib/seven-ab.bytes"
root_id=$(sed -n "s/^${slot,}_id=//p" "$init")
data_id=$(sed -n 's/^data_id=//p' "$init")
uuid='^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
[[ $root_id =~ $uuid && $data_id =~ $uuid && $root_id != "$data_id" ]] || fail "Invalid slot identifiers"
printf 'root=PARTUUID=%s rootwait ro rootfstype=erofs seven.slot=%s seven.data=PARTUUID=%s quiet loglevel=3\n' \
    "$root_id" "$slot" "$data_id" >"$tmp/lib/seven-ab.cmdline"
(
    cd "$tmp"
    find . -exec touch -h -d "@${SOURCE_DATE_EPOCH:-0}" {} +
    find . -print0 | sort -z | cpio --null --quiet --reproducible --owner=0:0 -o -H newc
) | gzip -n -9 > "$archive"
chmod 0644 "$archive"
mv -fT -- "$archive" "$out"
archive=
