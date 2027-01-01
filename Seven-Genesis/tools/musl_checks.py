#!/usr/bin/env python3
"""Executa BusyBox original somente dentro de VMs descartáveis do Genesis."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

from check import OUT, QEMU, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from get_busybox import BUILDS, DEST as CACHE
from icon_checks import steady
from win_checks import verify_text

RTC = "2026-12-30T10:07:00"
DATE = r"Wed Dec 30 10:07:[0-5][0-9] UTC 2026"
FILES = ("DATE.ELF", "UNAME.ELF", "BUSYBOX.ELF")
COMMANDS = (
    ("run elf expr 7 * 6", "42"),
    ("run elf uname -m", "x86_64"),
    ("run elf id -u", "1000"),
    ("run elf date +%Y-%m-%d", "2026-12-30"),
    ("run elf printf %s sete", "sete"),
)


def check_process(trace, label, expected, *, terminal=False):
    """Confere a entrada e saída do mesmo processo antes de examinar a resposta."""
    lines = trace.splitlines()
    events = [line for line in lines if line.startswith(("USUARIO ", "PROCESSO "))]
    require(len(events) == 2, trace)
    entry = re.fullmatch(r"USUARIO elf cpl=3 pid=([1-9]\d*)", events[0])
    require(entry, trace)
    pid = int(entry[1])
    end = re.fullmatch(rf"PROCESSO saida=0 pid={pid} chamadas=([1-9]\d*)", events[1])
    require(end and 2 <= int(end[1]) <= 512, trace)
    rest = lines[lines.index(events[1]) + 1:]
    if terminal:
        require(lines[0] == "seven > " + label and rest == [expected, "Retorno 0", "TERMINAL_DONE"], trace)
        text = expected
    else:
        prefix = "DUPLO elf retorno=0 texto="
        require(len(rest) == 1 and rest[0].startswith(prefix), trace)
        text = rest[0][len(prefix):]
        require(re.fullmatch(expected, text), trace)
    return dict(acao=label, cpl=3, pid=pid, chamadas=int(end[1]), retorno=0, texto=text)


def actions(folder, launches, size):
    def exercise(send, tty, serial, path, png, frame):
        start = serial.stat().st_size
        boot = serial.read_bytes()[:start].decode(errors="replace")
        expected = [f"MODULO Linux bytes={size} arquivo={name}" for name in FILES]
        require([line for line in boot.splitlines() if line.startswith("MODULO Linux ")] == expected, boot)
        require("USUARIO elf" not in boot, boot)
        x, y = frame.width - 84, (frame.height - 45) // 2 - min(128, (frame.height - 146) // 3)
        marker = f"CLIQUE {x} {y}\n"
        try:
            move(send, "x", x - frame.width // 2)
            move(send, "y", y - frame.height // 2)
            for i, name in enumerate(FILES):
                if i:
                    at = serial.stat().st_size
                    send_key(send, "spc")
                    expect(serial, at, f"PAGINA {i+1}/3\n")
                    old = frame.tobytes()
                    frame = steady(send, path, lambda pic: changed(pic, old) > 100, name)
                if name == "BUSYBOX.ELF":
                    break
                at = serial.stat().st_size
                click(send)
                first = expect(serial, at, marker)
                require("USUARIO " not in first and "DUPLO " not in first, first)
                at = serial.stat().st_size
                click(send)
                expect(serial, at, marker)
                expect(serial, at, "DUPLO elf ")
                trace = expect(serial, at, "texto=")
                output = trace.split("texto=", 1)[1]
                if "\n" not in output:
                    # O relógio emite segundos variáveis. Esperar o fim real da linha.
                    trace = expect(serial, at, " UTC 2026\n" if i == 0 else "Seven Genesis\n")
                rec = check_process(trace, name, DATE if i == 0 else "Seven Genesis")
                base = frame.tobytes()
                panel = steady(send, path, lambda p: changed(p, base) > 11000, name)
                panel.save(folder / ("date.png" if i == 0 else "uname.png"))
                rec["pixels_conferidos"] = verify_text(panel, rec["texto"])
                launches.append(rec)
                at = serial.stat().st_size
                send_key(send, "esc")
                expect(serial, at, "PAINEL_FECHADO\n")
                steady(send, path, lambda p: p.tobytes() == base, "retorno à mesa")

            at = serial.stat().st_size
            send_key(send, "ret")
            expect(serial, at, "TERMINAL_READY\n")
            base = frame.tobytes()
            term = steady(send, path, lambda p: changed(p, base) > 11000, "terminal")
            for command, text in COMMANDS:
                at = serial.stat().st_size
                tty.sendall((command + "\n").encode())
                trace = expect(serial, at, "TERMINAL_DONE\n")
                launches.append(check_process(trace, command, text, terminal=True))
                previous = term.tobytes()
                term = steady(send, path, lambda p: changed(p, previous) > 100, command)
            term.save(folder / "terminal.png")
        finally:
            transcript = serial.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "execucao.log").write_text(transcript, encoding="utf-8")
        require(transcript.count("CLIQUE ") == 4 and transcript.count("DUPLO ") == 2
                and transcript.count("PAINEL_FECHADO") == 2 and transcript.count("TERMINAL_DONE") == 5
                and transcript.count("USUARIO ") == 7 and len({app["pid"] for app in launches}) == 7
                and not any(s in transcript for s in ("PANIC", "ERRO", "REJEITADO", "PROCESSO falha")),
                transcript)
    return exercise


def suite(variant):
    subprocess.run([sys.executable, "-B", ROOT / "tools/get_busybox.py", "--check", "--variant", variant],
                   check=True)
    branch, version, local, package_hash, binary_hash, size, kind = BUILDS[variant]
    binary = CACHE / local
    require(digest(binary.read_bytes()) == binary_hash, "ELF divergente")
    samples = {name: binary for name in FILES}
    samples.update({"TESTE.EXE": ROOT / "tests/windows/saida.exe", "TESTE.APK": ROOT / "tests/android/saida.apk"})
    iso = OUT / "seven-genesis.iso"
    destination = OUT / ("musl-" + variant)
    results = []
    proofs = {}
    with TemporaryDirectory(prefix="genesis-musl-") as tmp:
        disk = Path(tmp) / "entrada.img"
        subprocess.run(["mformat", "-C", "-i", disk, "-T", "32768", "-H", "0", "-v", "GENESIS",
                        "::"], check=True)
        for name, sample in samples.items():
            subprocess.run(["mcopy", "-i", disk, sample, "::" + name], check=True)
            stored = subprocess.check_output(["mtype", "-i", disk, "::" + name])
            require(stored == sample.read_bytes(), f"Cópia FAT16 divergente em {name}")
        before = digest(disk.read_bytes())
        for firmware in ("BIOS", "UEFI"):
            folder = destination / firmware.lower()
            folder.mkdir(parents=True, exist_ok=True)
            case = (firmware, "pc", "virtio-vga", False, 256)
            launches = []
            info = run(iso, case, folder, [], "normal", disk, script=actions(folder, launches, size), rtc=RTC)
            require(digest(disk.read_bytes()) == before, "Disco FAT16 alterado")
            info.update(duplos_cliques=2, execucoes=launches, disco_preservado=True)
            results.append(info)
            for suffix in (info["caso"] + ".log", info["caso"] + ".png", "execucao.log",
                           "date.png", "uname.png", "terminal.png"):
                proofs[firmware.lower() + "/" + suffix] = digest((folder / suffix).read_bytes())
    compare(results)
    report = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                  cpu="qemu64", vcpus=1, acelerador="TCG", rtc_utc=RTC, rede=False,
                  iso_sha256=digest(iso.read_bytes()), disco_sha256=before, pacote_sha256=package_hash,
                  ramo=branch, versao=version, elf="ET_EXEC" if kind == 2 else "ET_DYN",
                  amostras_sha256={n: digest(p.read_bytes()) for n, p in samples.items()},
                  testes=results, evidencias_sha256=proofs)
    summary = destination / "resultados.json"
    summary.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    hashes = {**proofs, summary.name: digest(summary.read_bytes())}
    (destination / "SHA256SUMS").write_text(
        "".join(f"{h}  {n}\n" for n, h in sorted(hashes.items())), encoding="utf-8")
    print(f"BusyBox {version}, {variant}. Dois boots, quatro duplos cliques e dez comandos em CPL 3.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--variant", choices=["pie", "exec", "both"], default="both")
    variant = parser.parse_args().variant
    for mode in (("pie", "exec") if variant == "both" else (variant,)):
        suite(mode)
