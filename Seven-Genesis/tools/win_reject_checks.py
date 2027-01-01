#!/usr/bin/env python3
"""A extensão .exe nunca deve conceder acesso ao perfil Native."""
import json
from pathlib import Path
import subprocess
import tempfile

from check import OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady
from win_checks import MESSAGE, UNITS, verify_text

DEST = OUT / "win64-recusas"
ISO = OUT / "seven-genesis.iso"
FILES = {
    "TESTE.ELF": ROOT / "tests/linux/saida.elf",
    "EDU.EXE": ROOT / "drivers/windows/SevenEdu.sys",
    "TESTE.APK": ROOT / "tests/android/saida.apk",
    "VIDEO.EXE": ROOT / "drivers/windows/SevenVideo.sys",
    "CONSOLE.EXE": ROOT / "tests/windows/console.exe",
}


def actions(folder):
    def exercise(send, tty, serial, path, png, frame):
        start = serial.stat().st_size
        boot = serial.read_bytes()[:start].decode(errors="replace")
        for name, source in FILES.items():
            require(f"arquivo={name}" in boot and source.is_file(), boot)
        move(send, "x", 940 - frame.width // 2)
        move(send, "y", 361 - frame.height // 2)
        try:
            for i, label in enumerate(("edu", "video", "console")):
                if i:
                    mark = serial.stat().st_size
                    send_key(send, "spc")
                    expect(serial, mark, f"PAGINA {i+1}/3\n")
                    old = frame.tobytes()
                    frame = steady(send, path, lambda pic: changed(pic, old) > 100, "nova página")
                mark = serial.stat().st_size
                click(send)
                first = expect(serial, mark, "CLIQUE 940 361\n")
                require("DUPLO " not in first, first)
                click(send)
                text = (f"DUPLO exe retorno={UNITS} texto={MESSAGE}" if i == 2
                        else "DUPLO exe REJEITADO cabecalho PE32+ invalido")
                trace = expect(serial, mark, text + "\n")
                require(trace.count("USUARIO ") == int(i == 2) and "NATIVE " not in trace, trace)
                base = frame.tobytes()
                result = steady(send, path, lambda pic: changed(pic, base) > 11000, label)
                if i == 2:
                    verify_text(result, MESSAGE)
                result.save(folder / (label + ".png"))
                mark = serial.stat().st_size
                send_key(send, "esc")
                expect(serial, mark, "PAINEL_FECHADO\n")
                steady(send, path, lambda pic: pic.tobytes() == base, "retorno")
        finally:
            trace = serial.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(trace, encoding="utf-8")
        require(trace.count("DUPLO exe REJEITADO") == 2 and trace.count("USUARIO exe cpl=3") == 1
                and trace.count("PAINEL_FECHADO") == 3 and "NATIVE " not in trace
                and "PANIC" not in trace, trace)
    return exercise


def main():
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        disk = Path(tmp) / "provas.img"
        subprocess.run(["mformat", "-C", "-i", disk, "-T", "32768", "-H", "0", "-v", "GENESIS",
                        "::"], check=True)
        for name, source in FILES.items():
            subprocess.run(["mcopy", "-i", disk, source, "::" + name], check=True)
        before = digest(disk.read_bytes())
        for fw in ("BIOS", "UEFI"):
            folder = DEST / fw.lower()
            folder.mkdir(parents=True, exist_ok=True)
            row = run(ISO, (fw, "pc", "virtio-vga", False, 256), folder, [], "normal",
                      disk, script=actions(folder))
            require(digest(disk.read_bytes()) == before, "Disco alterado")
            results.append(dict(row, duplos_cliques=3, recusas=2, execucoes_exe=1))
    compare(results)
    data = dict(iso_sha256=digest(ISO.read_bytes()), rede=False, testes=results,
                amostras_sha256={name: digest(source.read_bytes()) for name, source in FILES.items()})
    (DEST / "resultados.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n",
                                          encoding="utf-8")
    print("Quatro recusas de Native na abertura de EXE e dois retornos ao aplicativo válido.")


if __name__ == "__main__":
    main()
