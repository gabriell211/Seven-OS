#!/usr/bin/env python3
"""Exercise the unmodified signed boot image through the virtual keyboard and display."""
import functools
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess
import sys
import time

MIB = 1024 * 1024
ROOT_OFFSET = 65 * MIB
ROOT_SIZE = 176 * MIB
DATA_OFFSET = ROOT_OFFSET + ROOT_SIZE
DISK = Path("disk.img")
SECRET = Path("secret")
SERIAL = Path("serial.log")
FRAME = Path("display.ppm")
REASONS = """secure-boot cmdline root-integrity unlock apfs-module ambiguous-partitions
missing-partitions run-directory mountpoints read-only apfs system-init ext4 protected-layers
devtmpfs proc sysfs tmpfs unsafe-mountpoint dev-move proc-move sys-move run-move""".split()
DIAGNOSTICS = {
    "device-mapper": "Cannot initialize device-mapper",
    "invalid-device": "not a valid device",
    "module": "can't insert",
    "permission": "Operation not permitted",
    "verity": "Failed to activate",
    "bad-read": "Input/output error",
    "no-device": "No such device",
    "no-file": "No such file",
    "integrity": "Verificando a integridade",
    "tty": "Digite a senha",
    "switched": "SEVEN_APFS_PROTECTED_ROOT",
    "panic": "Kernel panic",
}


def ensure(value, reason):
    if not value:
        raise RuntimeError(reason)


def digest(path, offset=0, size=None):
    h = hashlib.sha256()
    with path.open("rb") as src:
        src.seek(offset)
        count = path.stat().st_size - offset if size is None else size
        while count:
            block = src.read(min(count, MIB))
            ensure(block, "short-read")
            h.update(block)
            count -= len(block)
    return h.digest()


# Match only public status words. No general OCR and no screen or key logs.
class Font:
    def __init__(self, height):
        path = Path(os.environ["REPO"]) / f"lib/fonts/font_8x{height}.c"
        self.height = height
        values = re.findall(rb"^\s*0x([0-9A-Fa-f]{2}),", path.read_bytes(), re.M)
        ensure(len(values) == height * 256, "font-data")
        self.rows = [bytes(int(bit) for bit in f"{int(value, 16):08b}") for value in values]

    @functools.lru_cache(maxsize=256)
    def pattern(self, text):
        rows = [b"".join(self.rows[ord(c) * self.height + y] for c in text)
                for y in range(self.height)]
        guide = max(range(self.height), key=lambda y: rows[y].count(1))
        return rows, guide

    def count(self, text, width, pixels):
        rows, guide = self.pattern(text)
        pos = 0
        found = 0
        while True:
            match = pixels.find(rows[guide], pos)
            if match < 0:
                return found
            pos = match + 1
            origin = match - guide * width
            if origin < 0 or (origin % width) + len(rows[0]) > width:
                continue
            if all(pixels.startswith(row, origin + i * width) for i, row in enumerate(rows)):
                found += 1


