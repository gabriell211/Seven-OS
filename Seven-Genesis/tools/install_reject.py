#!/usr/bin/env python3
"""Confere a recusa de mídias incompletas e o retorno ao menu de instalação."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, event, expect, move, send_key
from desktop_checks import settle
from personal_disk import create

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "instalacao-negativa"
CONFIG = "/limine.conf"
MODULE = "/Seven/Instalacao/instalar.bin"


def xorriso(*args):
    proc = subprocess.run(["xorriso", "-abort_on", "FAILURE", *args],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    require(proc.returncode == 0, proc.stdout.decode(errors="replace"))


def extract(iso, source, path):
    xorriso("-osirrox", "on", "-indev", iso, "-extract", source, path)
    return path.read_bytes()


def variants(tmp):
    conf = extract(ISO, CONFIG, tmp / "limine.conf")
    image = extract(ISO, MODULE, tmp / "instalar.bin")
    require(image.startswith((b"GENESIS-IMAGE-V2", b"GENESIS-IMAGE-V3", b"GENESIS-IMAGE-V4", b"GENESIS-IMAGE-V5")) and len(image) > 512 + 2048, "Módulo de instalação ausente")
    modules = [s for s in conf.splitlines(keepends=True) if s.strip().startswith(b"module_path:")]
    require(len(modules) == 4 and modules[-1].strip() == f"module_path: boot():{MODULE}".encode(),
            "A imagem deve encerrar a sequência de quatro módulos da ISO")
    line = modules[-1]
    for label in ("ausente", "truncado", "corrompido", "duplicado"):
        image_copy, conf_copy = image, conf
        if label == "ausente":
            conf_copy = conf.replace(line, b"")
            image_copy = None
        elif label == "duplicado":
            conf_copy = conf.rstrip(b"\n") + b"\n" + line
        elif label == "truncado":
            image_copy = image[:-1]
        else:
            # O último byte pertence aos dados. Preservar tamanho, mapa e cabeçalho.
            image_copy = image[:-1] + bytes([image[-1] ^ 1])

        root = tmp / label
        root.mkdir()
        iso = root / "ensaio.iso"
        args = ["-indev", ISO, "-outdev", iso, "-overwrite", "on"]
        if conf_copy != conf:
            (root / "limine.conf").write_bytes(conf_copy)
            args.extend(["-map", root / "limine.conf", CONFIG])
        if image_copy is None:
            args.extend(["-rm", MODULE, "--"])
        elif image_copy != image:
            (root / "instalar.bin").write_bytes(image_copy)
            args.extend(["-map", root / "instalar.bin", MODULE])
        xorriso(*args, "-boot_image", "any", "replay", "-commit", "-end")
        require(extract(iso, CONFIG, root / "config.lida") == conf_copy, label)
        if image_copy is not None:
            require(extract(iso, MODULE, root / "imagem.lida") == image_copy, label)
        yield label, iso


def exercise(label, iso, case, output, lab):
    folder = output / label / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    disk = iso.parent / (case[0] + ".raw")
    create(disk, install=True)
    before = digest(disk.read_bytes())
    counters = {}
    shots = []

    def stats(send):
        drives = [row["stats"] for row in send("query-blockstats") if row.get("device") == "personal"]
        require(len(drives) == 1 and drives[0]["rd_bytes"] > 0, "Destino não lido pela VM")
        return {key: drives[0][key] for key in ("rd_bytes", "wr_bytes", "wr_operations",
                                               "wr_highest_offset", "failed_wr_operations",
                                               "invalid_wr_operations", "unmap_operations")}

    def interact(send, tty, record, path, png, frame):
        expect(record, 0, "MIDIA instalador=false")
        expect(record, 0, "INSTALADOR Refused" if lab else "INSTALADOR Menu")
        # O QMP pode contar uma regravação idêntica do primeiro bloco no boot.
        # Medir desde a primeira tela e comparar o SHA do disco desde antes da VM.
        initial = stats(send)
        require(initial["wr_operations"] <= 1 and initial["wr_bytes"] == initial["wr_highest_offset"]
                and initial["wr_bytes"] <= 4096 and not initial["unmap_operations"]
                and not initial["failed_wr_operations"] and not initial["invalid_wr_operations"],
                initial)
        counters["primeira_tela"] = initial
        x, y = frame.width // 2, frame.height // 2

        def hit(u, v):
            nonlocal x, y
            move(send, "x", u - x)
            move(send, "y", v - y)
            x, y = u, v
            start = record.stat().st_size
            if lab:
                click(send)
                expect(record, start, f"CLIQUE {u} {v}")
            else:
                event(send, "btn", button="left", down=True)
                try:
                    expect(record, start, f"CLIQUE {u} {v}")
                finally:
                    event(send, "btn", button="left", down=False)
            return start

        def shot(name):
            shots.append(name + ".png")
            return settle(send, path, folder / shots[-1])

        if lab:
            hit(276, 444)
            expect(record, hit(682, 510), "INSTALADOR fechado")
            phases = ["Refused", "fechado"]
        else:
            expect(record, 0, "instalado=false laboratorio=false")
            original = frame.tobytes()
            expect(record, hit(512, 558), "INSTALADOR Unavailable")
            require(changed(shot("recusa"), original) > 10000, "Faltou o aviso sobre a mídia")
            # A confirmação e a ação da instalação normal devem ser inócuas.
            hit(276, 444)
            expect(record, hit(682, 510), "INSTALADOR Menu")
            send_key(send, "esc")
            require(shot("voltar").tobytes() == original, "Voltar não restaurou o menu")
            offset = hit(512, 626)
            expect(record, offset, "INSTALADOR Recovery")
            expect(record, offset, "RECUPERACAO midia=false destino=true sistema=false")
            require(changed(shot("diagnostico"), original) > 10000, "Faltou o diagnóstico")
            offset = record.stat().st_size
            send_key(send, "esc")
            expect(record, offset, "INSTALADOR Menu")
            for key in ("esc", "f3", "f8", "ret"):
                send_key(send, key)
            tty.sendall(b"\x1b\nhelp\n")
            require(shot("atalhos").tobytes() == original, "Atalho saiu do menu")
            phases = ["Menu", "Unavailable", "Menu", "Recovery", "Menu"]
        send("stop")
        trace = record.read_bytes().decode(errors="replace").replace("\r", "")
        trace = trace[trace.index("Seven Genesis\n"):]
        (folder / "interacao.log").write_text(trace, encoding="utf-8")
        require([s for s in trace.splitlines() if s.startswith("INSTALADOR ")
                 and s not in ("INSTALADOR abertura=inicio", "INSTALADOR abertura=pronta")] ==
                ["INSTALADOR " + p for p in phases], trace)
        require("PANIC" not in trace and "TERMINAL_READY" not in trace, trace)
        if not lab:
            for marker in ("RELOGIO ", "JANELA ", "DUPLO ", "TERMINAL_", "PERFIL salvo", "ERRO"):
                require(marker not in trace, trace)
        counters["fim"] = stats(send)
        require(all(counters["fim"][k] == value for k, value in counters["primeira_tela"].items()
                    if k != "rd_bytes"), counters)

    row = run(iso, case, folder, [], "extra" if lab else "setup", personal=disk,
              attached=True, script=interact)
    after = digest(disk.read_bytes())
    require(after == before, "A recusa alterou o disco de destino")
    row.update(falha=label, disco_antes_sha256=before, disco_depois_sha256=after,
               qmp=counters, iso_teste_sha256=digest(iso.read_bytes()))
    names = [row["caso"] + ext for ext in (".log", ".png")] + ["interacao.log"] + shots
    row["arquivos_sha256"] = {str((folder / name).relative_to(output)): digest((folder / name).read_bytes())
                              for name in names}
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--laboratorio", action="store_true",
                        help="testar o perfil de regressão com sessão de diagnóstico")
    parser.add_argument("--output", type=Path, default=DEST)
    args = parser.parse_args()
    output = args.output.resolve()
    results = []
    original = digest(ISO.read_bytes())
    with TemporaryDirectory(prefix="genesis-recusa-") as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        for label, iso in variants(Path(tmp)):
            jobs = [pool.submit(exercise, label, iso, case, output, args.laboratorio)
                    for case in CASES[:2]]
            pair = [job.result() for job in jobs]
            compare(pair)
            results.extend(pair)
    require(digest(ISO.read_bytes()) == original, "A ISO original mudou durante o ensaio")
    data = dict(iso_sha256=original, rede=False, laboratorio=args.laboratorio, testes=results)
    report = output / "resultados.json"
    report.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    files = {name: sha for result in results for name, sha in result["arquivos_sha256"].items()}
    files[report.name] = digest(report.read_bytes())
    (output / "SHA256SUMS").write_text("".join(f"{sha}  {name}\n" for name, sha in sorted(files.items())),
                                    encoding="utf-8")
    print(f"{len(results)} recusas em BIOS e UEFI com o disco intacto após o teste.")


if __name__ == "__main__":
    main()
