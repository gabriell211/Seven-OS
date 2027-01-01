#!/usr/bin/env python3
"""Observa a animação da marca do Seven Orbit pelo QMP, sem rede nem relógio simulado pelo teste."""
import argparse
import json
from pathlib import Path
import time

from PIL import ImageChops

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from orbit_checks import MODES, check_icon, tiles


def capture_cycle(send, record, path, offset, size):
    """A serial delimita o ciclo. Nenhum PNG é codificado enquanto a fita se move."""
    expect(record, offset, "PARTICULAS inicio\n")
    end = time.monotonic() + 25
    frames = []
    delay = .045
    while True:
        data = record.read_bytes()[offset:].replace(b"\r", b"")
        require(b"PANIC" not in data and time.monotonic() < end, "Animação não terminou")
        if b"PARTICULAS fim\n" in data:
            return frames
        pic = snapshot(send, path)
        require(pic.size == size, "Resolução inesperada durante a animação")
        if not frames or pic != frames[-1]:
            frames.append(pic)
        # Limita a memória usada pelo host mesmo quando a VM está lenta.
        if len(frames) == 48:
            frames = frames[::2]
            delay *= 2
        time.sleep(delay)


def inspect(frames, before, after, cx, cy, name, save):
    """Mede as duas extremidades do efeito e compara o restante da tela sem tolerância."""
    box = (cx - 205, cy - 70, cx + 206, cy + 71)
    base = after.crop(box)
    samples = []
    for frame in frames:
        if frame == before and not samples:  # A serial pode preceder o primeiro desenho.
            continue
        bounds = ImageChops.difference(frame, after).getbbox()
        if bounds is None:
            continue
        x0, y0, x1, y1 = bounds
        require(x0 >= box[0] and y0 >= box[1] and x1 <= box[2] and y1 <= box[3],
                f"{name} alterou pixels fora da marca em {bounds}")
        diff = ImageChops.difference(frame.crop(box), base).convert("L")
        # Exigir variação perceptível em várias amostras de cada lado.
        left = sum(diff.crop((0, 0, 105, 141)).histogram()[24:])
        right = sum(diff.crop((306, 0, 411, 141)).histogram()[24:])
        samples.append((min(left, right), left, right, frame))
    require(len(samples) >= 3, f"Poucos quadros em {name} ({len(samples)})")
    peak = max(range(1, len(samples) - 1), key=lambda i: samples[i][0])
    score, left, right, _ = samples[peak]
    require(score >= 10, f"Partículas não chegaram às duas extremidades em {name} ({left}, {right})")
    positions = [peak // 2, peak, (peak + len(samples)) // 2]
    hashes = []
    for label, n in zip(("ida", "trama", "volta"), positions, strict=True):
        hashes.append(save(f"{name}-{label}", samples[n][3]))
    require(len(set(hashes)) == 3, f"Faltam três fases distintas em {name}")
    return dict(quadros_observados=len(samples), pico=peak, limite_px=box,
                pixels_esquerda=left, pixels_direita=right)


def exercise(iso, mode, case, items):
    _, left, top, width, sidebar = MODES[mode]
    size = tuple(map(int, mode.split("x")))
    center = (size[0] // 2, size[1] // 2)
    cx, cy = left + width // 2, top + 175
    stage = case[0].lower()
    folder = OUT / ("orbit-movimento-" + mode) / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, cycles, clicks = {}, {}, []
    metrics = {}

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        pos = center

        def save(name, pic):
            pic.save(folder / (name + ".png"))
            shots[name] = digest(pic.tobytes())
            return shots[name]

        def stable(label, ready):
            previous = None
            end = time.monotonic() + 8
            while time.monotonic() < end:
                time.sleep(.11)
                frame = snapshot(send, path)
                if frame == previous and ready(frame):
                    return frame
                previous = frame
            raise RuntimeError(f"Quadro esperado ausente em {stage}/{label}")

        def point(x, y):
            nonlocal pos
            move(send, "x", x - pos[0])
            move(send, "y", y - pos[1])
            pos = (x, y)

        def hit(x, y):
            point(x, y)
            time.sleep(.16)
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f"CLIQUE {x} {y}\n")
            clicks.append(pos)
            return offset

        def restore(label):
            # Ctrl+L oculta a seta. Esc cancela a edição sem fechar a janela.
            point(*center)
            send_key(send, "ctrl", "l")
            toolbar = (left + 125, top + 46, left + width - 288, top + 86)
            base = home.crop(toolbar).tobytes()
            stable("endereço", lambda p: changed(p.crop(toolbar), base) > 100)
            send_key(send, "esc")
            save(label, stable(label, lambda p: p == home))

        try:
            send_key(send, "f9")
            expect(record, start, "JANELA Seven Orbit\n")
            frames = capture_cycle(send, record, path, start, size)
            home = stable("marca", lambda p: p != desktop)
            save("inicio", home)
            metrics["icone"] = check_icon(home, items, "Seven Orbit", 0, 140, cx - 70, cy - 70)
            cycles["abertura"] = inspect(frames, desktop, home, cx, cy, "abertura", save)
            del frames

            point(cx, cy)
            cursor = stable("ponteiro", lambda p: p != home)
            frames = capture_cycle(send, record, path, hit(cx, cy), size)
            replay = stable("repetição", lambda p: p == cursor)
            cycles["clique"] = inspect(frames, cursor, replay, cx, cy, "clique", save)
            del frames
            restore("retorno")

            hit(left + width - 86, top + 566 - 38)
            initial = home.tobytes()
            save("personalizar", stable("personalizar", lambda p: changed(p, initial) > 20_000))
            mark = hit(cx, top + 242)
            expect(record, mark, "PARTICULAS reduzidas\n")
            point(cx, cy)
            stable("redução", lambda p: p == cursor)
            mark = hit(cx, cy)
            for _ in range(12):
                time.sleep(.08)
                require(snapshot(send, path) == cursor, "A marca se moveu com movimento reduzido")
            require(b"PARTICULAS inicio" not in record.read_bytes()[mark:], "Reprodução indevida")
            restore("reduzido")
            send_key(send, "esc")
            expect(record, start, "FECHAR Seven Orbit\n")
            save("fim", stable("mesa", lambda p: p == desktop))
        finally:
            log = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        events = [line for line in log.splitlines() if line.startswith("PARTICULAS ")]
        require(events == ["PARTICULAS inicio", "PARTICULAS fim"] * 2 + ["PARTICULAS reduzidas"], log)
        require(log.count("CLIQUE ") == 4 and "PANIC" not in log and "ERRO" not in log
                and "INTERNET " not in log and "NAVEGADOR origem=externo" not in log, log)

    row = run(iso, case, folder, [], "normal", resolution=size, script=script,
              network=None, rtc="2026-12-30T21:48:00")
    require(shots["fim"] == row["pixels_rgb_sha256"], "A mesa não foi restaurada")
    row.update(ensaio=stage, capturas=shots, ciclos=cycles, cliques_xy=clicks,
               centro_px=[cx, cy], movimento_reduzido=True, **metrics)
    return row


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--resolution", choices=MODES, default="1024x768")
    cli.add_argument("--iso", type=Path, help="ISO já montada para a resolução informada")
    args = cli.parse_args()
    iso = (args.iso or MODES[args.resolution][0]).resolve()
    require(iso.is_file(), f"ISO ausente para {args.resolution} em {iso}")
    atlas = (ROOT / "assets/orbit.bin").read_bytes()
    items = tiles(atlas)
    tests = [exercise(iso, args.resolution, case, items) for case in CASES[:2]]
    compare(tests)
    # A amostragem via QMP não é sincronizada ao relógio de cada VM.
    for name in ("inicio", "retorno", "reduzido", "fim"):
        require(tests[0]["capturas"][name] == tests[1]["capturas"][name],
                f"Telas diferentes em BIOS e UEFI para {args.resolution}/{name}")
    report = dict(iso_sha256=digest(iso.read_bytes()), atlas_sha256=digest(atlas),
                  resolucao=args.resolution, rede=False, testes=tests)
    dest = OUT / ("orbit-movimento-" + args.resolution)
    (dest / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print(f"Partículas do Seven Orbit em {args.resolution}. Abertura, repetição e redução verificadas em BIOS e UEFI.")


if __name__ == "__main__":
    main()
