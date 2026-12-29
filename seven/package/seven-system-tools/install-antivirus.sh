#!/usr/bin/env bash
# Install into an offline Seven Aura root, after the signed ClamAV staging step.
set -euo pipefail
root=$(realpath -e "${1:?Provide the staged system root}")
here=$(cd "$(dirname "$0")/files" && pwd)
[[ $root != / && -x $root/usr/sbin/clamd && -x $root/usr/bin/freshclam && -x $root/usr/bin/python3 ]]
cd "$here"
install -Dm755 seven-scan "$root/usr/bin/seven-scan"
install -Dm755 seven-guard-center "$root/usr/bin/seven-guard-center"
install -Dm644 seven-guard-center.desktop "$root/usr/share/applications/seven-guard-center.desktop"
install -Dm644 seven-guard.png "$root/usr/share/icons/hicolor/128x128/apps/seven-guard.png"
install -dm755 "$root/usr/share/seven-guard/art"
install -m644 guard-art/*.svg "$root/usr/share/seven-guard/art/"
for name in antivirus execguard av-online terminal-vte; do
    install -Dm755 "seven-$name" "$root/usr/libexec/seven-$name"
done
for name in clamd freshclam; do
    install -Dm644 "seven-$name.conf" "$root/etc/seven/$name.conf"
done
install -Dm644 seven-clamav.sysusers "$root/usr/lib/sysusers.d/seven-clamav.conf"
install -Dm644 seven-clamav.tmpfiles "$root/usr/lib/tmpfiles.d/seven-clamav.conf"
for unit in seven-{antivirus,execguard,clamd,freshclam}.service seven-freshclam.timer; do
    install -Dm644 "$unit" "$root/usr/lib/systemd/system/$unit"
done
for link in multi-user.target.wants/seven-{antivirus,execguard}.service timers.target.wants/seven-freshclam.timer; do
    mkdir -p "$root/etc/systemd/system/$(dirname "$link")"
    ln -sfn "/usr/lib/systemd/system/$(basename "$link")" "$root/etc/systemd/system/$link"
done
