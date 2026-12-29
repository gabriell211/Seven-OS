#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INSTALL="$ROOT/package/seven-system-tools/files/seven-install"
BOARD="$ROOT/board/seven"
TEMP="$(mktemp -d)"
trap 'rm -rf "$TEMP"' EXIT
export TEMP
unset SEVEN_EXPECTED_SHA256
mkdir -p "$TEMP"/{bin,dev,sys}
: > "$TEMP/cmdline"
export PATH="$TEMP/bin:$PATH" SEVEN_ALLOW_INSTALL=1 SEVEN_INSTALL_IMAGE="$TEMP/seven-os.img"

# Substitute regular files and a private device tree in a disposable script.
# Every mutating command is a stub. No root privileges or real disks are used.
sed -e "s@/sys/class/block/@$TEMP/sys/@g" -e "s@/dev/@$TEMP/dev/@g" \
    -e "s@/etc/seven/encrypted-install@$TEMP/encrypted-install@g" -e 's/\[ -c /[ -f /g' \
    -e "s@/etc/seven/ab-install@$TEMP/ab-install@g" -e "s@/sys/firmware/efi@$TEMP/efi@g" \
    -e "s@/run/seven-install.XXXXXXXX@$TEMP/seven-install.XXXXXXXX@g" \
    -e "s@/proc/cmdline@$TEMP/cmdline@g" \
    -e "s@/run/seven-install.lock@$TEMP/seven-install.lock@g" \
    -e "s|^DD_BIN=/usr/bin/dd$|DD_BIN=$TEMP/bin/dd|" \
    -e 's/\[ -b /[ -f /g' "$INSTALL" > "$TEMP/install"
grep -Fxq "DD_BIN=$TEMP/bin/dd" "$TEMP/install"
grep -Fxq "exec 5>> $TEMP/seven-install.lock" "$TEMP/install"
sh -n "$TEMP/install"

export UUID="4e34a8f4-7ef0-48c8-b16a-860bd251e70a"
export DATA_UUID="913470cf-3cb8-461c-858e-d5d38b0e869b"
export EXT4_TYPE="4f68bce3-e8cd-4db1-96e7-fbcaf984b709"
export APFS_TYPE="7C3457EF-0000-11AA-AA11-00306543ECAC"
export DATA_TYPE="0FC63DAF-8483-4772-8E79-3D69D8477DE4"
export SLOT_B_UUID="9a400ca3-6530-490a-a6f0-9563fd7645b2"
export REAL_STAT="$(command -v stat)"
grep -q "ROOT_PARTUUID=\"$UUID\"" "$INSTALL"
grep -q "DATA_PARTUUID=\"$DATA_UUID\"" "$INSTALL"

cat > "$TEMP/bin/stub" <<'STUB'
#!/bin/sh
set -eu
cmd="${0##*/}"
case "$cmd" in
    id) if [ "${SCENARIO:-}" = unprivileged ]; then echo 1000; else echo 0; fi ;;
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
                    ambiguous) printf '8:0 disk\n8:16 disk\n' ;;
                    malformed) printf '8:0 disk\ninvalid part\n' ;;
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
            sources) printf '11:0\n8:1\n' ;;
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
        if [ "$1" = --json ]; then
            python3 -I -B - "$source" "$2" <<'PY'
import json, os, sys
source, path = sys.argv[1:]
scenario = os.environ["SCENARIO"]
parts = []
start = 2048
for i, (mib, kind, uuid) in enumerate([
    (512, "c12a7328-f81f-11d2-ba4b-00a0c93ec93b", "40000000-0000-0000-0000-000000000001"),
    (4608, os.environ["EXT4_TYPE"], os.environ["UUID"]),
    (4608, os.environ["EXT4_TYPE"], os.environ["SLOT_B_UUID"]),
    (512, os.environ["DATA_TYPE"], os.environ["DATA_UUID"]),
], 1):
    parts.append(dict(node=path + "p" + str(i), start=start, size=mib * 2048, type=kind, uuid=uuid))
    start += mib * 2048
