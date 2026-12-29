#!/usr/bin/env bash
# Build only the large-initrd loader for GRUB i386-pc, never modifying host files.
set -euo pipefail
export LC_ALL=C
here="$(cd "$(dirname "$0")" && pwd)"
dest="$(realpath -m "${1:?temporary build directory}")"
mkdir -p "$dest"
cd "$dest"
export TMPDIR="$dest" HOME="$dest"
unset CFLAGS CXXFLAGS CPPFLAGS LDFLAGS
ver=2.12-9+deb13u4
# Pinned from the signed trixie Sources and Packages indexes (amd64).
cat >sources.sha256 <<'SUMS'
157c784912981f24499c917b2a25b6aecb9487065156efbcae97f58798e97f36  grub2_2.12-9+deb13u4.dsc
f3c97391f7c4eaa677a78e090c7e97e6dc47b16f655f04683ebd37bef7fe0faa  grub2_2.12.orig.tar.xz
14c4765993f73966dad8dddff258824fe9336395fd852934d03a062e71248869  grub2_2.12-9+deb13u4.debian.tar.xz
f8f78f08e57bb90cb030d70303286bc71a759bad1ec89eac2e3e20916d5c42cd  grub-pc-bin_2.12-9+deb13u4_amd64.deb
SUMS
while read -r hash archive; do
    if [[ -n ${SEVEN_GRUB_ARCHIVES:-} ]]; then
        cp "$SEVEN_GRUB_ARCHIVES/$archive" "$archive"
    else
        curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 \
            "https://deb.debian.org/debian/pool/main/g/grub2/$archive" -o "$archive"
    fi
done <sources.sha256
sha256sum -c sources.sha256
dpkg-source --no-check -x "grub2_${ver}.dsc" src >extract.log 2>&1
dpkg-deb -x "grub-pc-bin_${ver}_amd64.deb" pc
modules=$PWD/pc/usr/lib/grub/i386-pc
source_dir=$PWD/src
mkdir out
(
  cd out
  ../src/configure --target=i386 --with-platform=pc --disable-werror \
    --disable-grub-mkfont --disable-grub-mount --disable-device-mapper \
    --disable-nls --disable-grub-emu-usb >configure.log 2>&1
  grep -F 'Platform: i386-pc' configure.log
  cd grub-core
  # Use the generated makefile shipped in the source tarball.
  make -j1 -o Makefile V=1 linux.module build-grub-module-verifier >baseline.log 2>&1
  ../config.status --file=genmod.sh:../../src/grub-core/genmod.sh.in
  grep '^linux:' "$modules/moddep.lst" >moddep.lst
  cmp "$here/moddep.lst" moddep.lst
  bash ./genmod.sh moddep.lst linux.module build-grub-module-verifier linux.mod
  sha256sum linux.mod
  patch --batch --fuzz=0 -d "$source_dir" -p1 <"$here/0001-i386-pc-initrd-address-limit.patch"
  make -j1 -o Makefile V=1 linux.module >patched.log 2>&1
  bash ./genmod.sh moddep.lst linux.module build-grub-module-verifier linux.mod
  ./build-grub-module-verifier linux.mod i386 pc
  diff -u <(nm -u "$modules/linux.mod") <(nm -u linux.mod)
  diff -u <(readelf -p .moddeps "$modules/linux.mod") <(readelf -p .moddeps linux.mod)
  printf '%s\n' 'OK verificação do GRUB, símbolos externos e dependências'
  sha256sum linux.mod
)
cp out/grub-core/linux.mod ./linux.mod
/usr/bin/python3 "$here/test.py" "$source_dir"
cp linux.mod "$modules/linux.mod"
