#!/usr/bin/env python3
"""Abre dois PE32+ UTF-16 por duplo clique em VMs BIOS e UEFI sem rede."""
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

from check import OUT, ROOT, QEMU, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import FONT, steady

SOURCE = ROOT / "tests/windows"
TITLE = "Diálogo Win64"
HELLO = "Olá, ação no Seven!"
MESSAGE = "São Paulo, Brasil"
UNITS = len(MESSAGE.encode("utf-16le")) // 2
PROGRAMS = [("dialogo", 1, HELLO, 2), ("console", UNITS, MESSAGE, 5)]


def verify_text(frame, text, title=False):
    """Compara os pixels recebidos por QMP ao atlas do Genesis, inclusive os acentos."""
    font, y = (3, 20) if title else (2, 68)
    y += frame.height // 2 - 102
    glyphs = [struct.unpack_from("<IbbBBB", FONT, 9 * (font * 224 + ord(c) - 32))
              for c in text]
    x = frame.width // 2 - sum(g[-1] for g in glyphs) // 2
    background = frame.getpixel((x - 10, y))
    palettes = {(17, 28, 53): (246, 249, 255), (249, 250, 255): (16, 25, 53)}
    require(background in palettes, f"Painel inesperado para {text}")
    ink = palettes[background]
    pixels = {}
    for start, dx, dy, w, h, advance in glyphs:
        for j in range(h):
            for i in range(w):
                a = FONT[224 * 6 * 9 + start + j * w + i]
                a += a >> 7
                pos = x + dx + i, y + dy + j
                old = pixels.get(pos, background)
                pixels[pos] = tuple((b * (256 - a) + c * a) >> 8 for b, c in zip(old, ink))
        x += advance
    wrong = sum(frame.getpixel(xy) != rgb for xy, rgb in pixels.items())
    require(pixels and wrong == 0, f"Texto {text!r} com {wrong} pixels divergentes")
    return len(pixels)