class QMP:
    def __init__(self, proc):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(10)
        for _ in range(200):
            ensure(proc.poll() is None, "qemu-start")
            try:
                self.sock.connect("qmp")
                break
            except (FileNotFoundError, ConnectionRefusedError):
                time.sleep(.05)
        else:
            raise RuntimeError("qmp-timeout")
        self.io = self.sock.makefile("rwb")
        ensure("QMP" in self.recv(), "qmp-greeting")
        self.ask("qmp_capabilities")

    def recv(self):
        line = self.io.readline()
        if not line:
            raise EOFError()
        return json.loads(line)

    def ask(self, command, **args):
        self.io.write(json.dumps({"execute": command, "arguments": args}).encode() + b"\n")
        self.io.flush()
        while True:
            reply = self.recv()
            if "event" not in reply:
                ensure("return" in reply, "qmp-" + command)
                return reply["return"]

    def password(self, wrong):
        secret = SECRET.read_text("ascii")
        ensure(re.fullmatch("[a-z]{12}", secret[:12]) and secret[12:]=="2;[]", "bad-test-fixture")
        if wrong:
            secret = ("b" if secret.startswith("a") else "a") + secret[1:]
        time.sleep(.25)
        for key in [*secret[:12], "2", "slash", "bracket_right", "backslash", "ret"]:
            self.ask("send-key", keys=[{"type": "qcode", "data": key}], **{"hold-time": 40})
            time.sleep(.15)

    def frame(self):
        self.ask("screendump", filename=str(FRAME.absolute()))
        with FRAME.open("rb") as f:
            ensure(f.readline().strip() == b"P6", "qmp-ppm")
            width, height = map(int, f.readline().split())
            ensure(f.readline().strip() == b"255", "qmp-depth")
            pixels = f.read()
        FRAME.unlink()
        ensure(len(pixels) == 3 * width * height, "qmp-size")
        # Regular fbcon text is light grey on black. Check the green channel.
        return width, pixels[1::3].translate(b"\x00" * 80 + b"\x01" * 176)

    def close(self):
        try:
            self.io.close()
        except (BrokenPipeError, ConnectionResetError):
            pass
        self.sock.close()


def exercise(mode, fonts):
    print("BOOTLAB_START", mode)
    SERIAL.unlink(missing_ok=True)
    Path("qmp").unlink(missing_ok=True)
    shutil.copyfile("template.fd", "vars.fd")
    args = [
        "qemu-system-x86_64", "-nodefaults", "-no-reboot", "-nic", "none",
        "-machine", "q35,smm=on,accel=tcg", "-cpu", "max", "-m", "768", "-smp", "1",
        "-global", "driver=cfi.pflash01,property=secure,value=on",
        "-drive", "if=pflash,unit=0,format=raw,readonly=on,file=" + os.environ["OVMF_CODE"],
        "-drive", "if=pflash,unit=1,format=raw,file=vars.fd",
        "-drive", "if=none,id=os,format=raw,file=disk.img",
        "-device", "virtio-blk-pci,drive=os,bootindex=1",
        "-device", "VGA", "-display", "none", "-monitor", "none",
        "-serial", "file:serial.log", "-qmp", "unix:qmp,server=on,wait=off",
    ]
    started = time.monotonic()
    proc = subprocess.Popen(args, stdin=subprocess.DEVNULL)
    qmp = None
    sent = 0
    observed = set()
    failure = ""
    last_frame = None
    try:
        qmp = QMP(proc)
        while proc.poll() is None:
            ensure(time.monotonic() - started < 240, "guest-timeout")
            time.sleep(.4)
            try:
                frame = qmp.frame()
            except (BrokenPipeError, ConnectionResetError, EOFError):
                break
            if frame == last_frame:
                continue
            last_frame = frame
            prompts = 0
            for font in fonts:
                prompts = max(prompts, font.count("Digite a senha para", *frame), font.count("Enter passphrase", *frame))
                for token, text in DIAGNOSTICS.items():
                    if token not in observed and font.count(text, *frame):
                        observed.add(token)
                        print("BOOTLAB_VGA", token)
                if font.count("SEVEN_APFS_FAILED", *frame):
                    for reason in sorted(REASONS, key=len, reverse=True):
                        if font.count("SEVEN_APFS_FAILED " + reason, *frame):
                            if failure != reason:
                                failure = reason
                                print("BOOTLAB_REFUSED", failure)
                            break
            if prompts > sent:
                ensure(mode != "TAMPER" and "tty" in observed, "unexpected-prompt")
                ensure(sent < (3 if mode == "WRONG" else 1), "unexpected-retry")
                ensure(not failure, "prompt-after-failure")
                sent += 1
                print("BOOTLAB_PROMPT", sent)
                qmp.password(mode == "WRONG")
        ensure(proc.wait(timeout=12) == 0, "qemu-error")
    finally:
        if qmp is not None:
            qmp.close()
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
        if SERIAL.is_file():
            for step in re.findall(rb"SEVEN_BOOTLAB_STEP ([a-z]+)", SERIAL.read_bytes()):
                if step in (b"mounts", b"mapping", b"base", b"changes", b"persistence"):
                    print("BOOTLAB_GUEST", step.decode())
    serial = SERIAL.read_bytes()
    # Some firmware selects ttyS0 as the default console. The secret prompt
    # still uses tty1, and both negative tests still need a precise failure.
    for reason in sorted(REASONS, key=len, reverse=True):
        if ("SEVEN_APFS_FAILED " + reason).encode() in serial:
            ensure(not failure or failure == reason, "conflicting-consoles")
            if not failure:
                failure = reason
                print("BOOTLAB_REFUSED", failure)
            break
    ensure(b"SEVEN_APFS_PROTECTED_ROOT" not in serial or mode in ("FIRST", "REBOOT"),
           "unexpected-root")
    if mode in ("FIRST", "REBOOT"):
        ensure(sent == 1 and not failure, "authentication")
        ensure(("SEVEN_BOOTLAB_" + mode + "_OK").encode() in serial, "guest-checks")
    else:
        ensure(b"SEVEN_BOOTLAB_" not in serial and "switched" not in observed, "unexpected-boot")
        if mode == "WRONG":
            ensure(sent == 3 and failure == "unlock", "wrong-passphrase")
        else:
            ensure(sent == 0 and "tty" not in observed and failure == "root-integrity",
                   "corruption-check")
    print(f"BOOTLAB_{mode}_OK seconds={time.monotonic() - started:.1f}")