if source == "image":
    if scenario == "bad-esp": parts[0]["type"] = parts[1]["type"]
    if scenario == "bad-size": parts[1]["size"] -= 2048
    if scenario == "bad-offset": parts[2]["start"] += 2048
    if scenario == "bad-slot": parts[2]["uuid"] = parts[3]["uuid"]
    if scenario == "bad-type": parts[3]["type"] = parts[2]["type"]
    if scenario == "missing-fourth": parts.pop()
    if scenario == "bad-order": parts[2]["node"] = path + "p5"
elif scenario == "changed-slot":
    parts[2]["uuid"] = parts[1]["uuid"]
print(json.dumps({"partitiontable":dict(label="gpt", unit="sectors", sectorsize=512,
                                        partitions=parts, lastlba=start+(5000 if scenario == "unexpanded" else 1000))}))
PY
            exit $?
        fi
        case "$1:$3" in
            --part-uuid:2) value="$UUID" ;;
            --part-type:2)
                if [ "$FORMAT" = apfs ]; then value="$APFS_TYPE"; else value="$EXT4_TYPE"; fi ;;
            --part-uuid:3)
                if [ "$FORMAT" = erofs ]; then value="$SLOT_B_UUID"; else value="$DATA_UUID"; fi ;;
            --part-type:3) value="$DATA_TYPE" ;;
            *) exit 1 ;;
        esac
        case "$source:$SCENARIO:$1:$3" in
            image:replaced:--part-type:2) echo 2 > "$TEMP/sys/$DISK/diskseq" ;;
            image:tampered:--part-type:2) echo changed >> "$SEVEN_INSTALL_IMAGE" ;;
            image:lateholder:--part-type:2) : > "$TEMP/sys/$DISK/holders/dm-0" ;;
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
    cryptsetup)
        echo "$cmd $*" >> "$TEMP/calls"
        [ "$SCENARIO" != "$1" ] || exit 1
        case "$1" in
            --version) exit 0 ;;
            luksFormat)
                [ "$*" = "luksFormat --batch-mode --type luks2 --cipher aes-xts-plain64 --key-size 512 --pbkdf argon2id --iter-time 1800 --pbkdf-memory 131072 --pbkdf-parallel 2 --key-file /proc/self/fd/17 $EXPECTED_PARTITION" ]
                cmp /proc/self/fd/17 "$TEMP/synthetic" ;;
            isLuks) [ "$*" = "isLuks --type luks2 $EXPECTED_PARTITION" ] ;;
            open)
                [ "$*" = "open --type luks2 --disable-external-tokens --key-file /proc/self/fd/17 $EXPECTED_PARTITION seven-install-data" ]
                cmp /proc/self/fd/17 "$TEMP/synthetic"
                : > "$TEMP/dev/mapper/seven-install-data" ;;
            close)
                [ "$2" = seven-install-data ]
                rm "$TEMP/dev/mapper/seven-install-data" ;;
            *) exit 2 ;;
        esac ;;
    mkfs.ext4)
        [ "$*" = "-E nodiscard -m 0 -L SEVENDATA $TEMP/dev/mapper/seven-install-data" ]
        echo "$cmd $*" >> "$TEMP/calls"
        [ "$SCENARIO" != mkfs ] ;;
    mkfs.btrfs|btrfs)
        if [ "$1" = --version ]; then [ "$SCENARIO" != missing-tools ]; exit; fi
        echo "$cmd $*" >>"$TEMP/calls"
        case "$cmd:$1" in
            mkfs.btrfs:-K)
                [ "$*" = "-K -L SEVENDATA $TEMP/dev/mapper/seven-install-data" ]
                [ "$SCENARIO" != mkfs-ab ] ;;
            btrfs:subvolume)
                [ -e "$TEMP/mounted" ]
                [ "$SCENARIO" != "$2-${3##*/}" ] || exit 1
                case "$2" in create) mkdir "$3" ;; show) test -d "$3" ;; *) exit 2 ;; esac ;;
            btrfs:filesystem)
                [ "$2" = sync ] && [ "$SCENARIO" != sync-ab ] ;;
            *) exit 2 ;;
        esac ;;
    mount)
        echo "$cmd $*" >>"$TEMP/calls"
        [ "$SCENARIO" != mount-ab ] || exit 1
        [ "$*" = "-t btrfs -o nodev,nosuid,noexec,nodiscard,subvolid=5 $TEMP/dev/mapper/seven-install-data $6" ]
        [ -d "$6" ] && touch "$TEMP/mounted" ;;
    umount)
        echo "$cmd $*" >>"$TEMP/calls"
        [ -f "$TEMP/mounted" ]
        if [ "$SCENARIO" = umount-ab ] && [ ! -f "$TEMP/retried" ]; then touch "$TEMP/retried"; exit 1; fi
        for path in "$1"/@*; do
            [ ! -d "$path" ] || mv "$path" "$TEMP/results-$SCENARIO/"
        done
        rm "$TEMP/mounted" ;;
    stat)
        if [ "$1" = -c ] && [ "$2" = '%u:%g:%a' ]; then
            if [ "$SCENARIO" = bad-owner ]; then echo 1000:1000:700
            else "$REAL_STAT" -c '0:0:%a' "$3"; fi
        else
            exec "$REAL_STAT" "$@"
        fi ;;
    blkid)
        if [ "$FORMAT" = erofs ]; then
            case "$*" in
                "-p -O 1MiB -S 512MiB -s TYPE -o value "*) echo vfat; exit 0 ;;
                "-p -O 1MiB -S 512MiB -s VERSION -o value "*) [ "$SCENARIO" = bad-fat ] || echo FAT32; exit 0 ;;
                "-p -O 513MiB -S 4608MiB -s TYPE -o value "*) [ "$SCENARIO" = bad-root ] || echo erofs; exit 0 ;;
                "-p -D -o export -O 5121MiB "*) [ "$SCENARIO" = used-slot ] || exit 2; echo TYPE=ext4; exit 0 ;;
                "-p -D -o export -O 9729MiB "*) [ "$SCENARIO" = used-image ] || exit 2; echo TYPE=ext4; exit 0 ;;
                "-p -D -o export $EXPECTED_PARTITION") [ "$SCENARIO" = used-target ] || exit 2; echo TYPE=ext4; exit 0 ;;
                "-p -s TYPE -o value $TEMP/dev/mapper/seven-install-data") [ "$SCENARIO" = inner-ab ] || echo btrfs; exit 0 ;;
            esac
        fi
        if [ "$*" = "-p -s TYPE -o value $TEMP/dev/mapper/seven-install-data" ]; then
            [ "$SCENARIO" != innerprobe ] || exit 2
            echo ext4
            exit 0
        fi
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
        if [ "$cmd" = dd ]; then
            [ "$LC_ALL" = C ] || exit 2
            [ "${*##* }" = status=progress ] || exit 2
            printf '\r14 bytes (14 B) copied, 1 s, 14 B/s\n' >&2
        fi
        if [ "$cmd" = resize2fs ]; then echo 'resize output'; fi
        if [ "$cmd" = e2fsck ] && [ "$SCENARIO" = swappedaftercheck ]; then
            echo 3 > "$TEMP/sys/$DISK/diskseq"
        fi
        if [ "$cmd" = sync ] && [ "$SCENARIO" = lastsync ] && grep -q '^resize2fs ' "$TEMP/calls"; then
            exit 1
        fi
        [ "$cmd" != "$SCENARIO" ] || exit 2
        ;;
    *) exit 1 ;;