def actions(folder, launches, programs, source):
    def exercise(send, tty, record, path, png, desktop):
        start = record.stat().st_size
        boot = record.read_bytes()[:start].decode(errors="replace")
        for sample, *_ in programs:
            name = sample.upper() + ".EXE"
            size = (source / (sample + ".exe")).stat().st_size
            require(f"MODULO Windows bytes={size} arquivo={name}" in boot, boot)
        require("USUARIO exe" not in boot, "Abertura automática de EXE")
        try:
            move(send, "x", 940 - desktop.width // 2)
            move(send, "y", 361 - desktop.height // 2)
            for index, (name, status, text, calls) in enumerate(programs):
                if index:
                    offset = record.stat().st_size
                    send_key(send, "spc")
                    expect(record, offset, f"PAGINA {index + 1}/{len(programs)}\n")
                    old = desktop.tobytes()
                    desktop = steady(send, path, lambda f: changed(f, old) > 100, "segunda página")

                offset = record.stat().st_size
                click(send)
                first = expect(record, offset, "CLIQUE 940 361\n")
                require("USUARIO " not in first and "DUPLO " not in first, first)
                offset = record.stat().st_size
                click(send)
                expect(record, offset, "CLIQUE 940 361\n")
                trace = expect(record, offset, "PROCESSO suspenso" if name == "dialogo"
                               else "PROCESSO saida=")
                match = re.search(r"^USUARIO exe cpl=3 pid=([1-9][0-9]*)$", trace, re.MULTILINE)
                require(match, trace)
                pid = int(match[1])
                base = desktop.tobytes()
                checks = {}
                dialog = []
                if name == "dialogo":
                    dialog = [f"PROCESSO suspenso pid={pid}", f"DIALOGO titulo={TITLE} texto={text}",
                              f"PROCESSO resposta=1 pid={pid}"]
                    expect(record, offset, dialog[1] + "\n")
                    box = steady(send, path, lambda f: changed(f, base) > 11000, name)
                    box.save(folder / "dialogo.png")
                    checks["titulo"] = verify_text(box, TITLE, True)
                    checks["mensagem"] = verify_text(box, HELLO)
                    before = record.read_bytes()[offset:]
                    require(b"PROCESSO saida=" not in before and b"DUPLO " not in before, before)
                    send_key(send, "ret")
                    base = box.tobytes()
                result = f"DUPLO exe retorno={status} texto={text}"
                trace = expect(record, offset, result + "\n")
                events = [s for s in trace.splitlines()
                          if s.startswith(("USUARIO ", "PROCESSO ", "DIALOGO ", "DUPLO "))]
                require(events == [f"USUARIO exe cpl=3 pid={pid}", *dialog,
                                   f"PROCESSO saida={status} pid={pid} chamadas={calls}", result],
                        trace)
                panel = steady(send, path, lambda f: changed(f, base) > 100, "saída")
                panel.save(folder / f"{name}-saida.png")
                checks["saida"] = verify_text(panel, text)
                close = record.stat().st_size
                send_key(send, "esc")
                expect(record, close, "PAINEL_FECHADO\n")
                steady(send, path, lambda f: f.tobytes() == desktop.tobytes(), "retorno à mesa")
                launches.append(dict(arquivo=name + ".exe", cpl=3, pid=pid, chamadas=calls,
                                     retorno=status, texto=text, pixels_conferidos=checks))
        finally:
            trace = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "execucao.log").write_text(trace, encoding="utf-8")
        total = len(programs)
        require(trace.count("CLIQUE ") == 2 * total and trace.count("USUARIO exe ") == total
                and trace.count("PAINEL_FECHADO") == total
                and len({run["pid"] for run in launches}) == total
                and not any(s in trace for s in ("PANIC", "ERRO", "REJEITADO")), trace)

    return exercise


def suite(programs, destination, builder, source=SOURCE):
    subprocess.run([sys.executable, "-B", source / builder, "--check"], check=True)
    samples = {"TESTE.ELF": ROOT / "tests/linux/saida.elf", "TESTE.APK": ROOT / "tests/android/saida.apk"}
    for name, *_ in programs:
        samples[name.upper() + ".EXE"] = source / (name + ".exe")
    iso = OUT / "seven-genesis.iso"
    results = []
    proofs = {}
    with TemporaryDirectory(prefix="genesis-unicode-") as tmp:
        disk = Path(tmp) / "entrada.img"
        subprocess.run(["mformat", "-C", "-i", disk, "-T", "32768", "-H", "0", "-v", "GENESIS",
                        "::"], check=True)
        for name, sample in samples.items():
            subprocess.run(["mcopy", "-i", disk, sample, "::" + name], check=True)
        before = digest(disk.read_bytes())
        for firmware in ("BIOS", "UEFI"):
            folder = destination / firmware.lower()
            folder.mkdir(parents=True, exist_ok=True)
            # O controlador PIIX3 IDE é o mesmo para os dois firmwares.
            case = (firmware, "pc", "virtio-vga", False, 256)
            launches = []
            info = run(iso, case, folder, [], "normal", disk, script=actions(folder, launches, programs, source))
            require(digest(disk.read_bytes()) == before, "Disco FAT16 alterado")
            info.update(duplos_cliques=len(programs), execucoes=launches, disco_preservado=True)
            results.append(info)
            images = [name + "-saida.png" for name, *_ in programs]
            if "DIALOGO.EXE" in samples:
                images.append("dialogo.png")
            for suffix in [info["caso"] + ".log", info["caso"] + ".png", "execucao.log", *images]:
                proofs[firmware.lower() + "/" + suffix] = digest((folder / suffix).read_bytes())
    compare(results)
    info = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                cpu="qemu64", vcpus=1, acelerador="TCG", rede=False, iso_sha256=digest(iso.read_bytes()),
                amostras_sha256={n: digest(p.read_bytes()) for n, p in samples.items()},
                testes=results, evidencias_sha256=proofs)
    summary = destination / "resultados.json"
    summary.write_text(json.dumps(info, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    hashes = {**proofs, summary.name: digest(summary.read_bytes())}
    (destination / "SHA256SUMS").write_text(
        "".join(f"{h}  {n}\n" for n, h in sorted(hashes.items())), encoding="utf-8")
    print(f"Dois boots, {2 * len(programs)} duplos cliques e texto Win64 UTF-16 conferido em CPL3.")


if __name__ == "__main__":
    suite(PROGRAMS, OUT / "win64", "build_unicode.py")
