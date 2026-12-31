#!/usr/bin/env python3
"""Uma VM por vez. Veja o critério para o arquivo ready no README."""
import datetime
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
from PIL import Image
from window import choose

system,trial = sys.argv[1:]
assert trial.isalnum()
params = {'seven':'rootfstype=ramfs seven.live=1', 'mint':'boot=casper username=mint hostname=mint fsck.mode=skip noprompt',
          'ubuntu':'boot=casper fsck.mode=skip noprompt'}
opts = params[system] + ' rdinit=/init-wrap systemd.wants=bench.service console=tty12 systemd.show_status=false quiet loglevel=3'
out = Path('results')/trial
frames = out/'frames'
frames.mkdir(parents=True,exist_ok=False)
cmd = ['qemu-system-x86_64','-machine','pc-i440fx-10.0','-cpu','Nehalem','-accel','tcg,thread=multi',
       '-smp','2,sockets=1,cores=2,threads=1','-m','4096','-vga','none','-device','virtio-vga',
       '-device','virtio-keyboard-pci','-device','virtio-tablet-pci','-display','none','-device','qemu-xhci,id=xhci',
       '-drive','if=none,id=usbdata,file=usb.bin,readonly=on,format=raw','-device','usb-storage,bus=xhci.0,drive=usbdata',
       '-drive','if=none,id=vdata,file=virtio.bin,readonly=on,format=raw','-device','virtio-blk-pci,drive=vdata',
       '-audiodev','none,id=silent','-device','intel-hda','-device','hda-duplex,audiodev=silent','-netdev','user,restrict=on,id=isolated','-device','virtio-net-pci,netdev=isolated,mac=52:54:00:12:34:56',
       '-drive',f'file={system}.iso,media=cdrom,readonly=on,format=raw','-kernel',system+'.kernel',
       '-initrd',system+'.qa','-append',opts,'-S','-no-reboot',
       '-qmp',f'unix:{out}/qmp,server=on,wait=off','-serial',f'unix:{out}/serial,server=on,wait=off']
(out/'cmd.json').write_text(json.dumps(cmd,indent=2)+'\n')
def dial(name):
    so = socket.socket(socket.AF_UNIX)
    for i in range(200):
        try:
            so.connect(str(out/name))
            return so
        except (FileNotFoundError, ConnectionRefusedError):
            if proc.poll() is not None:
                break
            time.sleep(.05)
    raise RuntimeError((out/'qemu.log').read_text())
def q(command,**args):
    control.sendall(json.dumps(dict(execute=command,arguments=args)).encode()+b'\r\n')
    while True:
        r=json.loads(reader.readline())
        if 'return' in r:
            return r['return']
        if 'error' in r:
            raise RuntimeError(r)
done=threading.Event()
def elapsed():
    return time.monotonic()-start
def log():
    with (out/'serial.log').open('w',buffering=1) as f:
        for b in serial.makefile('rb'):
            line=b.decode('utf-8','replace').strip()
            print(f'{elapsed():.3f}',line,file=f)
            if line=='FINISHED':
                done.set()
                break
proc=subprocess.Popen(cmd,stdout=open(out/'qemu.log','w'),stderr=subprocess.STDOUT)
try:
    control=dial('qmp')
    control.settimeout(30)
    serial=dial('serial')
    reader=control.makefile('rb')
    print(reader.readline(),flush=True)
    q('qmp_capabilities')
    (out/'utc').write_text(datetime.datetime.now(datetime.timezone.utc).isoformat()+'\n')
    start=time.monotonic()
    q('cont')
    threading.Thread(target=log,daemon=True).start()
    stamp=5
    with (out/'frames.tsv').open('w',buffering=1) as table:
        print('frame\trequest_s\tresponse_s\twidth\theight',file=table)
        while elapsed()<1800:
            time.sleep(max(0,stamp-elapsed()))
            t=elapsed()
            name=f'{stamp:04d}'
            q('screendump',filename=str(out/'last.ppm'))
            end=elapsed()
            with Image.open(out/'last.ppm') as im:
                print(name,f'{t:.3f}',f'{end:.3f}',*im.size,sep='\t',file=table)
                im.thumbnail((720,480))
                im.save(frames/(name+'.jpg'),quality=86)
            if (out/'ready').exists() and (out/'ready').read_text().strip():
                r=int((out/'ready').read_text())
                if t>=r+100 and (choose((out/'serial.log').read_text().splitlines(),r) or t>=r+360):
                    break
            stamp+=5
        else:
            raise TimeoutError('desktop')
    (out/'go').write_text(f'{elapsed():.3f}\n')
    serial.sendall(b'go\n')
    if not done.wait(780):
        raise TimeoutError('probes')
    print('FINISHED',elapsed(),flush=True)
finally:
    if proc.poll() is None:
        try:
            q('quit')
            proc.wait(10)
        except Exception:
            proc.terminate()
            proc.wait(10)
