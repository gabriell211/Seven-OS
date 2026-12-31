#!/bin/sh
export LC_ALL=C PATH=/usr/sbin:/usr/bin:/sbin:/bin
exec </dev/ttyS0 >/dev/ttyS0 2>&1
stty raw -echo
echo "BOOT $(uname -r)"
grep ^PRETTY_NAME /etc/os-release
echo "VCPU $(nproc)"
sample() {
    read -r up rest < /proc/uptime
    while read -r k v unit;do
        case "$k" in
        MemTotal:) t=$v;; MemAvailable:) a=$v;; SwapTotal:) st=$v;; SwapFree:) sf=$v; break;; esac
    done < /proc/meminfo
    read -r cpu ticks </proc/stat
    echo "MEM $up $t $a $((st-sf)) $ticks"
}
while :;do sample;sleep 5;done &
pid=$!
while read -r message; do
    [ "$message" = "go" ] && break
done
kill "$pid" 2>/dev/null || :
echo MEASURE
sample
for d in /sys/class/drm/card[0-9] /sys/class/net/* /sys/class/sound/card[0-9] /sys/block/vda /sys/block/sd?;do
    [ -e "$d" ] || continue
    echo "DEVICE $d $(readlink -f "$d/device/driver")"
done
for f in /sys/class/input/event*/device/name;do [ ! -e "$f" ] || echo "INPUT $(cat "$f")";done
for d in /sys/block/sd? /sys/block/vda;do
    test -e "$d" || continue
    echo "BLOCK $d $(cat "$d/size") $(head -c 4096 "/dev/${d##*/}"|sha256sum)"
done
for f in /sys/class/net/*; do echo "LINK ${f##*/} $(cat "$f/operstate") $(cat "$f/carrier" 2>/dev/null)"; done
ip -4 -o address show scope global | cut -d" " -f2-4
cat /proc/asound/cards
cat /sys/class/drm/card*-*/status
echo "CPU $(grep -m1 'model name' /proc/cpuinfo)"
echo "DESKTOP"
ps -eo comm | grep -Ei 'seven|gnome-shell|cinnamon|muffin|ubuntu-desktop|Xorg|wayland|gdm|lightdm|ubiquity'
echo "SYSTEM"
systemctl is-system-running
systemctl --failed --no-pager --no-legend|head -12
work=$(mktemp -d /tmp/bench.XXXXXXXX)
chown 65534:65534 "$work"
export HOME=$work XDG_RUNTIME_DIR=$work EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=1
runprobe(){
  timeout 350 setpriv --reuid=65534 --regid=65534 --clear-groups --no-new-privs "$@"
}
runprobe /bin/sh /opt/bench/transaction.sh
echo "TX_RC $?"
runprobe /opt/bench/partida
echo "PARTIDA_RC $?"
runprobe /opt/bench/graphics
echo "GRAPH_RC $?"
echo FINISHED
