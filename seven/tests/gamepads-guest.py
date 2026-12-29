#!/usr/bin/python3 -I
"""Disposable Seven QA guest only. No physical controller or USB/HID protocol is tested."""
import contextlib
import ctypes as C
import errno
import fcntl
import os
from pathlib import Path
import pwd
import re
import socket
import stat
import runpy
import struct
import subprocess
import sys
import time

EVENT = struct.Struct("<qqHHi")  # Linux input_event, x86_64
JOY = struct.Struct("<IhBB")
HEADER = struct.Struct("<80sHHHHI256i")  # uinput_user_dev
SOUTH, EAST, NORTH, WEST = 304, 305, 307, 308
COMMON = (SOUTH, EAST, NORTH, WEST, 310, 311, 314, 315)
PROFILES = [
    ("PS4", 0x054c, 0x09cc, 0x8111, COMMON+(312, 313, 316, 317, 318), (0,1,2,3,4,5,16,17)),
    ("XBOX", 0x045e, 0x028e, 0x0114, COMMON+(316, 317, 318), (0,1,2,3,4,5,16,17)),
    ("GENERIC", 0x1209, 0x0700, 0x0100, COMMON, (0,1,16,17)),
]
SYS = Path("/sys/devices/virtual/input")
F = os.O_RDONLY | os.O_NONBLOCK | os.O_CLOEXEC | os.O_NOFOLLOW

def log(*args):
    print(*args, flush=True)

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def machine():
    require(sys.platform == 'linux' and os.uname().machine == 'x86_64' and os.getuid()==os.geteuid()==0,
            "need root in disposable x86_64 guest")
    require(Path('/sys/class/dmi/id/product_name').read_text().strip() == 'SevenOS-Disposable',
            "wrong DMI product name")
    require(any(a.startswith("seven.qa=") and len(a)>9 for a in Path('/proc/cmdline').read_text().split()),
            "missing seven.qa= kernel argument")
    account=pwd.getpwnam('seven')
    require(account.pw_uid==1000 and account.pw_gid!=0, "unexpected seven account")
    return account

def bounds(model, axis):
    if axis in (16,17):
        return (-1,0,1)
    if axis in (2,5):
        return (0,0,255)
    return (0,128,255) if model=="PS4" else (-32767,0,32767)

def descriptor(profile, name):
    model,vendor,product,version,keys,axes=profile
    lo,hi=[0]*64,[0]*64
    for a in axes:
        lo[a],_,hi[a]=bounds(model,a)
    # BUS_USB here is just an input_id. No USB or Bluetooth device is accessed.
    return HEADER.pack(name.encode(),3,vendor,product,version,0,*hi,*lo,*([0]*128))

def report(profile, pressed):
    model,_,_,_,keys,axes=profile
    vals=[]
    for a in axes:
        low,neutral,high=bounds(model,a)
        v=(low if a in (1,4,17) else high) if pressed else neutral
        vals.append((3,a,v))
    for key in keys:
        vals.append((1,key,int(pressed)))
    vals.append((0,0,0))
    return vals

def send(fd, profile, pressed):
    payload=b''.join(EVENT.pack(0,0,*event) for event in report(profile,pressed))
    require(os.write(fd,payload)==len(payload),"incomplete report")

def ioctl_get(fd, request, n):
    buf=bytearray(n)
    fcntl.ioctl(fd,request,buf,True)
    return bytes(buf)

@contextlib.contextmanager
def device(profile):
    fd=os.open("/dev/uinput",os.O_WRONLY|os.O_CLOEXEC)
    created=False
    try:
        name=f"Seven QA {profile[0]} {os.getpid()}"
        for event in (1,3):
            fcntl.ioctl(fd,0x40045564,event)  # UI_SET_EVBIT
        for code in profile[4]:
            fcntl.ioctl(fd,0x40045565,code)   # UI_SET_KEYBIT
        for code in profile[5]:
            fcntl.ioctl(fd,0x40045567,code)   # UI_SET_ABSBIT
        require(os.write(fd,descriptor(profile,name))==HEADER.size,"failed uinput descriptor")
        fcntl.ioctl(fd,0x5501)                 # UI_DEV_CREATE
        created=True
        ident=ioctl_get(fd,0x8040552c,64).split(b'\0')[0].decode('ascii')  # UI_GET_SYSNAME
        require(re.fullmatch('input[0-9]+',ident),"invalid virtual sysname")
        base=SYS/ident
        require((base/'name').read_text().strip()==name,"unexpected input identity")
        send(fd,profile,False)
        deadline=time.monotonic()+15
        while True:
            nodes=[]
            for pattern in ('event[0-9]*','js[0-9]*'):
                matches=list(base.glob(pattern))
                if len(matches)==1:
                    path=Path('/dev/input')/matches[0].name
                    if path.exists():
                        info=path.lstat()
                        require(stat.S_ISCHR(info.st_mode),"not a character device")
                        devnum=f"{os.major(info.st_rdev)}:{os.minor(info.st_rdev)}"
                        require((matches[0]/'dev').read_text().strip()==devnum,"device number mismatch")
                        require((Path('/sys/class/input')/path.name).resolve()==matches[0],"unknown node")
                        nodes.append(path)
            if len(nodes)==2:
                break
            require(time.monotonic()<deadline,"missing virtual event or js device (check EVDEV and JOYDEV)")
            time.sleep(.1)
        yield fd, nodes
    finally:
        try:
            if created:
                fcntl.ioctl(fd,0x5502)          # UI_DEV_DESTROY
        finally:
            os.close(fd)

