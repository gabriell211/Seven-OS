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

export UUID="4e34a8f4-7ef0-48c8-b16a-860bd251e70a"
export DATA_UUID="913470cf-3cb8-461c-858e-d5d38b0e869b"
export EXT4_TYPE="4f68bce3-e8cd-4db1-96e7-fbcaf984b709"
export APFS_TYPE="7C3457EF-0000-11AA-AA11-00306543ECAC"
export DATA_TYPE="0FC63DAF-8483-4772-8E79-3D69D8477DE4"
grep -q "ROOT_PARTUUID=\"$UUID\"" "$INSTALL"
grep -q "DATA_PARTUUID=\"$DATA_UUID\"" "$INSTALL"

cat > "$TEMP/bin/stub" <<'STUB'
#!/bin/sh
set -eu
cmd="${0##*/}"
case "$cmd" in
    id) echo 0 ;;
    uname)
        [ "$1" = -s ] || exit 1
        if [ "$SCENARIO" = unsupported ]; then echo Darwin; else echo Linux; fi ;;
    lsblk)
        case "$*" in
            *TYPE,RO,SIZE,LOG-SEC*)
                case "$SCENARIO" in
                    small) echo "disk 0 1 512" ;;
                    readonly) echo "disk 1 65536 512" ;;
                    sectors) echo "disk 0 65536 4096" ;;
                    partition) echo "part 0 65536 512" ;;
                    exact) echo "disk 0 $(stat -c %s "$SEVEN_INSTALL_IMAGE") 512" ;;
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
        case "$2" in
            /proc/self/fd/3) source=image ;;
            "$TEMP/dev/$DISK") source=disk ;;
            *) exit 1 ;;
        esac
        case "$1:$3" in
            --part-uuid:2) value="$UUID" ;;
            --part-type:2)
                if [ "$FORMAT" = apfs ]; then value="$APFS_TYPE"; else value="$EXT4_TYPE"; fi ;;
            --part-uuid:3) value="$DATA_UUID" ;;
            --part-type:3) value="$DATA_TYPE" ;;
            *) exit 1 ;;
        esac
        case "$source:$SCENARIO:$1:$3" in
            image:badroot:--part-uuid:2|image:unknown:--part-type:2|\
            image:baddata:--part-uuid:3|image:badtype:--part-type:3|\
            disk:wronguuid:--part-uuid:2|disk:wrongdata:--part-uuid:3|disk:wrongtype:--part-type:3)
                value=changed ;;
            image:missingdata:*:3) exit 1 ;;
            disk:changedlayout:--part-type:2) value="$EXT4_TYPE" ;;
            disk:afterresize:--part-uuid:3)
                if grep -q '^parted ' "$TEMP/calls"; then value=changed; fi ;;
        esac
        if [ "$source" = image ]; then
            printf '%s\n' "$value" | tr 'a-f' 'A-F'
        else
            printf '%s\n' "$value" | tr 'A-F' 'a-f'
        fi ;;
    blkid)
        if [ "$1" = --help ]; then
            [ "$SCENARIO" = noblkidprobe ] || echo '-p, --probe'
            exit 0
        fi
        [ "$*" = "-p -s TYPE -o value $EXPECTED_PARTITION" ] || exit 1
        case "$SCENARIO" in
            unprobeable) exit 2 ;;
            notext4) echo apfs ;;
            *) echo ext4 ;;
        esac ;;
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
for command in id uname lsblk findmnt sfdisk dd sgdisk parted blockdev blkid e2fsck resize2fs sync udevadm mount umount; do
    ln -s stub "$TEMP/bin/$command"
done

