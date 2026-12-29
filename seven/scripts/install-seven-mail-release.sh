#!/bin/bash
# SPDX-License-Identifier: MIT
# Install the upstream Seven Mail build in a private, offline image tree.
set -euo pipefail
root=$(realpath -e "${1:?staging root}")
package=$(realpath -e "${2:?Seven.Mail_1.1.4_amd64.deb}")
[[ "$root" != / && -d "$root" ]]
echo "c2a3d6b5e6c441f5c773620914b0f57e5e2d7108451327512566cdbfcb0e0163  $package" | sha256sum -c -
[[ $(dpkg-deb -f "$package" Architecture) == amd64 ]]
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
dpkg-deb -x "$package" "$tmp"
here=$(cd "$(dirname "$0")/.." && pwd)
install -Dm755 "$tmp/usr/bin/seven-mail" "$root/usr/libexec/seven-mail/seven-mail"
install -Dm755 "$here/package/seven-system-tools/files/seven-mail-session" "$root/usr/bin/seven-mail"
for file in "$tmp"/usr/share/icons/hicolor/*/apps/seven-mail.png;do
    install -Dm644 "$file" "$root/${file#$tmp/}"
done
install -d -m755 "$root/usr/share/doc/seven-mail"
cat > "$root/usr/share/doc/seven-mail/ORIGIN" <<'TXT'
Seven Mail 1.1.4, Linux x86-64
https://github.com/gabriell211/Seven-Mail/releases/tag/v1.1.4
https://github.com/gabriell211/Seven-Mail/commit/bde72ad480a12f286ad4bc2ca0b203375679b790
Seven.Mail_1.1.4_amd64.deb
SHA256 c2a3d6b5e6c441f5c773620914b0f57e5e2d7108451327512566cdbfcb0e0163
TXT
echo '5f6d19ba28d9c1210fe190930d9105b3ba2e55bdaa9008da14f2e0f43e092641  /usr/libexec/seven-mail/seven-mail' > "$root/usr/share/doc/seven-mail/SHA256SUMS"
(cd "$root";sed 's|  /|  |' usr/share/doc/seven-mail/SHA256SUMS |sha256sum -c -)
install -Dm644 "$here/package/seven-desktop/files/icons/seven-mail.svg" "$root/usr/share/icons/hicolor/scalable/apps/seven-mail.svg"
# The ICO directory refers to the original PNG streams. No recompression.
python3 - "$root/usr/share/icons/hicolor" <<'PY'
from pathlib import Path
import struct, sys
base = Path(sys.argv[1])
files = sorted(base.glob("*/apps/seven-mail.png"))
images = {struct.unpack_from(">II", data, 16): data for data in (p.read_bytes() for p in files)}
assert set(images) == {(32,32), (128,128), (256,256)}
header = bytearray(struct.pack("<HHH", 0, 1, len(images)))
streams = bytearray()
for (w,h), data in sorted(images.items()):
    assert data.startswith(b"\x89PNG\r\n\x1a\n")
    offset = 6 + 16*len(images) + len(streams)
    header.extend(struct.pack("<BBBBHHII", w%256, h%256, 0, 0, 1, 32, len(data), offset))
    streams.extend(data)
(base.parent/"seven-mail.ico").write_bytes(header + streams)
PY
