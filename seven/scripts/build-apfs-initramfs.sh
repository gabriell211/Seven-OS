#!/usr/bin/env bash
set -Eeuo pipefail
export LC_ALL=C
umask 022

if [[ ( $# != 2 && $# != 3 ) || -z ${2:-} ]]; then
    echo "usage: build-apfs-initramfs.sh <apfs.ko> <output.cpio.gz> [<rootfs.apfs>|--expected]" >&2
    exit 2
fi
seven="$(cd "$(dirname "$0")/.." && pwd)"
module=$1
out=$2
busybox=${SEVEN_BUSYBOX:-$(command -v busybox || true)}
fail() { echo "[Seven] $*" >&2; exit 1; }

[[ -f $module && -s $module ]] || fail "Missing apfs.ko"
[[ -f $busybox && -x $busybox ]] || fail "Install busybox-static or set SEVEN_BUSYBOX"
[[ ! -L $out && ( ! -e $out || -f $out ) && ! $out -ef $module && ! $out -ef $busybox ]] ||
    fail "Invalid output path"
protected=0
if [[ $# == 3 ]]; then
    protected=1
    if [[ $3 == --expected ]]; then
        # For image builders that already measured the final GPT partition.
        digest=${SEVEN_APFS_EXPECTED_SHA256:-}
        bytes=${SEVEN_APFS_EXPECTED_SIZE:-}
        verity_root=${SEVEN_APFS_VERITY_ROOT:-}
        verity_tree=${SEVEN_APFS_VERITY_TREE:-}
        [[ $verity_root =~ ^[0-9a-f]{64}$ && -s $verity_tree && -f $verity_tree &&
            ! $out -ef $verity_tree ]] || fail "Expected the dm-verity root hash and hash tree"
    else
        [[ -f $3 && -s $3 && ! $out -ef $3 ]] || fail "Invalid APFS image"
        [[ ! -v SEVEN_APFS_EXPECTED_SHA256 && ! -v SEVEN_APFS_EXPECTED_SIZE &&
            ! -v SEVEN_APFS_VERITY_ROOT && ! -v SEVEN_APFS_VERITY_TREE ]] ||
            fail "Choose an APFS image or --expected, not both"
        verity=${SEVEN_VERITYSETUP:-veritysetup}
        command -v "$verity" >/dev/null || fail "Missing veritysetup for protected build"
        before=$(stat -Lc '%d:%i:%s:%y:%z' -- "$3")
        bytes=$(stat -Lc %s -- "$3")
        digest=$(sha256sum < "$3")
        digest=${digest%% *}
        [[ $(stat -Lc '%d:%i:%s:%y:%z' -- "$3") == "$before" ]] ||
            fail "APFS image changed during measurement"
    fi
    [[ $digest =~ ^[a-f0-9]{64}$ && $bytes =~ ^[1-9][0-9]{0,17}$ ]] ||
        fail "Expected a complete SHA-256 and APFS partition size in bytes"
    (( bytes >= 8192 && bytes % 4096 == 0 )) || fail "APFS requires full 4096-byte blocks"
    [[ -n ${SEVEN_CRYPT_ROOT:-} && -d $SEVEN_CRYPT_ROOT ]] ||
        fail "Protected images require SEVEN_CRYPT_ROOT"
    crypt=$(realpath -e -- "$SEVEN_CRYPT_ROOT")
    [[ $crypt != / ]] || fail "Use an isolated cryptsetup tree"
elif [[ -v SEVEN_APFS_EXPECTED_SHA256 || -v SEVEN_APFS_EXPECTED_SIZE ||
        -v SEVEN_APFS_VERITY_ROOT || -v SEVEN_APFS_VERITY_TREE ]]; then
    fail "Specify --expected explicitly for a pre-measured root"
fi
for tool in readelf cpio gzip; do
    command -v "$tool" >/dev/null || fail "Missing $tool"
done
for elf in "$module" "$busybox"; do
    header=$(readelf -h -- "$elf")
    [[ $header == *ELF64* && $header == *X86-64* ]] || fail "Expected x86-64 ELF: $elf"
done
metadata=$(readelf -p .modinfo -- "$module")
grep -q ' name=apfs$' <<<"$metadata" || fail "Expected the APFS kernel module"
grep -q ' depends=$' <<<"$metadata" || fail "apfs.ko needs additional modules"
segments=$(readelf -l -- "$busybox")
[[ $segments != *INTERP* ]] || fail "Use a statically linked BusyBox"
applets=$("$busybox" --list)
commands=(sh mount insmod mkdir blockdev sleep sync poweroff switch_root)
if (( protected )); then
    commands+=(sha256sum cmp od umount setsid cp mv mktemp rmdir losetup loadkmap)
fi
for cmd in "${commands[@]}"; do
    grep -Fxq "$cmd" <<<"$applets" || fail "BusyBox lacks $cmd"
done

tmp=$(mktemp -d)
archive=
trap 'rm -rf -- "$tmp"; if [[ -n $archive ]]; then rm -f -- "$archive"; fi' EXIT
mkdir -p -- "$(dirname -- "$out")"
archive=$(mktemp -- "$out.tmp.XXXXXX")
if (( protected )); then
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
    for name in apfs.ko abnt2.bmap seven-apfs.{sha256,bytes,cmdline,tree,root}; do
        [[ ! -e $crypt/lib/$name && ! -L $crypt/lib/$name ]] ||
            fail "Cryptsetup dependency conflicts with boot policy"
    done
    cp -a -- "$crypt"/. "$tmp"/
    # Keep lib/seven-apfs.* as regular newc entries even if the dependency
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
fi
mkdir -p "$tmp"/{bin,lib,dev,proc,sys,run,newroot}
install -m 0755 -- "$busybox" "$tmp/bin/busybox"
for cmd in "${commands[@]}"; do ln -s busybox "$tmp/bin/$cmd"; done
install -m 0644 -- "$module" "$tmp/lib/apfs.ko"
init="$seven/board/seven/apfs/init"
if (( protected )); then
    map=$seven/board/seven/apfs/abnt2.bmap
    [[ $(head -c 7 "$map") == bkeymap && $(stat -c %s "$map") == 33031 ]] ||
        fail "Mapa ABNT2 ausente ou inválido"
    install -m 0644 "$map" "$tmp/lib/abnt2.bmap"
    # The signed initramfs carries both the authenticated tree and its root.
    # For format 1 each 4 KiB hash block contains 128 SHA-256 digests.
    blocks=$((bytes / 4096))
    tree=$tmp/lib/seven-apfs.tree
    if [[ $3 == --expected ]]; then
        install -m 0644 -- "$verity_tree" "$tree"
    else
        "$verity" format --no-superblock --format=1 --hash=sha256 --salt="$digest" \
            --data-block-size=4096 --hash-block-size=4096 --data-blocks="$blocks" \
            --root-hash-file="$tmp/.root-hash" "$(realpath -e -- "$3")" "$tree" >/dev/null
        [[ $(stat -Lc '%d:%i:%s:%y:%z' -- "$3") == "$before" ]] ||
            fail "APFS image changed while generating the hash tree"
        verity_root=$(<"$tmp/.root-hash")
        rm -f -- "$tmp/.root-hash"
        [[ $verity_root =~ ^[0-9a-f]{64}$ ]] || fail "Invalid dm-verity root hash"
    fi
    tree_bytes=0
    while (( blocks > 1 )); do
        blocks=$(((blocks + 127) / 128))
        tree_bytes=$((tree_bytes + 4096 * blocks))
    done
    [[ $(stat -Lc %s -- "$tree") == "$tree_bytes" ]] || fail "Incorrect dm-verity tree size"
    chmod 0644 "$tree"
    printf '%s\n' "$verity_root" >"$tmp/lib/seven-apfs.root"
    sed 's/^protected=0$/protected=1/' "$init" > "$tmp/init"
    grep -Fxq protected=1 "$tmp/init" || fail "Missing protected boot policy"
    chmod 0755 "$tmp/init"
    printf '%s\n' "$digest" >"$tmp/lib/seven-apfs.sha256"
    printf '%s\n' "$bytes" >"$tmp/lib/seven-apfs.bytes"
    root_id=$(sed -n 's/^root_id=//p' "$init")
    data_id=$(sed -n 's/^data_id=//p' "$init")
    printf 'root=PARTUUID=%s rootwait ro rootfstype=apfs seven.data=PARTUUID=%s quiet loglevel=3\n' \
        "$root_id" "$data_id" >"$tmp/lib/seven-apfs.cmdline"
else
    install -m 0755 -- "$init" "$tmp/init"
fi
(
    cd "$tmp"
    find . -exec touch -h -d "@${SOURCE_DATE_EPOCH:-0}" {} +
    find . -print0 | sort -z | cpio --null --quiet --reproducible --owner=0:0 -o -H newc
) | gzip -n -9 > "$archive"
chmod 0644 "$archive"
mv -fT -- "$archive" "$out"
archive=
