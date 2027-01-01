#!/usr/bin/env python3
"""Testa três módulos adicionais em uma ISO descartável, por mouse e teclado PS/2."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from check import CASES, OUT, QEMU, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot

MODULES = {
    "elf": ("GENESIS_ELF", "tests/linux/console.elf", "Linux", 73, "Genesis em C"),
    "exe": ("GENESIS_PE", "tests/windows/janela.exe", "Windows", 1, "Ola do Win64"),
    "apk": ("GENESIS_APK", "tests/android/deflate.apk", "SevenDroid", 54, "APK DEFLATE"),
}
RETURNS = {ext: f"DUPLO {ext} retorno={code} texto={text}"
           for ext, (_, _, _, code, text) in MODULES.items()}
DIALOG = "DIALOGO titulo=Janela Win64 texto=Ola do Win64"
RESOLUTION = (1024, 768)


def panel(send, path, dest, tag, background, previous=None):
    """Espera dois quadros iguais e descarta mudanças restritas ao ponteiro."""
    deadline = time.monotonic() + 6
    last = None
    while time.monotonic() < deadline:
        time.sleep(.14)
        frame = snapshot(send, path)
        require(frame.size == RESOLUTION, f"Resolução inesperada em {tag}")
        pixels = frame.tobytes()
        if (pixels == last and changed(frame, background) >= frame.width * frame.height // 70
                and (previous is None or changed(frame, previous) > 100)):
            frame.save(dest.with_stem(f"{dest.stem}-{tag}"))
            return pixels
        last = pixels
    raise RuntimeError(f"Não foi possível confirmar o painel {tag}")


def exercise(send, tty, record, screenshot, dest, desktop):
    del tty  # As ações desta prova são exclusivamente PS/2, sem entrada pela serial.
    start = record.stat().st_size
    boot = record.read_bytes()[:start].decode(errors="replace")
    for ext, (_, path, profile, _, _) in MODULES.items():
        size = (ROOT / path).stat().st_size
        marker = f"MODULO {profile} bytes={size} arquivo=teste.{ext}"
        require(marker in boot, f"Falta o módulo {marker}")
    require("DUPLO " not in boot and "DIALOGO " not in boot, "Abertura antes do clique")

    w, h = desktop.size
    background = desktop.tobytes()
    spacing = min(128, (h - 146) // 3)
    target_x = w - 84
    center_y = (h - 45) // 2
    try:
        move(send, "x", target_x - w // 2)
        for idx, ext in enumerate(MODULES):
            move(send, "y", spacing if idx else center_y - h // 2 - spacing)
            time.sleep(.2)
            coordinate = f"CLIQUE {target_x} {center_y + (idx - 1) * spacing}\n"
            single = record.stat().st_size
            click(send)
            first = expect(record, single, coordinate)
            require("DUPLO " not in first and "DIALOGO " not in first,
                    f"Um único clique abriu o arquivo {ext}")
            double = record.stat().st_size
            click(send)
            expect(record, double, coordinate)
            previous = None
            if ext == "exe":
                expect(record, double, DIALOG + "\n")
                previous = panel(send, screenshot, dest, "dialogo", background)
                before_enter = record.read_bytes()[single:].decode().replace("\r", "")
                require("PROCESSO suspenso pid=" in before_enter and "PROCESSO saida=" not in before_enter and "DUPLO " not in before_enter, "O EXE encerrou antes de confirmar")
                double = record.stat().st_size
                send_key(send, "ret")
            expect(record, double, RETURNS[ext] + "\n")
            if ext == "exe":
                after = record.read_bytes()[double:].decode().replace("\r","")
                require(0 <= after.find("PROCESSO resposta=1 pid=") < after.find("PROCESSO saida=1 pid="),
                        "O processo Win64 não retomou após a resposta")
            panel(send, screenshot, dest, ext, background, previous)
            mark = record.stat().st_size
            send_key(send, "esc")
            expect(record, mark, "PAINEL_FECHADO\n")
            time.sleep(.25)
    finally:
        transcript = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
        dest.with_stem(dest.stem + "-mouse").with_suffix(".log").write_text(
            transcript, encoding="utf-8")
    require(not any(m in transcript for m in ("REJEITADO", "PANIC", "ERRO")), transcript)
    lines = transcript.splitlines()
    require(sum(line.startswith("CLIQUE ") for line in lines) == 6, transcript)
    events = [s for s in lines if s.startswith(("DUPLO ", "DIALOGO ", "PAINEL_FECHADO"))]
    require(events == [RETURNS["elf"], "PAINEL_FECHADO", DIALOG, RETURNS["exe"],
                       "PAINEL_FECHADO", RETURNS["apk"], "PAINEL_FECHADO"], transcript)


def main():
    dest = OUT / "perfis"
    dest.mkdir(parents=True, exist_ok=True)
    results = []
    evidence = {}
    with tempfile.TemporaryDirectory(prefix="genesis-perfis-") as tmp:
        build = Path(tmp)
        env = dict(os.environ, GENESIS_OUT=str(build), CARGO_TARGET_DIR=str(build / "target"),
                   GENESIS_RESOLUTION="1024x768")
        samples = {}
        for key, path, *_ in MODULES.values():
            env[key] = str(ROOT / path)
            samples[path] = digest((ROOT / path).read_bytes())
        subprocess.run(["bash", "tools/image.sh"], cwd=ROOT, env=env, check=True)
        iso = build / "seven-genesis.iso"
        report = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                      cpu="qemu64", vcpus=1, acelerador="TCG", rede=False,
                      iso_temporaria_sha256=digest(iso.read_bytes()),
                      kernel_sha256=digest((build / "genesis.elf").read_bytes()),
                      amostras_sha256=samples, dialogo=DIALOG, esperado=RETURNS,
                      testes=results, evidencias_sha256=evidence)
        for case in CASES[:2]:
            info = run(iso, case, dest, [], "normal", resolution=RESOLUTION, script=exercise)
            info.update(duplos_cliques=3, dialogos_confirmados=1, retorno_apos_enter=True)
            results.append(info)
            for suffix in (".png", ".log", "-mouse.log", "-elf.png", "-dialogo.png",
                           "-exe.png", "-apk.png"):
                proof = dest / (info["caso"] + suffix)
                evidence[proof.name] = digest(proof.read_bytes())
        compare(results)
    summary = dest / "resultados.json"
    summary.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    hashes = {**evidence, summary.name: digest(summary.read_bytes())}
    (dest / "SHA256SUMS").write_text(
        "".join(f"{sha}  {name}\n" for name, sha in sorted(hashes.items())), encoding="utf-8")
    print("Dois boots, seis duplos cliques e dois diálogos confirmados no QEMU.")


if __name__ == "__main__":
    main()
