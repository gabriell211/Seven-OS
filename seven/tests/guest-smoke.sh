#!/bin/sh
set -eu

# Only the CI build includes this unit. A normal VM boot must stay interactive.
[ "$(cat /sys/class/dmi/id/product_name)" = "SevenOS-Validation" ] || exit 0
mode="$(cat /sys/class/dmi/id/product_serial)"
case "$mode" in disk|live) ;; *) exit 0 ;; esac
exec >/dev/ttyS0 2>&1
failure() {
    echo "SEVEN_BOOT_FAILED $mode"
    journalctl -b --no-pager -u seven-desktop.service -n 60 || true
    systemctl --failed --no-pager || true
    systemctl poweroff --no-block || true
}
trap failure EXIT
# GRUB may leave a partial line on the serial console.
printf '\nSEVEN_INIT_STARTED %s\n' "$mode"
[ -d /sys/firmware/efi ]
[ "$(uname -s)" = Seven ]
[ "$(cat /proc/1/comm)" = systemd ]
if [ "$mode" = live ]; then
    grep -qw 'seven.live=1' /proc/cmdline
    [ -x /init ]
    mkdir -p /run/seven-smoke-media
    mount -o ro /dev/sr0 /run/seven-smoke-media
    (cd /run/seven-smoke-media/seven && sha256sum -c seven-os.img.sha256)
    umount /run/seven-smoke-media
else
    [ "$(findmnt -nro FSTYPE /)" = ext4 ]
    root=/dev/nvme0n1p2
    [ "$(findmnt -nro MAJ:MIN /)" = "$(cat /sys/class/block/nvme0n1p2/dev)" ]
    uuid="$(lsblk -dnro PARTUUID "$root")"
    [ -n "$uuid" ]
    grep -qiw "root=PARTUUID=$uuid" /proc/cmdline
fi

# A compositor process can exist with no output. Require a frame from this
# boot and a live Wayland socket, not just an active systemd unit.
ready() {
    systemctl is-active --quiet graphical.target &&
        systemctl is-active --quiet seven-desktop.service &&
        [ -S /run/seven/wayland-0 ] &&
        journalctl -b -u seven-desktop.service -o cat --no-pager | grep -Fxq SEVEN_DESKTOP_FRAME_READY
}
i=0
until ready; do
    i=$((i+1))
    [ "$i" -lt 240 ] || exit 1
    sleep 1
done
session="$(systemctl show -p InvocationID --value seven-desktop.service)"
[ -n "$session" ]
as_seven() {
    setpriv --reuid=seven --regid=seven --init-groups --no-new-privs \
        env HOME=/home/seven USER=seven XDG_RUNTIME_DIR=/run/seven WAYLAND_DISPLAY=wayland-0 \
        QT_QPA_PLATFORM=wayland QT_LOGGING_TO_CONSOLE=1 "$@"
}
as_seven /bin/sh /usr/libexec/seven-check-apps
ready
[ "$(systemctl show -p InvocationID --value seven-desktop.service)" = "$session" ]
echo "SEVEN_DESKTOP_OK $mode"
if [ "$mode" = disk ]; then
    [ -c /dev/ntsync ]
    [ -f /proc/sys/fs/binfmt_misc/seven-pe ]
    as_seven /bin/sh /usr/libexec/seven-win-smoke/run.sh
    [ "$(systemctl show -p InvocationID --value seven-desktop.service)" = "$session" ]
    ready
fi
trap - EXIT
echo "SEVEN_BOOT_OK $mode"
systemctl poweroff --no-block
