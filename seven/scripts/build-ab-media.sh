#!/usr/bin/env bash
# Accept an already populated, owner-correct EROFS and the corresponding kernel.
# Release key and certificate are supplied by the operator outside the target.
set -Eeuo pipefail
seven=$(cd "$(dirname "$0")/.." && pwd)
scripts="$seven/scripts"
: "${SEVEN_BUILD_DIR:?}" "${SEVEN_UKI_KEY:?}" "${SEVEN_UKI_CERT:?}" "${SEVEN_VERITYSETUP:?}"
images=$(realpath -e "$SEVEN_BUILD_DIR/images")
cd "$images"
test -s seven-kernel && test -s rootfs.erofs
[[ ! -e seven-os.img && ! -e seven-os-live.iso && ! -e seven-db.cer ]]
fsck.erofs --extract rootfs.erofs
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
openssl x509 -in "$SEVEN_UKI_CERT" -pubkey -noout >"$tmp/public"
for slot in A B; do
    init="seven-$slot.cpio.gz"
    bash "$scripts/build-ab-initramfs.sh" "$slot" "$images/$init" "$images/rootfs.erofs"
    bash "$scripts/seven-uki.sh" "$images/seven-kernel" "$images/$init" \
        "$SEVEN_UKI_KEY" "$SEVEN_UKI_CERT" "$images/seven-$slot.efi" "$tmp/$slot.cer"
    for file in root bytes cmdline sha256 tree; do
        gzip -dc "$init" | cpio --quiet -i --to-stdout "lib/seven-ab.$file" >"$tmp/$slot.$file"
    done
    grep -Fq " seven.slot=$slot " "$tmp/$slot.cmdline"
    [[ $(cat "$tmp/$slot.bytes") == "$(stat -c %s rootfs.erofs)" ]]
    printf '%s  rootfs.erofs\n' "$(cat "$tmp/$slot.sha256")" | sha256sum -c -
    "$SEVEN_VERITYSETUP" verify --hash=sha256 --format=1 --no-superblock \
        --data-block-size=4096 --hash-block-size=4096 --salt="$(cat "$tmp/$slot.sha256")" \
        --data-blocks="$(($(stat -c%s rootfs.erofs)/4096))" rootfs.erofs "$tmp/$slot.tree" "$(cat "$tmp/$slot.root")"
    cp "$tmp/$slot."{root,cmdline,sha256,bytes} .
done
cmp "$tmp/A.cer" "$tmp/B.cer"
cp "$tmp/A.cer" seven-db.cer
bash "$scripts/seven-ab-esp.sh" "$images"
bash "$scripts/seven-ab-disk.sh" "$images"
python3 - <<'PY'
import hashlib, json, pathlib
def digest(slot):
    with open(f"seven-{slot}.efi", "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()
data = dict(format="seven-ab-1", bytes=int(pathlib.Path("A.bytes").read_text()),
            sha256=pathlib.Path("A.sha256").read_text().strip(), A=digest('A'), B=digest('B'))
pathlib.Path('seven-update.json').write_text(json.dumps(data, sort_keys=True) + '\n')
PY
openssl dgst -sha256 -sign "$SEVEN_UKI_KEY" -out seven-update.sig seven-update.json
openssl dgst -sha256 -verify "$tmp/public" -signature seven-update.sig seven-update.json
bash "$scripts/build-ab-live.sh" "$images"
SEVEN_LIVE_COMPRESSION=gzip SEVEN_AB=1 bash "$seven/make-iso.sh"
sha256sum seven-os-live.iso
echo SEVEN_AB_MEDIA_OK
