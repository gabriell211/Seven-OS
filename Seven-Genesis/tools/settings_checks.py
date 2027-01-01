#!/usr/bin/env python3
"""Valida Configurações por PS/2 em duas ISOs temporárias do mesmo kernel."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import shutil
from pathlib import Path
import subprocess
import tempfile
import time

from PIL import Image

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot

DEST = OUT / "configuracoes"
FULL = (1280, 720)
COMPACT = (800, 600)
OPEN = "JANELA Ajustes"
CLOSE = "FECHAR Ajustes"
HOME = "CONFIG pagina=0"
STYLE = "CONFIG pagina=4"
SYSTEM = "CONFIG pagina=1"
SAVED = "ESTILO espaco=1 todos=true fundo=1 cor=1 tema=1 vidro=60 superior=false"


def exercise(iso, size, case):
    large = size == FULL
    name = ("" if large else "800x600-") + case[0].lower()
    folder = DEST / name
    folder.mkdir(parents=True, exist_ok=True)
    captures = {}
    clicks = []

    def interact(send, tty, record, path, png, desktop):
        del tty, png  # check.run registra a mesa inicial. Nenhum comando usa a serial.
        start = record.stat().st_size
        x, y = size[0] // 2, size[1] // 2
        background = desktop.tobytes()
        area = size[0] * size[1]

        def key(code, marker=None):
            offset = record.stat().st_size
            send_key(send, code)
            if marker:
                expect(record, offset, marker + "\n")

        def hit(u, v, marker=None):
            nonlocal x, y
            move(send, "x", u - x)
            move(send, "y", v - y)
            x, y = u, v
            time.sleep(.12)  # deixar a fila PS/2 esvaziar sob TCG
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f"CLIQUE {x} {y}\n")
            if marker:
                expect(record, offset, marker + "\n")
            clicks.append((x, y))

        def shot(label, ready):
            previous = None
            timeout = time.monotonic() + 8
            while time.monotonic() < timeout:
                time.sleep(.14)
                frame = snapshot(send, path)
                require(frame.size == size, f"Resolução divergente em {name}/{label}")
                raw = frame.tobytes()
                if previous == raw and ready(frame):
                    captures[label] = digest(raw)
                    frame.save(folder / (label + ".png"))
                    return raw
                previous = raw
            raise RuntimeError(f"Quadro esperado ausente em {name}/{label}")

        def restore(label, reference):
            shot(label, lambda frame: frame.tobytes() == reference)

        try:
            key("f6", OPEN)
            overview = shot("visao-geral", lambda frame: changed(frame, background) > area // 4)
            key("4", STYLE)
            appearance = shot("aparencia", lambda frame: changed(frame, overview) > area // 40)
            key("0", HOME)
            restore("retorno-visao-geral", overview)
            current = background
            if large:
                # A janela ocupa (155, 58, 970, 568). A coluna de navegação
                # termina em x=420. A comparação à direita exclui o ponteiro.
                body = (420, 58, 1125, 626)
                home_body = Image.frombytes("RGB", size, overview).crop(body)
                style_body = Image.frombytes("RGB", size, appearance).crop(body)

                hit(300, 415, STYLE)
                shot("aparencia-clique", lambda frame: frame.crop(body) == style_body)
                hit(300, 270, HOME)
                shot("visao-geral-clique", lambda frame: frame.crop(body) == home_body)
                # Brilho do compositor, medido também fora da janela. O nível de
                # som reflete o valor inicial real do perfil na VM equipada.
                reference = Image.frombytes("RGB", size, overview).getpixel((640, 38))
                hit(668, 510, "BRILHO 75")
                key("0", HOME)
                shot("brilho-75", lambda frame: frame.getpixel((640, 38)) ==
                     tuple(channel * 75 // 100 for channel in reference))
                hit(738, 510, "BRILHO 100")
                key("0", HOME)
                restore("brilho-restaurado", overview)
                hit(300, 415, STYLE)
                hit(703, 425)  # Segundo papel de parede
                hit(895, 284)  # Violeta
                hit(878, 201)  # Claro
                hit(453, 598)  # Todos os espaços
                draft = shot("antes-de-salvar", lambda frame: changed(frame, appearance) > 500)
                hit(1010, 599, SAVED)
                saved = shot("alteracoes-salvas", lambda frame: changed(frame, draft) > area // 4)
                key("esc", CLOSE)
                current = shot("mesa-personalizada", lambda frame:
                               changed(frame, background) > area // 2 and
                               changed(frame, saved) > area // 4)
                key("f6", OPEN)
                key("4", STYLE)
                shot("aparencia-reaberta", lambda frame: changed(frame, current) > area // 4)
                key("esc", CLOSE)
                restore("mesa-restaurada", current)
            else:
                key("esc", CLOSE)
                restore("mesa-restaurada", current)

            key("f6", OPEN)
            send_key(send, "alt_r", "q")  # Barra no ABNT2
            for code in "sistema":
                key(code)
            key("ret", SYSTEM)
            shot("sistema", lambda frame: changed(frame, current) > area // 4)
            key("esc", CLOSE)
            restore("apos-busca", current)
        finally:
            log = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        require(not any(bad in log for bad in ("PANIC", "ERRO", "DUPLO ", "REJEITADO")), log)
        require([s for s in log.splitlines() if s.startswith("CLIQUE ")] ==
                [f"CLIQUE {u} {v}" for u, v in clicks], log)
        require([s for s in log.splitlines() if s.startswith("ESTILO ")] ==
                ([SAVED] if large else []), log)

    # O relógio de teste avança a partir da hora da referência visual.
    # Em 800x600 a VM inicia sem placa para também testar a indicação de saída ausente.
    result = run(iso, case, folder, [], "normal", resolution=size, script=interact,
                 audio=folder / "saida.wav" if large else None,
                 rtc="2026-12-30T21:48:00" if large else "2026-12-30T10:07:00")
    result.update(ensaio=name, capturas=captures, cliques_xy=clicks, busca="sistema",
                  restauracao_exata=True)
    return result


def verify(size, kernel):
    mode = f"{size[0]}x{size[1]}"
    with tempfile.TemporaryDirectory(prefix="genesis-config-") as tmp:
        build = Path(tmp)
        env = dict(os.environ, GENESIS_OUT=tmp, GENESIS_RESOLUTION=mode)
        subprocess.run(["bash", "tools/image.sh"], cwd=ROOT, env=env, check=True)
        actual = digest((build / "genesis.elf").read_bytes())
        require(actual == kernel, f"Kernel de {mode} diferente do kernel de referência")
        iso = build / "seven-genesis.iso"
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda case: exercise(iso, size, case), CASES[:2]))
        compare(results)
        # A seção Sistema identifica o firmware de cada máquina.
        left,right=(dict(r['capturas']) for r in results)
        require(left.pop('sistema')!=right.pop('sistema'), 'Informação do firmware ausente')
        require(left == right,
                f"Capturas de Configurações diferentes entre BIOS e UEFI em {mode}")
        if size == FULL:
            shutil.copyfile(iso, DEST / "painel-1280x720.iso")
        return dict(resolucao=mode, kernel_sha256=actual, iso_sha256=digest(iso.read_bytes()),
                    testes=results)


def main():
    kernel = digest((OUT / "genesis.elf").read_bytes())
    report = dict(kernel_sha256=kernel, modos=[verify(size, kernel) for size in (FULL, COMPACT)])
    (DEST / "resultados.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("Configurações verificadas em 1280×720 e 800×600 com BIOS e UEFI.")


if __name__ == "__main__":
    main()
