#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INSTALL="$ROOT/package/seven-system-tools/files/seven-install"
BOARD="$ROOT/board/seven"
TEMP="$(mktemp -d)"
trap 'rm -rf "$TEMP"' EXIT
export TEMP
mkdir -p "$TEMP"/{bin,dev,sys}
export PATH="$TEMP/bin:$PATH" SEVEN_ALLOW_INSTALL=1 SEVEN_INSTALL_IMAGE="$TEMP/seven-os.img"

# Substitute regular files and a private device tree in a disposable script.
# Every mutating command is a stub. No root privileges or real disks are used.
sed -e "s@/sys/class/block/@$TEMP/sys/@g" -e "s@/dev/@$TEMP/dev/@g" \
    -e "s|^DD_BIN=/usr/bin/dd$|DD_BIN=$TEMP/bin/dd|" \
    -e 's/\[ -b /[ -f /g' "$INSTALL" > "$TEMP/install"
grep -Fxq "DD_BIN=$TEMP/bin/dd" "$TEMP/install"
sh -n "$TEMP/install"

export UUID
UUID="$(sed -n 's/.*partition-uuid = "\([^"]*\)".*/\1/p' "$BOARD/genimage-efi.cfg")"
[[ "$UUID" =~ ^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$ ]]
[[ "$(grep -c "root=PARTUUID=$UUID " "$BOARD/grub-efi.cfg")" == 3 ]]
grep -q "ROOT_PARTUUID=\"$UUID\"" "$INSTALL"

cat > "$TEMP/bin/stub" <<'STUB'
#!/bin/sh
set -eu
cmd="${0##*/}"
case "$cmd" in
    id) echo 0 ;;
    lsblk)
        case "$*" in
            *TYPE,RO,SIZE,LOG-SEC*)
                case "$SCENARIO" in
                    small) echo "disk 0 1 512" ;;
                    readonly) echo "disk 1 65536 512" ;;
                    sectors) echo "disk 0 65536 4096" ;;
                    partition) echo "part 0 65536 512" ;;
                    *) echo "disk 0 65536 512" ;;
                esac ;;
            *MAJ:MIN,TYPE,MOUNTPOINTS*)
                case "$SCENARIO" in
                    noinfo) exit 1 ;;
                    empty) exit 0 ;;
                    mounted) printf '8:0 disk\n8:1 part /home\n' ;;
                    swap) printf '8:0 disk\n8:1 part [SWAP]\n' ;;
                    holder) printf '8:0 disk\n8:1 part\n253:0 crypt\n' ;;
                    *) printf '8:0 disk\n8:1 part\n' ;;
                esac ;;
            *MODEL*)
                case "$SCENARIO" in
                    changed) echo 2 > "$TEMP/sys/$DISK/diskseq" ;;
                    changedimage) echo "changed" >> "$SEVEN_INSTALL_IMAGE" ;;
                esac
                ;;
            *) exit 1 ;;
        esac ;;
    findmnt)
        case "$SCENARIO" in
            onsource) echo "8:1" ;;
            nosource) exit 1 ;;
            *) echo "11:0" ;;
        esac ;;
    sfdisk)
        [ "$SCENARIO" != invalidgpt ] || exit 1
        if [ "$SCENARIO" = wronguuid ] && [ "$2" = "$TEMP/dev/$DISK" ]; then
            echo changed
        else
            echo "$UUID"
        fi ;;
    dd|sgdisk|parted|blockdev|e2fsck|resize2fs|sync|udevadm)
        if [ "$cmd" = dd ] && [ "$1" = --help ]; then
            [ "$SCENARIO" = busybox ] || echo "nocreat   do not create the output file"
            exit 0
        fi
        echo "$cmd $*" >> "$TEMP/calls"
        [ "$cmd" != "$SCENARIO" ] || exit 2
        ;;
    *) exit 1 ;;
esac
STUB
chmod +x "$TEMP/bin/stub"
for command in id lsblk findmnt sfdisk dd sgdisk parted blockdev e2fsck resize2fs sync udevadm mount umount; do
    ln -s stub "$TEMP/bin/$command"