def properties(node):
    result=subprocess.run(['/usr/bin/udevadm','info','--query=property','--name='+str(node)],
                          capture_output=True,text=True,timeout=12)
    return dict(line.split('=',1) for line in result.stdout.splitlines() if '=' in line)

def acl_for(node,uid):
    try:
        data=os.getxattr(node,'system.posix_acl_access')
    except OSError as e:
        return 'none' if e.errno==errno.ENODATA else 'unavailable'
    if len(data)<4 or struct.unpack_from('<I',data)[0]!=2:
        return 'unknown'
    bits,mask=None,7
    for tag,perm,who in struct.iter_unpack('<HHI',data[4:]):
        if tag==2 and who==uid:
            bits=perm
        if tag==16:
            mask=perm
    if bits is None:
        return 'none'
    return ''.join(ch if bits&mask&bit else '-' for ch,bit in [('r',4),('w',2),('x',1)])

def udev(nodes, uid):
    deadline=time.monotonic()+12
    while True:
        props=[properties(node) for node in nodes]
        if all(p.get('ID_INPUT_JOYSTICK')=='1' for p in props):
            break
        if time.monotonic()>=deadline:
            break
        time.sleep(.3)
    for node,p in zip(nodes,props):
        tagged='uaccess' in p.get('TAGS','').split(':') or 'uaccess' in p.get('CURRENT_TAGS','').split(':')
        st=node.stat()
        log("UDEV",node.name,"joystick="+p.get('ID_INPUT_JOYSTICK','missing'),
            "uaccess="+str(tagged),"acl_seven="+acl_for(node,uid),
            "mode="+oct(stat.S_IMODE(st.st_mode)),"gid="+str(st.st_gid))
    return props[0].get('ID_INPUT_JOYSTICK')=='1'

def read_events(fd, fmt):
    rows=[]
    while True:
        try:
            data=os.read(fd,fmt.size*128)
        except BlockingIOError:
            return rows
        require(data and len(data)%fmt.size==0,"truncated input packet")
        rows.extend(fmt.iter_unpack(data))

def raw_test(fd,nodes,profile):
    with contextlib.ExitStack() as stack:
        event,js=[os.open(n,F) for n in nodes]
        for f in (event,js):
            stack.callback(os.close,f)
        axes=ioctl_get(js,0x80016a11,1)[0]
        buttons=ioctl_get(js,0x80016a12,1)[0]
        axis_map=list(ioctl_get(js,0x80406a32,64)[:axes])
        button_map=list(struct.unpack('<512H',ioctl_get(js,0x84006a34,1024))[:buttons])
        require(set(profile[4])<=set(button_map) and set(profile[5])<=set(axis_map),"incomplete joydev controls")
        read_events(js,JOY)
        read_events(event,EVENT)
        for down in (True,False):
            send(fd,profile,down)
            expected=set(report(profile,down)[:-1])
            ev,j=set(),{}
            deadline=time.monotonic()+4
            while True:
                ev.update((t,k,v) for _,_,t,k,v in read_events(event,EVENT))
                for _,v,t,n in read_events(js,JOY):
                    if t==1:
                        j[(1,button_map[n])]=v
                    if t==2:
                        j[(3,axis_map[n])]=v
                good=all(j.get((1,k))==int(down) for k in profile[4])
                for a in profile[5]:
                    value=j.get((3,a))
                    if a in (2,5):
                        wanted=1 if down else -1
                    else:
                        wanted=(-1 if a in (1,4,17) else 1) if down else 0
                    good=good and value is not None and (abs(value)<1024 if not wanted else value*wanted>12000)
                if expected<=ev and good:
                    break
                require(time.monotonic()<deadline,f"missing input events evdev={expected-ev} joydev={j}")
                time.sleep(.01)
        log("RAW_OK",profile[0],"axes="+str(axes),"buttons="+str(buttons),"evdev=ok joydev=ok press_release=ok")