def main():
    # Never open a block device. Only the throwaway regular image created by 'run'.
    ensure(Path.cwd() == Path(os.environ["TMPDIR"]) and Path.cwd().name.startswith("bootlab."),
           "lab-directory")
    ensure(not DISK.is_symlink() and DISK.is_file() and DISK.stat().st_size == 308 * MIB,
           "lab-disk")
    fonts = (Font(16), Font(8))
    base = digest(Path("rootfs.apfs"))
    ensure(digest(DISK, ROOT_OFFSET, ROOT_SIZE) == base, "disk-copy")
    for mode in ("FIRST", "REBOOT"):
        exercise(mode, fonts)
        ensure(digest(DISK, ROOT_OFFSET, ROOT_SIZE) == base, "base-changed")
    data = digest(DISK, DATA_OFFSET, 64 * MIB)
    exercise("WRONG", fonts)
    ensure(digest(DISK, ROOT_OFFSET, ROOT_SIZE) == base, "base-changed")
    ensure(digest(DISK, DATA_OFFSET, 64 * MIB) == data, "wrong-wrote-data")
    # Corrupt an interior byte of APFS, leaving its superblock, GPT and EFI image intact.
    with DISK.open("r+b") as f:
        where = ROOT_OFFSET + ROOT_SIZE // 2
        f.seek(where)
        original = f.read(1)
        f.seek(where)
        f.write(bytes([original[0] ^ 1]))
    ensure(digest(DISK, ROOT_OFFSET, ROOT_SIZE) != base, "corruption-missing")
    exercise("TAMPER", fonts)
    ensure(digest(DISK, DATA_OFFSET, 64 * MIB) == data, "tamper-wrote-data")
    print("BOOTLAB_VERIFIED SecureBoot=1 SetupMode=0 LUKS2 dm-verity APFS-ro home-rw-nosuid-nodev tmpfs")


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    try:
        main()
    except Exception as error:
        # Never emit QMP data, input, raw serial output or tracebacks.
        print("BOOTLAB_FAILED", str(error) if type(error) is RuntimeError else type(error).__name__,
              file=sys.stderr)
        sys.exit(1)
