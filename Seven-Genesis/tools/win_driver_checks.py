#!/usr/bin/env python3
"""Confere no QEMU o despacho dos dois .sys, inclusive na ausência de hardware."""
import json
import re
import subprocess
import sys
import time

from check import OUT, QEMU, ROOT, digest, require, run
from console_checks import expect, send_key, snapshot

DEST = OUT / "win64-drivers"
ISO = OUT / "seven-genesis.iso"
SRC = ROOT / "drivers/windows"


def verify(text, edu, video, boot):
    lines = [s for s in text.splitlines() if s.startswith("NATIVE ")]
    for name, success, ident in (("SevenEdu", edu, "11e81234"), ("SevenVideo", video, "10501af4")):
        require(lines.pop(0) == "NATIVE DriverEntry cpl=3", text)
        status = "00000000" if success else "c000000e"
        if success:
            probe = re.fullmatch(rf"NATIVE {name} pci=00:([01][0-9a-f])\.0 offset=0 valor={ident}", lines.pop(0))
            require(probe, text)
            expected = int(probe[1], 16) + 5
            if name == "SevenVideo":
                require(re.fullmatch(rf"NATIVE SevenVideo pci=00:{probe[1]}\.0 offset=8 valor=03[0-9a-f]{{6}}", lines.pop(0)), text)
                expected += 1
        else:
            expected = 36
        require(lines.pop(0) == f"NATIVE retorno={status} chamadas={expected}", text)
        if boot:
            require(lines.pop(0) == f"NATIVE {name}.sys status={status}", text)
        else:
            label = "detectado" if success else "ausente"
            require(text.count(f"{name}.sys / {label}\n") == 1, text)
    require(not lines and not any(term in text for term in ("PANIC", "PROCESSO falha", "tempo esgotado")), text)


def case(fw, edu, video):
    label = f"{fw.lower()}-{'edu' if edu else 'sem-edu'}-{'virtio' if video else 'vga'}"
    folder = DEST / label
    folder.mkdir(exist_ok=True, parents=True)

    def script(send, tty, serial, path, png, frame):
        start = serial.stat().st_size
        send_key(send, "ret")
        expect(serial, start, "TERMINAL_READY\n")

        def command(cmd):
            pos = serial.stat().st_size
            tty.sendall((cmd + "\n").encode())
            result = expect(serial, pos, "TERMINAL_DONE\n")
            require(result.startswith(f"seven > {cmd}\n"), result)
            return result

        def free():
            return int(re.search(r"livres (\d+) KiB", command("free"))[1])

        before = free()
        for _ in range(2):
            verify(command("lspci windows"), edu, video, False)
        require(before == free(), "Nova reserva física durante a repetição dos diagnósticos")
        time.sleep(.35)
        snapshot(send, path).save(folder / "terminal.png")
        trace = serial.read_bytes()[start:].decode().replace("\r", "")
        (folder / "diagnostico.log").write_text(trace, encoding="utf-8")

    config = (fw, "pc" if fw == "BIOS" else "q35", "virtio-vga" if video else "VGA",
              edu, 128 if fw == "BIOS" else 256)
    row = run(ISO, config, folder, [], "normal", script=script)
    verify((folder / (row["caso"] + ".log")).read_text(), edu, video, True)
    return dict(row, pasta=label, diagnosticos_por_modulo=3)


if __name__ == "__main__":
    subprocess.run([sys.executable, "-B", SRC / "build.py", "--check", "--test"], check=True)
    tests = [case(fw, edu, video) for fw in ("BIOS", "UEFI")
             for edu in (True, False) for video in (True, False)]
    for edu in (True, False):
        for gpu in ("virtio-vga", "VGA"):
            group = [t for t in tests if t["edu"] == edu and t["gpu"] == gpu]
            require(len(group) == 2 and group[0]["pixels_rgb_sha256"] == group[1]["pixels_rgb_sha256"],
                    "Divergência na área de trabalho")
    data = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                iso_sha256=digest(ISO.read_bytes()), rede=False, cpu="qemu64", acelerador="TCG",
                modulos={p.name: digest(p.read_bytes()) for p in sorted(SRC.glob("Seven*.sys"))},
                testes=tests)
    (DEST / "resultados.json").write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n",
                                         encoding="utf-8")
    print("8 boots, 48 entradas Native verificadas. Com e sem EDU e GPU VirtIO.")