sh "$TEMP/install" > "$TEMP/log" 2>&1
grep -q 'Usage:' "$TEMP/log"
count=0
run_case() {
    export SCENARIO="$1" DISK="${2:-vda}" FORMAT="${3:-ext4}"
    local target="$TEMP/dev/$DISK" confirmation="INSTALL SEVEN TO $TEMP/dev/$DISK" status=0
    local prefix="$target" number=2 i
    [[ "$DISK" != *[0-9] ]] || prefix="${target}p"
    [[ "$FORMAT" != apfs ]] || number=3
    export EXPECTED_PARTITION="$prefix$number"
    for ((i=2; i<=number; i++)); do
        mkdir -p "$TEMP/sys/$DISK/${prefix##*/}$i"
        echo "$i" > "$TEMP/sys/$DISK/${prefix##*/}$i/partition"
        rm -f "$prefix$i"
        : > "$prefix$i"
    done
    echo 1 > "$TEMP/sys/$DISK/diskseq"
    : > "$target"
    : > "$TEMP/calls"
    printf 'fixture image\n' > "$SEVEN_INSTALL_IMAGE"
    (cd "$TEMP" && sha256sum seven-os.img > seven-os.img.sha256)
    case "$SCENARIO" in
        nochecksum) rm "$SEVEN_INSTALL_IMAGE.sha256" ;;
        wrongfile) sed -i 's/seven-os.img/other.img/' "$SEVEN_INSTALL_IMAGE.sha256" ;;
        corrupt) echo x >> "$SEVEN_INSTALL_IMAGE" ;;
        declined) confirmation="NO" ;;
        alias) ln -sf "$target" "$TEMP/dev/alias"; target="$TEMP/dev/alias" ;;
        wrongnumber) echo 2 > "$TEMP/sys/$DISK/${EXPECTED_PARTITION##*/}/partition" ;;
        missingnode) rm "$EXPECTED_PARTITION" ;;
        linkednode) ln -sf "${prefix}2" "$EXPECTED_PARTITION" ;;
    esac
    sh "$TEMP/install" "$target" <<<"$confirmation" > "$TEMP/log" 2>&1 && status=0 || status=$?
    # Enforce the partition boundary on every failure path, too.
    while read -r tool args; do
        case "$tool" in
            parted) [[ "$args" == "-s $TEMP/dev/$DISK resizepart $number 100%" ]] ;;
            e2fsck) [[ "$args" == "-fy $EXPECTED_PARTITION" ]] ;;
            resize2fs) [[ "$args" == "$EXPECTED_PARTITION" ]] ;;
        esac
    done < "$TEMP/calls"
    case "$SCENARIO" in
        ok|alias|exact)
            [[ $status == 0 ]] || { cat "$TEMP/log" >&2; exit 1; }
            grep -q "^dd .*of=$TEMP/dev/$DISK " "$TEMP/calls"
            if [[ "$SCENARIO" == exact ]]; then
                if grep -q '^parted ' "$TEMP/calls"; then exit 1; fi
            else
                grep -q '^parted ' "$TEMP/calls"
            fi
            grep -Fxq "e2fsck -fy $EXPECTED_PARTITION" "$TEMP/calls"
            grep -Fxq "resize2fs $EXPECTED_PARTITION" "$TEMP/calls" ;;
        wronguuid|wrongtype|wrongdata|changedlayout|afterresize|wrongnumber|missingnode|linkednode|notext4|unprobeable)
            [[ $status != 0 ]]
            grep -q '^dd ' "$TEMP/calls"
            if grep -Eq '^(e2fsck|resize2fs) ' "$TEMP/calls"; then exit 1; fi
            case "$SCENARIO" in
                wronguuid|wrongtype|wrongdata|changedlayout)
                    if grep -q '^parted ' "$TEMP/calls"; then exit 1; fi ;;
                *) grep -q '^parted ' "$TEMP/calls" ;;
            esac ;;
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

for scenario in unsupported small readonly sectors partition noinfo empty mounted swap holder onsource \
                nosource invalidgpt badroot unknown nochecksum wrongfile corrupt declined changed changedimage \
                busybox noblkidprobe dd sgdisk parted blockdev wronguuid notext4 unprobeable e2fsck; do
    run_case "$scenario"
done
run_case unsafe loop0
run_case ok vda
run_case ok nvme0n1
run_case alias sda
run_case exact vda
for scenario in missingdata baddata badtype wronguuid wrongtype wrongdata changedlayout afterresize \
                wrongnumber missingnode linkednode notext4 unprobeable e2fsck exact ok; do
    run_case "$scenario" nvme0n1 apfs
done
run_case ok vda apfs
run_case ok mmcblk0 apfs
run_case alias sda apfs
echo "Seven installer: $count cases passed for APFS and ext4."

for layout in efi apfs; do
    config="$BOARD/genimage-$layout.cfg"
    # A UUID in the wrong partition would still match a whole-file search.
    table="$(awk '
        $1 == "partition" { n++ }
        $1 == "partition-uuid" { gsub(/"/, "", $3); id[n] = tolower($3) }
        $1 == "partition-type-uuid" { type[n] = tolower($3) }
        END { for (i = 2; i <= n; i++) print i, id[i], type[i] }
    ' "$config")"
    [[ "$(grep -ic "root=PARTUUID=$UUID " "$BOARD/grub-$layout.cfg")" == 3 ]]
    if [[ "$layout" == apfs ]]; then
        [[ "$table" == "2 $UUID ${APFS_TYPE,,}"$'\n'"3 $DATA_UUID ${DATA_TYPE,,}" ]]
        [[ "$(grep -ic "seven.data=PARTUUID=$DATA_UUID " "$BOARD/grub-$layout.cfg")" == 3 ]]
    else
        [[ "$table" == "2 $UUID $EXT4_TYPE" ]]
    fi
done
echo "Seven installer: GPT and GRUB agree."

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
