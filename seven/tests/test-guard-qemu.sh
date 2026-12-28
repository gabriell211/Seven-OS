#!/usr/bin/env bash
# Manual integration test, Debian 13 amd64. Use the real Seven kernel artifact.
# Requires qemu-system-x86, cpio, busybox-static, systemd, iproute2, iptables,
# dbus-bin and python3. No root privileges are needed on the host.
# bash seven/tests/test-guard-qemu.sh /path/to/seven-kernel
set -euo pipefail
kernel=$(realpath "${1:?Pass the path to the Seven x86-64 kernel}")
test -f "$kernel"
here=$(cd "$(dirname "$0")" && pwd)
src=$here/../package/seven-system-tools/files
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
r=$tmp/root
units=$r/etc/systemd/system
lib=usr/lib/x86_64-linux-gnu
mkdir -p "$r"/{dev,proc,sys,run,tmp,home/seven,root,var/{tmp,log,lib/dbus},usr/{bin,sbin,lib64}} "$units"
for d in bin sbin lib lib64; do ln -s "usr/$d" "$r/$d"; done

# Only copy public system libraries, tools and the files under test.
(
    cd /
    cp -a --parents usr/bin/{python3.13,systemctl,dbus-uuidgen} \
        usr/bin/ip usr/sbin/{xtables-legacy-multi,ip{,6}tables-legacy{,-save,-restore}} \
        usr/lib/systemd/{systemd,systemd-executor} \
        usr/lib/{os-release,locale/C.utf8,python3.13} \
        "$lib"/{xtables,systemd,ld-linux-x86-64.so.2} "$r/"
)
install -m 755 "$(command -v busybox)" "$r/usr/bin/busybox"
ln -s busybox "$r/usr/bin/sh"
ln -s python3.13 "$r/usr/bin/python3"
ln -s ../bin/ip "$r/usr/sbin/ip"
ln -s ../lib/x86_64-linux-gnu/ld-linux-x86-64.so.2 "$r/usr/lib64/ld-linux-x86-64.so.2"
# Resolve dependencies before adding files from the checkout.
find "$r/usr" -type f \( -name '*.so' -o -name 'systemd' -o -name 'systemd-executor' \
    -o -path "$r/usr/bin/*" -o -path "$r/usr/sbin/*" \) ! -name busybox -print0 |
    xargs -0 ldd | awk '/=> \// {print $3}' | sort -u > "$tmp/libs"
while read -r dep; do cp -L "$dep" "$r/$lib/"; done < "$tmp/libs"
ln -s ../usr/lib/os-release "$r/etc/os-release"
printf '%s\n' 'root:x:0:0:root:/root:/bin/sh' 'seven:x:1000:1000:Seven:/home/seven:/bin/sh' > "$r/etc/passwd"
printf '%s\n' 'root:x:0:' 'seven:x:1000:' > "$r/etc/group"
printf 'passwd: files\ngroup: files\nhosts: files\n' > "$r/etc/nsswitch.conf"
for target in basic sysinit local-fs network-pre shutdown; do
    printf '[Unit]\nDefaultDependencies=no\n' > "$units/$target.target"
done
cat > "$units/guard-test.service" <<'UNIT'
[Unit]
Description=Seven Guard isolated validation
DefaultDependencies=no
[Service]
Type=oneshot
StandardOutput=tty
StandardError=tty
TTYPath=/dev/console
TimeoutStartSec=infinity
ExecStart=/bin/sh /session
UNIT
cp "$src/seven-guard.service" "$units/"
cp "$src/seven-guard-watch.service" "$units/"
install -m 755 "$src/seven-guard" "$r/usr/bin/seven-guard"
cp "$here/guard-guest.py" "$r/test.py"
cat > "$r/init" <<'INIT'
#!/bin/sh
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
/usr/bin/busybox --install -s /usr/bin
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mount -t tmpfs tmpfs /run
mkdir -p /run/systemd /dev/pts /dev/shm
mount -t devpts devpts /dev/pts
mount -t tmpfs tmpfs /dev/shm
chmod 1777 /tmp /dev/shm
hostname Seven
dbus-uuidgen --ensure=/etc/machine-id
export SYSTEMD_IN_INITRD=0
exec /usr/lib/systemd/systemd --system --unit=guard-test.service --log-target=console --log-level=warning
INIT
cat > "$r/session" <<'SESSION'
#!/bin/sh
set -eu
trap 'rc=$?; echo SEVEN_GUARD_VM_EXIT=$rc; busybox poweroff -f' EXIT
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
uname -a
systemctl --version | head -1
iptables-legacy --version
ip6tables-legacy --version
/usr/bin/ip link set lo up
/usr/bin/ip netns add peer
/usr/bin/ip link add seven0 type veth peer name peer0
/usr/bin/ip link set peer0 netns peer
/usr/bin/ip addr add 192.0.2.1/24 dev seven0
/usr/bin/ip -6 addr add 2001:db8:1::1/64 dev seven0 nodad
/usr/bin/ip link set seven0 up
/usr/bin/ip -n peer link set lo up
/usr/bin/ip -n peer addr add 192.0.2.2/24 dev peer0
/usr/bin/ip -n peer -6 addr add 2001:db8:1::2/64 dev peer0 nodad
/usr/bin/ip -n peer link set peer0 up
python3 -I -u /test.py
SESSION
chmod 755 "$r/init"
chmod -R a+rX "$r"
(cd "$r" && find . -print0 | cpio --null -o --format=newc --owner=0:0 > "$tmp/guest.cpio")
# The VM has no attached disks, shared folders or external network interfaces.
timeout 480 qemu-system-x86_64 -accel tcg,thread=single -cpu Nehalem -smp 1 -m 1024 \
    -display none -nic none -nodefaults -serial stdio -no-reboot -kernel "$kernel" \
    -initrd "$tmp/guest.cpio" -append "console=ttyS0 rdinit=/init loglevel=3 panic=1 systemd.show_status=0 seven.guardtest=1" \
    | tee "$tmp/log"
grep -q 'SEVEN_GUARD_VM_EXIT=0' "$tmp/log"
grep -q 'PASS: Seven Guard IPv4, IPv6' "$tmp/log"
grep -q 'PASS: automatic connection profiles' "$tmp/log"