def isolate(nodes):
    # In this child only, expose exactly these two original device nodes to SDL.
    # Bind mounts preserve the kernel's mode, group and ACL. The guest's mounts,
    # file permissions and device ownership are never modified.
    lib=C.CDLL(None,use_errno=True)
    def mount(src,dst,fs,flags,option=None):
        if lib.mount(src,dst,fs,C.c_ulong(flags),option)!=0:
            raise OSError(C.get_errno(),"test mount unavailable")
    if lib.unshare(0x20000)!=0:  # CLONE_NEWNS
        raise OSError(C.get_errno(),"private mount namespace unavailable")
    mount(None,b"/",None,0x4000|0x40000)  # MS_REC|MS_PRIVATE
    with contextlib.ExitStack() as stack:
        refs=[]
        for node in nodes:
            ref=os.open(node,os.O_PATH|os.O_NOFOLLOW)
            stack.callback(os.close,ref)
            refs.append(ref)
        mount(b"tmpfs",b"/dev/input",b"tmpfs",2|8,b"size=64k,mode=0755")
        for node,ref in zip(nodes,refs):
            node.touch(mode=0o600)
            mount(f"/proc/self/fd/{ref}".encode(),bytes(node),None,0x1000)
            require(os.fstat(ref).st_rdev==node.stat().st_rdev,"bind mismatch")

def drop_user(account, normal):
    os.setgroups(os.getgrouplist(account.pw_name,account.pw_gid) if normal else [])
    os.setgid(account.pw_gid)
    os.setuid(account.pw_uid)
    require(os.getresuid()==(account.pw_uid,)*3,"privilege drop failed")

def can_open(node):
    try:
        fd=os.open(node,F)
    except PermissionError:
        return False
    os.close(fd)
    return True

def sdl_test(event, sock, profile):
    os.environ.clear()
    os.environ.update(PATH='/usr/bin:/bin', HOME='/nonexistent',
                      SDL_JOYSTICK_HIDAPI='0',SDL_LINUX_JOYSTICK_CLASSIC='0',
                      SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS='1',
                      SDL_JOYSTICK_DEVICE=str(event),SDL_AUDIODRIVER='dummy',SDL_VIDEODRIVER='dummy')
    lib=C.CDLL("libSDL2-2.0.so.0")
    P,I,S=C.c_void_p,C.c_int,C.c_char_p
    def api(name,ret,*args):
        fn=getattr(lib,'SDL_'+name)
        fn.argtypes=args
        fn.restype=ret
        return fn
    err=api('GetError',S)
    require(api('Init',I,C.c_uint)(0x200|0x2000)==0,"SDL init failed")
    close=api('Quit',None)
    try:
        path=api('JoystickPathForIndex',S,I)
        count=api('NumJoysticks',I)
        idx=next((n for n in range(count()) if path(n)==bytes(event)),None)
        require(idx is not None,f"SDL did not list {event.name}, devices={count()}")
        ptr=api('JoystickOpen',P,I)(idx)
        require(ptr,"SDL_JoystickOpen failed "+str(err()))
        update=api('JoystickUpdate',None)
        axis=api('JoystickGetAxis',C.c_int16,P,I)
        button=api('JoystickGetButton',C.c_uint8,P,I)
        gamepad=api('IsGameController',I,I)(idx)
        ctl=api('GameControllerOpen',P,I)(idx) if gamepad else None
        caxis=api('GameControllerGetAxis',C.c_int16,P,I)
        cbtn=api('GameControllerGetButton',C.c_uint8,P,I)
        mapped=bool(ctl)
        update()
        for down in (True,False):
            sock.sendall(b'D' if down else b'U')
            require(sock.recv(1)==b'+',"uinput response missing")
            deadline=time.monotonic()+4
            while True:
                update()
                x=axis(ptr,0)
                b=button(ptr,0)
                if (x>12000 if down else abs(x)<1024) and b==int(down):
                    break
                require(time.monotonic()<deadline,f"SDL joystick values x={x} button0={b} down={down}")
                time.sleep(.01)
            if mapped:
                v=caxis(ctl,0)
                mapped=bool((v>12000 if down else abs(v)<1024) and cbtn(ctl,0)==int(down))
        log("SDL2_OK",profile[0],"uid="+str(os.getuid()),"joystick=ok axis_button_release=ok",
            "gamecontroller="+("ok" if mapped else "unconfirmed"))
        if ctl:
            api('GameControllerClose',None,P)(ctl)
        api('JoystickClose',None,P)(ptr)
    finally:
        close()