done

sh "$TEMP/install" > "$TEMP/log" 2>&1
grep -q 'Usage:' "$TEMP/log"
count=0
run_case() {
    export SCENARIO="$1" DISK="${2:-vda}"
    local target="$TEMP/dev/$DISK" confirmation="INSTALL SEVEN TO $TEMP/dev/$DISK" status=0
    local partition="${target}2"
    [[ "$DISK" != *[0-9] ]] || partition="${target}p2"
    mkdir -p "$TEMP/sys/$DISK/${partition##*/}"
    echo 2 > "$TEMP/sys/$DISK/${partition##*/}/partition"
    echo 1 > "$TEMP/sys/$DISK/diskseq"
    : > "$target"
    : > "$partition"
    : > "$TEMP/calls"
    printf 'fixture image\n' > "$SEVEN_INSTALL_IMAGE"
    (cd "$TEMP" && sha256sum seven-os.img > seven-os.img.sha256)
    case "$SCENARIO" in
        nochecksum) rm "$SEVEN_INSTALL_IMAGE.sha256" ;;
        wrongfile) sed -i 's/seven-os.img/other.img/' "$SEVEN_INSTALL_IMAGE.sha256" ;;
        corrupt) echo x >> "$SEVEN_INSTALL_IMAGE" ;;
        declined) confirmation="NO" ;;
        alias) ln -sf "$target" "$TEMP/dev/alias"; target="$TEMP/dev/alias" ;;
    esac
    sh "$TEMP/install" "$target" <<<"$confirmation" > "$TEMP/log" 2>&1 && status=0 || status=$?
    case "$SCENARIO" in
        ok|alias)
            [[ $status == 0 ]] || { cat "$TEMP/log" >&2; exit 1; }
            grep -q "^dd .*of=$TEMP/dev/$DISK " "$TEMP/calls"
            grep -qx "resize2fs $partition" "$TEMP/calls" ;;
        wronguuid)
            [[ $status != 0 ]]
            grep -q 'installed root partition UUID differs' "$TEMP/log"
            if grep -q '^e2fsck ' "$TEMP/calls"; then exit 1; fi ;;
        dd|sgdisk|parted|blockdev|e2fsck)
            [[ $status != 0 ]]
            grep -q "^$SCENARIO " "$TEMP/calls"
            if grep -q '^resize2fs ' "$TEMP/calls"; then exit 1; fi ;;
        *)
            [[ $status != 0 && ! -s "$TEMP/calls" ]] || {
                echo "Unsafe outcome for $SCENARIO" >&2
                cat "$TEMP/log" "$TEMP/calls" >&2
                exit 1
            } ;;
    esac
    count=$((count + 1))
}

for scenario in small readonly sectors partition noinfo empty mounted swap holder onsource \
                nosource invalidgpt nochecksum wrongfile corrupt declined changed changedimage busybox dd sgdisk parted blockdev wronguuid e2fsck; do
    run_case "$scenario"
done
run_case unsafe loop0
run_case ok vda
run_case ok nvme0n1
run_case alias sda
echo "Seven installer: $count cases passed, GPT and GRUB agree."

verify="$ROOT/package/seven-system-tools/files/seven-image-verify"
mkdir -p "$TEMP/manifests"
printf 'fresh image\n' > "$TEMP/test image.img"
(cd "$TEMP" && sha256sum 'test image.img') > "$TEMP/manifests/custom.sha256"
sh "$verify" "$TEMP/test image.img" "$TEMP/manifests/custom.sha256"
cp "$TEMP/manifests/custom.sha256" "$TEMP/test image.img.sha256"
sh "$verify" "$TEMP/test image.img"
cp "$TEMP/test image.img" "$TEMP/other.img"
if sh "$verify" "$TEMP/other.img" "$TEMP/test image.img.sha256" 2>/dev/null; then exit 1; fi
echo tamper >> "$TEMP/test image.img"
if sh "$verify" "$TEMP/test image.img" 2>/dev/null; then exit 1; fi
echo "Image verifier: 4 cases passed"
