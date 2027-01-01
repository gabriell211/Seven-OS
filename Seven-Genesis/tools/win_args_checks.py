#!/usr/bin/env python3
"""Injeta teclas PS/2 e comandos da UART. O EXE em C imprime sua linha real."""
import json
from pathlib import Path
import re
from runpy import run_path
import subprocess
from tempfile import TemporaryDirectory

from check import OUT, ROOT, QEMU, compare, digest, require, run
from console_checks import changed, expect, send_key
from icon_checks import steady

SOURCE = ROOT / "tests/windows/env/args.c"
BUILD = run_path(str(SOURCE.parents[1] / "abi/build.py"))["build"]
IMPORTS = {"KERNEL32.dll": ("GetLastError", "SetLastError", "GetCommandLineA",
                           "GetCommandLineW", "OutputDebugStringW")}
COMMANDS = (
    ('run exe "ação sete" 42', 'C:\\ARGS.EXE "ação sete" 42'),
    ('run exe "" "a  b" saida', 'C:\\ARGS.EXE "" "a  b" saida'),
    ("run exe", "C:\\ARGS.EXE"),
)


def portuguese(send):
    for key in (*"run", "spc", *"exe", "spc"):
        send_key(send, key)
    send_key(send, "shift", "grave_accent")
    for key in ("a", "semicolon", "apostrophe", "a", "o", "spc", *"sete"):
        send_key(send, key)
    send_key(send, "shift", "grave_accent")
    for key in ("spc", "4", "2", "ret"):
        send_key(send, key)


def actions(folder, launches, size):
    def exercise(send, tty, serial, path, png, desktop):
        start = serial.stat().st_size
        boot = serial.read_bytes()[:start].decode(errors="replace")
        require(f"MODULO Windows bytes={size} arquivo=ARGS.EXE" in boot and "USUARIO exe" not in boot, boot)
        try:
            send_key(send, "ret")
            expect(serial, start, "TERMINAL_READY\n")
            frame = steady(send, path, lambda f: changed(f, desktop.tobytes()) > 11000, "terminal")
            for index, (command, answer) in enumerate(COMMANDS):
                at = serial.stat().st_size
                if index == 0:
                    portuguese(send)
                else:
                    tty.sendall((command + "\n").encode("ascii"))
                transcript = expect(serial, at, "TERMINAL_DONE\n")
                lines = transcript.splitlines()
                require(len(lines) == 6, transcript)
                pid_match = re.fullmatch(r"USUARIO exe cpl=3 pid=([1-9][0-9]*)", lines[1])
                require(pid_match, transcript)
                pid = int(pid_match[1])
                require(lines == [f"seven > {command}", f"USUARIO exe cpl=3 pid={pid}",
                                  f"PROCESSO saida=42 pid={pid} chamadas=6", answer,
                                  "Retorno 42", "TERMINAL_DONE"], transcript)
                launches.append(dict(entrada="ABNT2" if index == 0 else "UART", comando=command,
                                     pid=pid, cpl=3, chamadas=6, texto=answer, retorno=42))
                prev = frame.tobytes()
                frame = steady(send, path, lambda pic: changed(pic, prev) > 100, command)
            frame.save(folder / "terminal.png")
        finally:
            trace = serial.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "execucao.log").write_text(trace, encoding="utf-8")
        require(len({row["pid"] for row in launches}) == len(COMMANDS) and
                trace.count("USUARIO exe") == len(COMMANDS) and
                not any(s in trace for s in ("PANIC", "ERRO", "PROCESSO falha")), trace)
    return exercise


def main():
    dest = OUT / "win64-argumentos"
    iso = OUT / "seven-genesis.iso"
    results, proofs = [], {}
    with TemporaryDirectory(prefix="genesis-argumentos-") as tmp:
        directory = Path(tmp)
        exe = BUILD(directory, IMPORTS, SOURCE)
        disk = directory / "entrada.img"
        subprocess.run(["mformat", "-C", "-i", disk, "-T", "32768", "-H", "0",
                        "-v", "GENESIS", "::"], check=True)
        samples = {"TESTE.ELF": ROOT / "tests/linux/saida.elf", "TESTE.APK": ROOT / "tests/android/saida.apk",
                   "ARGS.EXE": directory / "args.exe"}
        for name, binary in samples.items():
            subprocess.run(["mcopy", "-i", disk, binary, "::" + name], check=True)
            stored = subprocess.check_output(["mtype", "-i", disk, "::" + name])
            require(stored == binary.read_bytes(), f"Arquivo divergente na FAT16 {name}")
        before = digest(disk.read_bytes())
        for firmware in ("BIOS", "UEFI"):
            folder = dest / firmware.lower()
            folder.mkdir(parents=True, exist_ok=True)
            launches = []
            case = (firmware, "pc", "virtio-vga", False, 128)
            info = run(iso, case, folder, [], "normal", disk, script=actions(folder, launches, len(exe)))
            require(digest(disk.read_bytes()) == before, "Disco FAT16 alterado")
            info.update(execucoes=launches, disco_preservado=True, comandos_distintos=1,
                        linhas_terminal=len(launches))
            results.append(info)
            for suffix in (info["caso"] + ".log", info["caso"] + ".png", "execucao.log", "terminal.png"):
                proofs[firmware.lower() + "/" + suffix] = digest((folder / suffix).read_bytes())
    compare(results)
    require(proofs["bios/terminal.png"] == proofs["uefi/terminal.png"], "Terminal mudou entre firmwares")
    summary = dest / "resultados.json"
    report = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                  cpu="qemu64", vcpus=1, acelerador="TCG", rede=False, iso_sha256=digest(iso.read_bytes()),
                  arquivo_sha256=digest(exe), fonte_sha256=digest(SOURCE.read_bytes()), disco_sha256=before,
                  testes=results, evidencias_sha256=proofs)
    summary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    checks = {**proofs, summary.name: digest(summary.read_bytes())}
    (dest / "SHA256SUMS").write_text("".join(f"{h}  {n}\n" for n, h in sorted(checks.items())))
    print("Seis execuções pelo terminal, com ABNT2 e UART em BIOS e UEFI, verificadas em CPL3.")


if __name__ == "__main__":
    main()
