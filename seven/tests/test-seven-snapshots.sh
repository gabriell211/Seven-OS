#!/usr/bin/env bash
# No mounts, devices, root access, network, or Btrfs installation required.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
tool="$(cd "$(dirname "$0")/.." && pwd)/package/seven-system-tools/files/seven-snapshots"
test -x "$tool"
"$tool" --help | grep -q 'restaurar ID'
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 -IB - "$tool" "$work" <<'PY'
import contextlib
import errno
import importlib.machinery
import importlib.util
import io
import os
from pathlib import Path
import shutil
import stat
import struct
import sys
from types import SimpleNamespace
from unittest import mock

loader = importlib.machinery.SourceFileLoader("snapshots", sys.argv[1])
spec = importlib.util.spec_from_loader(loader.name, loader)
app = importlib.util.module_from_spec(spec)
loader.exec_module(app)
run = Path(sys.argv[2]) / "run"
top = run / "seven-root/data"
store = top / "@snapshots"
live = False
flags = "rw,nodev,nosuid,noexec"
extra = ""
dm = "CRYPT-LUKS2-" + "a" * 32 + "-seven-data"
trees = {}
nested = False
fail_second = False
calls = []


def register(folder, number, parent, ro=False, origin=0):
    trees[folder.stat().st_ino] = (number, parent, ro, origin)


store.mkdir(parents=True)
for d in (run, top.parent, top, store):
    d.chmod(0o700)
register(top, 5, 0)
register(store, 260, 5)
for n, name in enumerate(app.NAMES, 256):
    d = top / name
    d.mkdir()
    d.chmod(0o755)
    (d / "mark").write_text("original-" + name)
    register(d, n, 5)


def fixture_open(name, flags, **kw):
    return os.open(run if name == "/run" else name, flags, **kw)


def fixture_stat(fd):
    st = os.fstat(fd)
    return SimpleNamespace(st_mode=st.st_mode, st_uid=0, st_gid=0,
                           st_ino=256 if st.st_ino in trees else st.st_ino)


def metadata(path):
    if path == "/proc/cmdline":
        value = "rootfstype=ramfs seven.live=1" if live else "seven.slot=A"
    elif path == "/proc/self/mountinfo":
        mount = app.RESCUE if live else app.INSTALLED
        value = f"11 1 0:1 / {mount} {flags} - btrfs /dev/mapper/seven-data rw,subvolid=5\n" + extra
    elif path == "/sys/dev/block/253:0/dm/uuid":
        value = dm
    else:
        raise AssertionError(path)
    return SimpleNamespace(read_text=lambda **kw: value)


# Emulate kernel replies, not the state machine. The actual CLI validates
# metadata, decodes ioctl buffers and runs renameat2 on private directories.
def ioctl(fd, request, buf=None):
    path = Path(os.readlink(f"/proc/self/fd/{fd}"))
    if request == 0x9408:  # BTRFS_IOC_SYNC
        return 0
    if request == 0x8400941F:
        struct.pack_into("<Q", buf, 8, 1)
    elif request == 0x81F8943C:
        n, parent, ro, origin = trees[path.stat().st_ino]
        if path.parent == top and path.name in app.NAMES:
            parent = 5
        elif path.name in app.NAMES:
            parent = 260
        struct.pack_into("<Q", buf, 0, n)
        if n != 5:
            buf[8:8+len(path.name)] = path.name.encode()
        struct.pack_into("<Q", buf, 264, parent)
        struct.pack_into("<Q", buf, 288, ro)
        struct.pack_into("<Q", buf, 296, n)
        struct.pack_into("<Q", buf, 312, origin)
    elif request == 0xD000943D:
        buf[4088] = int(nested)
    elif request == 0x50009417:
        assert len(buf) == 4096 and buf[24:56] == bytes(32)
        source, _, bits = struct.unpack_from("<qQQ", buf)
        source = Path(os.readlink(f"/proc/self/fd/{source}"))
        name = buf[56:].split(b"\0", 1)[0].decode()
        assert name == source.name and bits in (0, 2)
        if fail_second and name == "@apps":
            raise OSError(errno.ENOSPC, "simulated")
        calls.append((name, bits))
        shutil.copytree(source, path / name)
        register(path / name, 300 + len(calls), 260, bool(bits), trees[source.stat().st_ino][0])
    else:
        raise AssertionError(hex(request))
    return 0