esac
STUB
chmod +x "$TEMP/bin/stub"
for command in id uname lsblk findmnt sfdisk dd sgdisk parted blockdev blkid e2fsck resize2fs sync udevadm mount umount cryptsetup mkfs.ext4 btrfs mkfs.btrfs; do
    ln -s stub "$TEMP/bin/$command"
done

sh "$TEMP/install" > "$TEMP/log" 2>&1
grep -q 'Usage:' "$TEMP/log"
count=0
run_case() {
    export SCENARIO="$1" DISK="${2:-vda}" FORMAT="${3:-ext4}"
    local target="$TEMP/dev/$DISK" confirmation="INSTALL SEVEN TO $TEMP/dev/$DISK" status=0
    local prefix="$target" number=2 i mode="${4:-cli}" sequence=1 stage
    local -a args stages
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
    mkdir -p "$TEMP/sys/$DISK/holders" "$TEMP/sys/$DISK/${EXPECTED_PARTITION##*/}/holders"
    rm -f "$TEMP/sys/$DISK/holders/dm-0" "$TEMP/sys/$DISK/${EXPECTED_PARTITION##*/}/holders/dm-0"
    : > "$target"
    : > "$TEMP/calls"
    printf 'fixture image\n' > "$SEVEN_INSTALL_IMAGE"
    (cd "$TEMP" && sha256sum seven-os.img > seven-os.img.sha256)
    case "$SCENARIO" in
        nochecksum) rm "$SEVEN_INSTALL_IMAGE.sha256" ;;
        wrongfile) sed -i 's/seven-os.img/other.img/' "$SEVEN_INSTALL_IMAGE.sha256" ;;
        switchedmedia)
            # Same name and size, valid new checksum, different reviewed content.
            printf 'changed image\n' > "$SEVEN_INSTALL_IMAGE"
            (cd "$TEMP" && sha256sum seven-os.img > seven-os.img.sha256) ;;
        corrupt) echo x >> "$SEVEN_INSTALL_IMAGE" ;;
        declined) confirmation="NO" ;;
        wrongconfirmation) confirmation="INSTALL SEVEN TO $target " ;;
        stale) sequence=2 ;;
        emptyseq) sequence= ;;
        invalidseq) sequence='1 2' ;;
        paddedseq) sequence=01 ;;
        holderdisk) : > "$TEMP/sys/$DISK/holders/dm-0" ;;
        holderpart) : > "$TEMP/sys/$DISK/${EXPECTED_PARTITION##*/}/holders/dm-0" ;;
        linkedtarget) ln -sf "$target" "$TEMP/dev/link"; target="$TEMP/dev/link" ;;
        alias) ln -sf "$target" "$TEMP/dev/alias"; target="$TEMP/dev/alias" ;;
        wrongnumber) echo 2 > "$TEMP/sys/$DISK/${EXPECTED_PARTITION##*/}/partition" ;;
        missingnode) rm "$EXPECTED_PARTITION" ;;
        linkednode) ln -sf "${prefix}2" "$EXPECTED_PARTITION" ;;
    esac
    args=("$target")
    if [[ $mode == progress ]]; then args=(--progress "$target" "$sequence"); fi
    sh "$TEMP/install" "${args[@]}" <<<"$confirmation" > "$TEMP/out" 2> "$TEMP/log" || status=$?
    if [[ $mode == progress ]]; then
        stages=()
        case "$SCENARIO" in
            ok|exact) stages=(verify write partition resize sync 'done') ;;
            lastsync) stages=(verify write partition resize sync) ;;
            e2fsck|swappedaftercheck|resize2fs) stages=(verify write partition resize) ;;
            sgdisk|parted|blockdev|notext4) stages=(verify write partition) ;;
            dd) stages=(verify write) ;;
            corrupt|declined|wrongconfirmation|replaced|tampered|lateholder|badroot) stages=(verify) ;;
        esac
        for stage in "${stages[@]}"; do
            printf 'SEVEN_PROGRESS %s\n' "$stage"
        done > "$TEMP/stages"
        diff -u "$TEMP/stages" "$TEMP/out"
        if grep -q '^dd ' "$TEMP/calls"; then grep -q '14 bytes' "$TEMP/log"; fi
    else
        if grep -q 'SEVEN_PROGRESS' "$TEMP/out"; then exit 1; fi
        if [[ $status == 0 ]]; then grep -Fq "Type exactly: INSTALL SEVEN TO $TEMP/dev/$DISK" "$TEMP/out"; fi
    fi
    # Enforce the partition boundary on every failure path, too.
    while read -r tool args; do
        case "$tool" in
            parted) [[ "$args" == "-s $TEMP/dev/$DISK resizepart $number 100%" ]] ;;
            e2fsck) [[ "$args" == "-fy $EXPECTED_PARTITION" ]] ;;
            resize2fs) [[ "$args" == "$EXPECTED_PARTITION" ]] ;;
        esac
    done < "$TEMP/calls"
    case "$SCENARIO" in
        locked)
            [[ $status != 0 && ! -s "$TEMP/calls" ]]
            grep -q 'another installation is in progress' "$TEMP/log" ;;
        switchedmedia|badexpected)
            [[ $status != 0 && ! -s "$TEMP/calls" ]]
            grep -q 'differs from the reviewed SHA-256' "$TEMP/log" ;;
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
        swappedaftercheck)
            [[ $status != 0 ]]
            grep -q '^e2fsck ' "$TEMP/calls"
            if grep -q '^resize2fs ' "$TEMP/calls"; then exit 1; fi ;;
        resize2fs|lastsync)
            [[ $status != 0 ]]
            grep -q '^resize2fs ' "$TEMP/calls" ;;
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
# A concurrent CLI or service installation must fail before reading the disk.
exec 9>> "$TEMP/seven-install.lock"
flock -n 9
run_case locked
run_case locked nvme0n1 apfs progress
exec 9>&-
echo 'quiet seven.live=1' > "$TEMP/cmdline"
SEVEN_ALLOW_INSTALL=0 run_case ok nvme0n1 apfs progress
: > "$TEMP/cmdline"
for scenario in ok exact stale invalidseq emptyseq paddedseq unprivileged linkedtarget declined wrongconfirmation \
                replaced tampered lateholder holderdisk holderpart malformed ambiguous sources onsource mounted swap \
                holder small sectors readonly noinfo corrupt badroot dd sgdisk parted blockdev notext4 e2fsck \
                swappedaftercheck resize2fs lastsync; do
    run_case "$scenario" nvme0n1 apfs progress
