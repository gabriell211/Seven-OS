#!/usr/bin/env bash
# Exercise the release's actual D-Bus installer on a fresh, virtual NVMe disk.
# The automation is an extra initramfs supplied to this test VM only. It is
# never included on the ISO or installed on the target.
set -Eeuo pipefail
umask 022
here="$(cd "$(dirname "$0")" && pwd)"
build="${SEVEN_BUILD_DIR:-${here%/seven/tests}-build}"
images="$build/images"
mkdir -p "$build/logs"
tmp="$(mktemp -d "$build/test-install.XXXXXXXX")"
trap 'rm -rf -- "$tmp"' EXIT
tmp="$(realpath "$tmp")"
case "${SEVEN_LIVE_COMPRESSION:-gzip}" in
    gzip) initrd=seven-initramfs.cpio.gz ;;
    zstd) initrd=seven-initramfs.cpio.zst ;;
    *) exit 2 ;;
esac
for file in seven-os-live.iso "$initrd" seven-kernel; do
    [[ -s "$images/$file" ]]
done
mkdir -p "$tmp/inject/etc/systemd/system/multi-user.target.wants" "$tmp/inject/usr/libexec" "$tmp/images"
ln -s ../seven-qa.service "$tmp/inject/etc/systemd/system/multi-user.target.wants/seven-qa.service"
cat >"$tmp/inject/etc/systemd/system/seven-qa.service" <<'UNIT'
[Unit]
Description=Test Seven installer on blank QEMU disk
Requires=seven-installer.service seven-desktop.service
After=seven-installer.service seven-desktop.service
ConditionVirtualization=vm
ConditionKernelCommandLine=seven.qa=install

[Service]
Type=oneshot
StandardOutput=tty
StandardError=tty
TTYPath=/dev/ttyS0
TimeoutStartSec=75min
ExecStart=/usr/bin/python3 -I -u /usr/libexec/seven-qa
ExecStopPost=/usr/bin/systemctl --no-block poweroff
UNIT
cat >"$tmp/inject/usr/libexec/seven-qa" <<'PY'
import json
from pathlib import Path
import subprocess
import time

import dbus

def require(ok, detail):
    if not ok:
        raise RuntimeError(str(detail))

require(Path('/sys/class/dmi/id/product_name').read_text().strip() == 'SevenOS-Disposable', 'wrong VM')
subprocess.run(['udevadm', 'settle', '--timeout=20'], check=True)
name = 'org.seven.Installer'
service = dbus.Interface(dbus.SystemBus().get_object(name, '/org/seven/Installer'), name)
inventory = json.loads(service.Inspect())
print(inventory)
require(len(inventory.get('disks', [])) == 1, inventory)
disk = inventory['disks'][0]
path = '/dev/nvme0n1'
require(disk['path'] == path and disk['size'] == 24 * 1024**3 and not disk['reason'], disk)
require(disk['serial'] == 'SEVENQAEMPTY', disk)
require(not list(Path('/sys/class/block').glob('nvme0n1p*')), 'not a blank disk')
status = json.loads(service.Start(path, disk['seq'], 'INSTALL SEVEN TO ' + path))
last = None
while True:
    if last != status['stage']:
        print(status)
        last = status['stage']
    if last == 'done':
        break
    require(last in ('verify', 'write', 'partition', 'resize', 'sync'), status)
    time.sleep(1)
    status = json.loads(service.Status())
require(int(Path('/sys/class/block/nvme0n1p3/size').read_text()) * 512 > 15*1024**3, 'no expansion')
print('SEVEN_INSTALL_OK')
if Path('/usr/lib/modules-load.d/seven-controles.conf').is_file():
    for module in ('joydev', 'xpad', 'hid-playstation', 'hid-microsoft', 'hidp',
                   'hid-universal-pidff', 'hid-logitech', 'hid-nintendo', 'hid-steam'):
        subprocess.run(['/usr/sbin/modprobe', module], timeout=25, check=True)
    print('SEVEN_INPUT_DRIVERS_OK')
    subprocess.run(['/usr/bin/python3', '-I', '-u', '/usr/libexec/seven-pad-qa'],
                   check=True, timeout=270)
