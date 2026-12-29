#!/usr/bin/env bash
# Stage shared Wine Mono into the WineHQ 11 offline image, without running Wine.
set -euo pipefail
root=$(realpath -e "${1:?diretório de destino}")
cache=$(realpath -e "${2:?diretório de pacotes Wine Mono}")
seven=$(cd "$(dirname "$0")/.." && pwd)
base=$root/opt/wine-stable
package=wine-mono-10.4.1
test "$root" != /
test -x "$base/bin/wine"
test -x "$root/usr/bin/seven-scan"
test -f "$cache/notices/COPYING"
test -f "$cache/notices/FONTES.txt"
(cd "$cache"; echo "a16606ef0724202e6a6848ece6e0cbba64d11e2f11aefe744af1d93c6d9f99bb  $package-x86.tar.xz" | sha256sum -c -)
for arch in i386 x86_64; do
    lib="$base/lib/wine/$arch-windows"
    for item in mscoree msvcp{80,90,100,110,120,140} vcruntime140 ucrtbase; do
        test -s "$lib/$item.dll"
    done
    echo "SEVEN_WINDOWS_LIBS_OK $arch"
done
umask 022
mkdir -p "$base/share/wine/mono" "$root/usr/share/doc/wine-mono"
tar --no-same-owner --no-same-permissions -xJf "$cache/$package-x86.tar.xz" -C "$base/share/wine/mono"
mono=$base/share/wine/mono/$package
for path in bin/libmono-2.0-{x86,x86_64}.dll support/winemono-support.msi lib/mono/4.5/mscorlib.dll; do
    test -s "$mono/$path"
done
cp -a "$cache/notices/." "$root/usr/share/doc/wine-mono/"
install -Dm755 "$seven/package/seven-win/files/seven-visualcpp" "$root/usr/bin/seven-visualcpp"
if [[ -n ${3:-} ]]; then
    dest=$root/usr/libexec/seven-win-smoke
    test -s "$dest/probe.msi"
    install -m755 "$seven/tests/win-smoke/run.sh" "$dest/"
    install -Dm755 "$seven/tests/win-smoke/components/run-tests.sh" "$dest/components/run-tests.sh"
    install -m644 "$3"/{framework,vc-x86,vc-x64}.exe "$dest/components/"
    install -m644 "$3"/range/bin/{net20,net30,net35,net40,net45,net451,net452,net46}.dll "$dest/components/"
    install -m644 "$3"/range/bin/range-clr{2,4}.exe "$dest/components/"
    install -m644 "$3"/directx/dx-{x86,x64}.exe "$dest/components/"
fi
echo SEVEN_WINE_MONO_STAGED

entry=seven-windows.desktop
desktop-file-validate "$seven/package/seven-win/files/$entry"
install -Dm644 "$seven/package/seven-win/files/$entry" "$root/usr/share/applications/$entry"
update-desktop-database "$root/usr/share/applications"
python3 - "$root" <<'PY'
import configparser, sys
from pathlib import Path
root=Path(sys.argv[1])
def load(path):
    config=configparser.ConfigParser(interpolation=None)
    config.optionxform=str
    config.read(path)
    return config
name='seven-windows.desktop'
types=load(root/'usr/share/applications'/name)['Desktop Entry']['MimeType'].strip(';').split(';')
path=root/'etc/xdg/mimeapps.list'
config=load(path)
for group in ('Default Applications','Added Associations'):
    if group not in config:
        config.add_section(group)
    for mime in types:
        config[group][mime]=name+';'
tmp=path.with_suffix('.new')
with tmp.open('w') as dest:
    config.write(dest,space_around_delimiters=False)
tmp.replace(path)
PY
echo SEVEN_WINDOWS_ASSOCIATIONS_OK