done
run_case ok vda ext4 progress
read -r reviewed_hash _ < "$SEVEN_INSTALL_IMAGE.sha256"
SEVEN_EXPECTED_SHA256='' run_case ok vda ext4 progress
SEVEN_EXPECTED_SHA256="$reviewed_hash" run_case ok nvme0n1 apfs progress
SEVEN_EXPECTED_SHA256="$reviewed_hash" run_case corrupt nvme0n1 apfs progress
SEVEN_EXPECTED_SHA256="$reviewed_hash" run_case switchedmedia nvme0n1 apfs progress
SEVEN_EXPECTED_SHA256='*' run_case badexpected nvme0n1 apfs progress
echo "Seven installer: $count cases passed for APFS and ext4."

# Test encrypted installations against the same private fixture, including
# the shell's reserved fd range, early failures and cleanup after mkfs errors.
run_case ok nvme0n1 apfs progress
(
    set -eu
    mkdir -p "$TEMP/dev/mapper"
    touch "$TEMP/encrypted-install" "$TEMP/dev/mapper/control"
    printf %s synthetic123 >"$TEMP/synthetic"
    target="$TEMP/dev/$DISK"
    confirm="INSTALL SEVEN TO $target"
    for scenario in missingkey shortkey unavailable wronglayout luksFormat isLuks open mkfs innerprobe ok; do
        export SCENARIO=$scenario FORMAT=apfs
        : >"$TEMP/calls"
        args=(--progress-encrypted "$target" 1 17)
        keyfile="$TEMP/synthetic"
        case "$scenario" in
            missingkey) args=(--progress "$target" 1) ;;
            shortkey) keyfile="$TEMP/emptykey"; : >"$keyfile" ;;
            unavailable) rm "$TEMP/dev/mapper/control" ;;
            wronglayout) FORMAT=ext4 ;;
        esac
        status=0
        sh "$TEMP/install" "${args[@]}" 17<"$keyfile" <<<"$confirm" >"$TEMP/out" 2>"$TEMP/log" || status=$?
        : >"$TEMP/dev/mapper/control"
        [[ ! -e "$TEMP/dev/mapper/seven-install-data" ]]
        if grep -Eq 'synthetic123|resize2fs|e2fsck' "$TEMP/calls" "$TEMP/out" "$TEMP/log"; then exit 1; fi
        if [[ $scenario == ok ]]; then
            [[ $status == 0 ]]
            grep -Fxq 'SEVEN_PROGRESS done' "$TEMP/out"
            grep -q '^mkfs.ext4 ' "$TEMP/calls"
        else
            [[ $status != 0 ]]
        fi
        case "$scenario" in
            missingkey|shortkey|unavailable|wronglayout)
                if grep -Eq '^(dd|sgdisk|parted|mkfs.ext4|cryptsetup luksFormat) ' "$TEMP/calls"; then exit 1; fi ;;
            mkfs|innerprobe|ok) grep -Fxq 'cryptsetup close seven-install-data' "$TEMP/calls" ;;
        esac
    done
    rm "$TEMP/encrypted-install"
)
echo "Protected installer: 10 cases passed."