require(Path('/run/seven/wayland-0').is_socket(), "missing Wayland socket")
subprocess.run(["setpriv", "--reuid=seven", "--regid=seven", "--init-groups", "--no-new-privs",
                "dbus-run-session", "--", "/usr/bin/python3", "-I", "-u", "/usr/libexec/seven-browser-qa"],
               check=True, timeout=240)
subprocess.run(["setpriv", "--reuid=seven", "--regid=seven", "--init-groups", "--no-new-privs",
                "dbus-run-session", "--", "/usr/bin/python3", "-I", "-u", "/usr/libexec/seven-mail-qa"],
               check=True, timeout=1100)
if Path("/usr/bin/seven-scan").exists():
    print("SEVEN_AV_QA_START", flush=True)
    subprocess.run(["setpriv", "--reuid=seven", "--regid=seven", "--init-groups", "--no-new-privs",
                    "dbus-run-session", "--", "/usr/bin/python3", "-I", "-u", "/usr/libexec/seven-center-qa"],
                   check=True, timeout=1650)
    subprocess.run(["setpriv", "--reuid=seven", "--regid=seven", "--init-groups", "--no-new-privs",
                    "env", "HOME=/home/seven", "/usr/bin/python3", "-I", "-u", "/usr/libexec/seven-av-qa"],
                   check=True, timeout=2200)
PY
install -m 0644 "$here/gamepads-guest.py" "$tmp/inject/usr/libexec/seven-pad-qa"
install -m 0644 "$here/guard-center-guest.py" "$tmp/inject/usr/libexec/seven-center-qa"
install -m 0644 "$here/guard-av-guest.py" "$tmp/inject/usr/libexec/seven-av-qa"
install -m 0644 "$here/mail-guest.py" "$tmp/inject/usr/libexec/seven-mail-qa"
install -m 0644 "$here/guard-browser-guest.py" "$tmp/inject/usr/libexec/seven-browser-qa"
cp "$images/$initrd" "$tmp/installer.gz"
(cd "$tmp/inject" && find . -mindepth 1 -print0 | cpio --null --quiet -o -H newc --owner=0:0 | gzip -1) >>"$tmp/installer.gz"
# Use only file-backed devices in this private temporary directory.
truncate -s 24G "$tmp/images/seven-os.img"
log="$build/logs/installation.log"
accel=(-accel tcg -cpu Nehalem -smp 1)
if [[ -r /dev/kvm && -w /dev/kvm ]]; then accel=(-accel kvm -accel tcg -cpu Nehalem -smp 2); fi
timeout --kill-after=15s 4800s qemu-system-x86_64 "${accel[@]}" -machine q35 -m 6144 -display none \
    -nic none -monitor none -serial stdio -no-reboot -vga none -device virtio-vga \
    -device virtio-keyboard-pci -device virtio-tablet-pci \
    -smbios type=1,product=SevenOS-Disposable \
    -kernel "$images/seven-kernel" -initrd "$tmp/installer.gz" \
    -append 'rdinit=/init rootfstype=ramfs seven.live=1 seven.qa=install console=ttyS0 systemd.mask=serial-getty@ttyS0.service systemd.show_status=no loglevel=3 panic=1 systemd.unit=multi-user.target' \
    -cdrom "$images/seven-os-live.iso" \
    -drive "if=none,id=empty,format=raw,file=$tmp/images/seven-os.img" \
    -device nvme,drive=empty,serial=SEVENQAEMPTY | tr -d '\r' | tee "$log"
grep -Fxq 'SEVEN_INSTALL_OK' "$log"
browser=0
if grep -q "^SEVEN_AV_" "$log"; then grep -Fxq SEVEN_GUARD_AV_OK "$log" || browser=1; fi
grep -Fxq 'SEVEN_MAIL_OK EML' "$log" || browser=1
grep -Fxq 'SEVEN_GUARD_BROWSER_OK' "$log" || browser=1
# Boot through the installed EFI loader and exercise the same desktop checks.
trap 'cp "$tmp/logs/boot-disk.log" "$build/logs/installed.log" 2>/dev/null || true; rm -rf -- "$tmp"' EXIT
SEVEN_BUILD_DIR="$tmp" bash "$here/test-boot.sh" disk
exit "$browser"