def steam_test(nodes, profile):
    # Exercise the production input allow-list inside a fresh user namespace.
    if not Path('/usr/bin/seven-steam').is_file():
        return
    mounts=runpy.run_path('/usr/bin/seven-steam')['controller_mounts']()
    allowed={mounts[n+1] for n in range(0,len(mounts),3) if mounts[n]=='--dev-bind-try'}
    require(allowed==set(map(str,nodes)),f"unexpected Steam controller list: {allowed}")
    probe="""import os,sys
from pathlib import Path
assert not Path('/dev/uinput').exists()
assert set(Path('/dev/input').iterdir()) == set(map(Path,sys.argv[1:]))
for dev in sys.argv[1:]:
    with open(dev, 'rb', buffering=0) as pad:
        minor=os.minor(os.fstat(pad.fileno()).st_rdev)
    assert b'E:ID_INPUT_JOYSTICK=1' in Path(f'/run/udev/data/c13:{minor}').read_bytes().splitlines()
"""
    subprocess.run(['/usr/bin/bwrap','--unshare-user','--unshare-pid','--unshare-ipc',
                    '--ro-bind','/','/','--dev','/dev','--proc','/proc','--tmpfs','/run',*mounts,
                    '--','/usr/bin/python3','-I','-c',probe,*map(str,nodes)],check=True,timeout=15)
    log("SEVEN_STEAM_GAMEPAD_OK",profile[0])


def user_test(fd,nodes,profile,account,normal):
    left,right=socket.socketpair()
    pid=os.fork()
    if not pid:
        left.close()
        os.close(fd)
        right.settimeout(12)
        try:
            reason=None
            if normal:
                try:
                    isolate(nodes)
                except (OSError,RuntimeError) as e:
                    reason=str(e)
            drop_user(account,normal)
            allowed=[can_open(n) for n in nodes]
            log("READ_AS_SEVEN",profile[0],"groups="+("account" if normal else "primary-only"),
                "evdev="+str(allowed[0]),"joydev="+str(allowed[1]))
            if not normal:
                os._exit(0)
            require(all(allowed),"user cannot read both devices")
            require(reason is None,"SDL isolation: "+str(reason))
            steam_test(nodes,profile)
            sdl_test(nodes[0],right,profile)
            os._exit(0)
        except Exception as exc:
            log("USER_TEST_ERROR",profile[0],type(exc).__name__,str(exc)[:180])
            os._exit(1)
    right.close()
    left.settimeout(42)
    try:
        with left:
            while True:
                cmd=left.recv(1)
                if not cmd:
                    break
                require(normal and cmd in (b'D',b'U'),"invalid report state")
                send(fd,profile,cmd==b'D')
                left.sendall(b'+')
    except BaseException:
        with contextlib.suppress(ProcessLookupError):
            os.kill(pid,9)
        os.waitpid(pid,0)
        raise
    return os.waitpid(pid,0)[1]==0

def main():
    account=machine()
    log("SEVEN_GAMEPAD_BEGIN virtual input only")
    if not Path('/dev/uinput').exists():
        log("SEVEN_GAMEPAD_ERROR /dev/uinput unavailable")
        return 2
    try:
        active=subprocess.run(['/usr/bin/loginctl','show-seat','seat0','-p','ActiveSession','--value'],
                              text=True,capture_output=True,timeout=8)
        log("SEAT0 active_session="+str(bool(active.stdout.strip())))
    except (OSError,subprocess.TimeoutExpired):
        log("SEAT0 unknown")
    ok=True
    for profile in PROFILES:
        try:
            with device(profile) as (fd,nodes):
                log("PROFILE",profile[0],"virtual",*(str(node) for node in nodes))
                classified=udev(nodes,account.pw_uid)
                raw_test(fd,nodes,profile)
                user_test(fd,nodes,profile,account,False)
                userok=user_test(fd,nodes,profile,account,True)
                require(classified and userok,"see udev and user checks")
            log("PROFILE_OK",profile[0])
        except Exception as exc:
            ok=False
            log("PROFILE_ERROR",profile[0],type(exc).__name__,str(exc)[:280])
    log("SEVEN_GAMEPAD_OK" if ok else "SEVEN_GAMEPAD_INCOMPLETE")
    return 0 if ok else 1

if __name__=='__main__':
    if sys.argv[1:]==['--self-test']:
        require((HEADER.size,EVENT.size,JOY.size)==(1116,24,8),"bad data layouts")
        for p in PROFILES:
            require(len(descriptor(p,"test"))==1116,"descriptor")
            for down in (True,False):
                for item in report(p,down):
                    require(EVENT.unpack(EVENT.pack(0,0,*item))[2:]==item,"event")
        log("SEVEN_GAMEPAD_LAYOUT_OK")
        sys.exit(0)
    try:
        sys.exit(main())
    except Exception as exc:
        log("SEVEN_GAMEPAD_ERROR",type(exc).__name__,str(exc)[:180])
        sys.exit(2)