app.Path = metadata
app.mount_number = lambda _: "11"
app.fcntl = SimpleNamespace(**{**vars(app.fcntl), "ioctl": ioctl})
app.os = SimpleNamespace(**{**vars(os), "open": fixture_open, "fstat": fixture_stat,
    "geteuid": lambda: 0, "path": SimpleNamespace(basename=os.path.basename, samefile=lambda *_: True),
    "stat": lambda _: SimpleNamespace(st_mode=stat.S_IFBLK, st_rdev=os.makedev(253, 0))})


def command(*args, denied=False, confirm=False):
    output = io.StringIO()
    answer = "RESTAURAR " + args[-1] if confirm else ""
    with contextlib.redirect_stdout(output), mock.patch("builtins.input", return_value=answer), \
            mock.patch.object(sys.stdin, "isatty", return_value=True):
        try:
            app.main(list(args))
        except (app.Refusal, OSError):
            if not denied:
                raise
        else:
            assert not denied, args
    return output.getvalue()


def values(folder):
    return [(folder / name / "mark").read_text() for name in app.NAMES]


assert "Nenhum par" in command("listar")
command("restaurar", "../arquivo", denied=True)
dm, original_dm = "CRYPT-PLAIN-test", dm
command("criar", denied=True)
dm = original_dm
flags, required = "rw,nodev,nosuid", flags
command("criar", denied=True)
flags = required
store.chmod(0o755)
command("criar", denied=True)
store.chmod(0o700)
nested = True
command("criar", denied=True)
nested = False
assert not calls
with app.volume(False):
    command("criar", denied=True)
fail_second = True
command("criar", denied=True)
fail_second = False
assert "preparação incompleta" in command("listar")
assert "Nenhum par" in command("listar")
ident = command("criar").split()[-1]
assert calls[-2:] == [("@home", 2), ("@apps", 2)]
assert ident in command("listar")
command("restaurar", ident, denied=True, confirm=True)
top = top.rename(run / "seven-resgate")
store = top / "@snapshots"
live = True
extra = "12 1 0:2 /@home /home rw - btrfs /dev/dm-0 rw\n"
command("restaurar", ident, denied=True, confirm=True)
extra = ""
link = store / app.new_id()
link.symlink_to(store / ident)
command("restaurar", link.name, denied=True, confirm=True)
assert "inválido" in command("listar")
for name in app.NAMES:
    (top / name / "mark").write_text("current-" + name)
current = values(top)
frozen = values(store / ident)
command("restaurar", ident, denied=True)
assert values(top) == current
command("restaurar", ident, confirm=True)
assert calls[-2:] == [("@home", 0), ("@apps", 0)]
assert values(top) == values(store / ident) == frozen
originals, = store.glob("anteriores-*")
assert values(originals) == current

# Simulate an interruption after the first atomic exchange and before the second.
for name in app.NAMES:
    (top / name / "mark").write_text("another-" + name)
another = values(top)
move = app.move


def interrupt(src, name, dst, new, flags=1):
    if flags == 2 and name == "@apps":
        raise OSError(errno.EIO, "simulated")
    move(src, name, dst, new, flags)


with mock.patch.object(app, "move", interrupt):
    command("restaurar", ident, confirm=True, denied=True)
assert values(top) == [frozen[0], another[1]]
assert "pendente" in command("listar")
command("criar", denied=True)
command("restaurar", app.new_id(), denied=True, confirm=True)
command("restaurar", ident, confirm=True)
assert not (store / app.PENDING).exists()
assert values(top) == values(store / ident) == frozen
assert sorted(values(d) for d in store.glob("anteriores-*")) == sorted([another, current])
print("SEVEN_SNAPSHOTS_SIMULATED_OK")
PY