# An A/B installation may only format the fourth partition. Use fake
# subvolumes so each injected failure also checks unmount/close ordering.
(
    export FORMAT=erofs EXPECTED_PARTITION="$TEMP/dev/${DISK}p4" SCENARIO=ok
    target="$TEMP/dev/$DISK"
    sys="$TEMP/sys/$DISK/${DISK}p4"
    mkdir -p "$sys/holders" "$TEMP/efi"
    touch "$TEMP/ab-install" "$TEMP/encrypted-install" "$EXPECTED_PARTITION"
    ln -s stub "$TEMP/bin/stat"
    echo 4 > "$sys/partition"
    echo 19924992 > "$sys/start"
    echo 1048576 > "$sys/size"
    [[ "$(sh "$TEMP/install" --image-layout)" == erofs ]]
    scenarios=(no-efi no-protection no-password missing-tools bad-esp bad-size bad-offset bad-slot bad-type
               missing-fourth bad-order bad-fat bad-root used-slot used-image changed-slot stale-start stale-size unexpanded used-target
               mkfs-ab inner-ab mount-ab bad-owner create-@home create-@apps create-@snapshots show-@snapshots
               sync-ab umount-ab ok)
    for SCENARIO in "${scenarios[@]}"; do
        : > "$TEMP/calls"
        mkdir "$TEMP/results-$SCENARIO"
        args=(--progress-encrypted "$target" 1 17)
        case "$SCENARIO" in
            no-efi) rmdir "$TEMP/efi" ;;
            no-protection) rm "$TEMP/encrypted-install" ;;
            no-password) args=(--progress "$target" 1) ;;
            stale-start) echo 0 > "$sys/start" ;;
            stale-size) echo 4096 > "$sys/size" ;;
        esac
        status=0
        sh "$TEMP/install" "${args[@]}" 17<"$TEMP/synthetic" <<<"INSTALL SEVEN TO $target" >"$TEMP/out" 2>"$TEMP/log" || status=$?
        mkdir -p "$TEMP/efi"
        touch "$TEMP/encrypted-install"
        echo 19924992 > "$sys/start"
        echo 1048576 > "$sys/size"
        [[ ! -e "$TEMP/dev/mapper/seven-install-data" && ! -e "$TEMP/mounted" ]]
        if compgen -G "$TEMP/seven-install.????????" >/dev/null; then exit 1; fi
        if grep -Eq 'synthetic123|resize2fs|e2fsck|mkfs.ext4' "$TEMP/calls" "$TEMP/out" "$TEMP/log"; then exit 1; fi
        if [[ $SCENARIO == ok ]]; then
            [[ $status == 0 ]] || { cat "$TEMP/log"; exit 1; }
            grep -Fxq 'SEVEN_PROGRESS done' "$TEMP/out"
            grep -Fxq "parted -s $target resizepart 4 100%" "$TEMP/calls"
            for dir in @home @apps @snapshots; do
                mode=755
                if [[ $dir == @snapshots ]]; then mode=700; fi
                [[ "$(stat -c %a "$TEMP/results-ok/$dir")" == "$mode" ]]
                [[ -z "$(ls -A "$TEMP/results-ok/$dir")" ]]
            done
        else
            [[ $status != 0 ]] && ! grep -q 'SEVEN_PROGRESS done' "$TEMP/out" || exit 1
        fi
        case "$SCENARIO" in
            changed-slot|stale-start|stale-size|unexpanded|used-target)
                grep -q '^dd ' "$TEMP/calls"
                if grep -q '^cryptsetup luksFormat' "$TEMP/calls"; then exit 1; fi ;;
            mkfs-ab|inner-ab|mount-ab)
                grep -Fxq 'cryptsetup close seven-install-data' "$TEMP/calls" ;;
            bad-owner|create-*|show-*|sync-ab|umount-ab|ok)
                awk '/^umount / { unmount=NR } /^cryptsetup close / { close_at=NR }
                    END { exit !(unmount>0 && close_at>unmount) }' "$TEMP/calls" ;;
            *)
                if grep -Eq '^(dd|sgdisk|parted|mkfs.btrfs|cryptsetup luksFormat) ' "$TEMP/calls"; then exit 1; fi ;;
        esac
    done
    echo "A/B installer: ${#scenarios[@]} cases passed."
    rm "$TEMP/ab-install" "$TEMP/encrypted-install" "$TEMP/bin/stat"
)

