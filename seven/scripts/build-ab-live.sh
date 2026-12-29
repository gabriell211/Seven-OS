#!/usr/bin/env bash
set -Eeuo pipefail
seven=$(cd "$(dirname "$0")/.." && pwd)
: "${SEVEN_BUSYBOX:?Indique o BusyBox estático}"
images=${1:?Indique a pasta de imagens}
test -s "$images/seven-os.img.sha256"
for app in mount losetup switch_root cmp mkdir umount sleep poweroff; do
    grep -Fxq "$app" < <("$SEVEN_BUSYBOX" --list)
done
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
# Only unpack the trusted build's freshly generated A archive.
gzip -dc "$images/seven-A.cpio.gz" | (cd "$work"; cpio --quiet -id --no-absolute-filenames --no-preserve-owner)
cmp "$work/bin/busybox" "$SEVEN_BUSYBOX"
test -s "$work/lib/seven-ab.tree"
test -x "$work/usr/sbin/veritysetup"
install -m755 "$seven/board/seven/ab/live" "$work/init"
install -m644 "$images/seven-os.img.sha256" "$work/manifest"
( cd "$work"; find . -print0 | LC_ALL=C sort -z | cpio -o --quiet --null --reproducible --owner=0:0 -H newc ) |
    gzip -n -4 > "$images/seven-initramfs.cpio.gz"