# A metadata query must never start hashing, listing disks or writing.
mkdir "$TEMP/metadata"
cat > "$TEMP/metadata/forbidden" <<'STUB'
#!/bin/sh
echo "$0" >> "$TEMP/calls"
exit 1
STUB
chmod +x "$TEMP/metadata/forbidden"
for command in lsblk findmnt sha256sum; do ln -s forbidden "$TEMP/metadata/$command"; done
: > "$TEMP/calls"
query() {
    PATH="$TEMP/metadata:$PATH" sh "$TEMP/install" "$@" </dev/null 2> "$TEMP/log"
}
reject() {
    if query "$@" > "$TEMP/out" || [[ -s "$TEMP/out" ]]; then
        echo "Unexpected metadata or argument result for $*" >&2
        exit 1
    fi
}
reject --progress
reject --progress "$TEMP/dev/vda"
reject --progress "$TEMP/dev/vda" 1 extra
reject --image-size extra
reject --image-layout extra
SEVEN_ALLOW_INSTALL=0 reject --image-size
SEVEN_ALLOW_INSTALL=0 reject --progress "$TEMP/dev/vda" 1
SCENARIO=unprivileged reject --image-layout
for format in ext4 apfs; do
    FORMAT="$format" query --image-layout > "$TEMP/out"
    diff -u <(echo "$format") "$TEMP/out"
done
SCENARIO=badroot reject --image-layout
FORMAT=apfs SCENARIO=missingdata reject --image-layout
query --image-size > "$TEMP/out"
diff -u <(stat -c %s "$SEVEN_INSTALL_IMAGE") "$TEMP/out"
printf 'invalid\n' > "$SEVEN_INSTALL_IMAGE.sha256"
reject --image-size
reject --image-layout
rm "$SEVEN_INSTALL_IMAGE.sha256"
reject --image-size
reject --image-layout
rm "$SEVEN_INSTALL_IMAGE"
reject --image-size
reject --image-layout
[[ ! -s "$TEMP/calls" ]]
echo "Seven installer: metadata queries and argument checks passed."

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
