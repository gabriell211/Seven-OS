#!/usr/bin/env python3
"""Testa o painel de espaços, a troca de janelas e o atalho de mesa pelo PS/2.

Marcadores esperados na UART além dos de boot de check.run:
CLIQUE X Y, JANELA Calculadora, ESPACOS aberto=true/false,
ESPACO ativo=N total=M e MESA oculta=true/false.
"""

from concurrent.futures import ThreadPoolExecutor
import json
import struct

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "espacos"
MODE = (1024, 768)
PANEL = (27, 163, 331, 601)
OPEN = "ESPACOS aberto=true"
CLOSED = "ESPACOS aberto=false"


def references():
    """Localiza as partes opacas de cada desenho sem presumir a cor do fundo."""
    atlas = (ROOT / "assets/icones.bin").read_bytes()
    magic, count = struct.unpack_from("<4sI", atlas)
    require(magic == b"GSI1", "Tabela de ícones inválida")
    icons = {}
    for n in range(count):
        icon, w, h, _, offset = struct.unpack_from("<4BI", atlas, 8 + n * 8)
        if not (6 <= icon <= 8 or icon==20 or (icon < 6 and w == 20)):
            continue
        pixels = atlas[offset:offset + 4 * w * h]
        opaque = [(i % w, i // w, (r, g, b))
                  for i, (r, g, b, a) in enumerate(struct.iter_unpack("4B", pixels)) if a == 255]
        # Uma faixa multicolorida de seis pixels reduz a busca por candidatos.
        candidates = [(x, y, pixels[pos:pos + 24]) for x, y, _ in opaque
                      if x + 6 <= w for pos in [4 * (y * w + x)]
                      if pixels[pos + 3:pos + 24:4] == b"\xff" * 6]
        dx, dy, row = max(candidates, key=lambda item: len(set(item[2])))
        signature = bytes(v for i, v in enumerate(row) if i % 4 != 3)
        icons.setdefault(icon, []).append((w, h, dx, dy, signature, opaque))
    return icons


def locate(frame, refs):
    """Confere todos os pixels opacos da imagem candidata no quadro do QEMU."""
    pixels = frame.tobytes()
    for w, h, dx, dy, signature, opaque in refs:
        pos = pixels.find(signature)
        while pos >= 0:
            y, x = divmod(pos // 3, frame.width)
            x, y = x - dx, y - dy
            if (pos % 3 == 0 and 0 <= x <= frame.width - w and 48 <= y <= 640
                    and all(frame.getpixel((x + i, y + j)) == rgb for i, j, rgb in opaque)):
                return x, y, w, h
            pos = pixels.find(signature, pos + 1)
    return None


def exercise(case, refs):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    captures = {}
    docs = {}

    def script(send, tty, record, path, png, desktop):
        del tty, png  # check.run já registra a captura inicial de cada firmware.
        start = record.stat().st_size
        x, y = MODE[0] // 2, MODE[1] // 2

        def key(code, marker=None):
            mark = record.stat().st_size
            send_key(send, code)
            if marker:
                expect(record, mark, marker + "\n")

        def hit(u, v, marker):
            nonlocal x, y
            move(send, "x", u - x)
            move(send, "y", v - y)
            x, y = u, v
            mark = record.stat().st_size
            click(send)
            expect(record, mark, f"CLIQUE {u} {v}\n")
            expect(record, mark, marker + "\n")

        def shot(label, ready=lambda frame: True):
            pic = steady(send, path, ready, label)
            pic.save(folder / f"{label}.png")
            captures[label] = digest(pic.tobytes())
            return pic

        def panel(label, base):
            ref = base.crop(PANEL).tobytes()
            pic = shot(label, lambda frame: changed(frame.crop(PANEL), ref) > 50_000)
            for i in (6, 7, 8):
                require(locate(pic, refs[i]) is None, f"Documento ainda visível em {label}")
            return pic

        def empty(label):
            pic = shot(label)
            for i in range(6):
                require(locate(pic, refs[i]) is None, f"Janela indevida em {label}")
            return pic

        def restore(label, expected):
            raw = expected.tobytes()
            return shot(label, lambda pic: pic.tobytes() == raw)

        try:
            for i, ext in enumerate(("elf", "exe", "apk"), 6):
                location = locate(desktop, refs[i])
                require(location and location[0] > MODE[0] // 2, f"Sem {ext} à direita")
                docs[ext] = location
            require(len(set(docs.values())) == 3, "Documentos sobrepostos")

            hit(80, 24, OPEN)
            panel("espacos", desktop)
            key("esc", CLOSED)
            restore("apos-esc", desktop)

            key("f5", "JANELA Calculadora")
            zero = shot("calculadora", lambda pic: locate(pic, refs[4]) is not None)
            key("4")
            key("2")
            calc = shot("calculadora-42", lambda pic: changed(pic, zero.tobytes()) > 10)
            key("f7", OPEN)
            overview = panel("espacos-com-calculo", calc)
            require(locate(overview, refs[4]) is None, "Calculadora sobre os espaços")
            hit(176, 402, "ESPACO ativo=2 total=3")
            dev = shot("desenvolvimento", lambda pic: locate(pic, refs[2]) is not None)
            require(locate(dev, refs[4]) is None, "Calculadora vazou para Desenvolvimento")

            key("f7", OPEN)
            key("1", "ESPACO ativo=1 total=3")
            restore("pessoal-restaurado", calc)
            key("f8", "MESA oculta=true")
            hidden = shot("mostrar-mesa", lambda pic: changed(pic, calc.tobytes()) > 45_000)
            require(locate(hidden, refs[4]) is None, "F8 manteve a janela aberta na tela")
            key("f8", "MESA oculta=false")
            restore("janelas-restauradas", calc)

            key("f7", OPEN)
            hit(176, 530, "ESPACO ativo=3 total=3")
            games = empty("jogos")
            key("f7", OPEN)
            panel("antes-de-criar", games)
            hit(297, 188, "ESPACO ativo=4 total=4")
            fourth = empty("novo-espaco")
            key("f7", OPEN)
            panel("quatro-espacos", fourth)
            key("1", "ESPACO ativo=1 total=4")
            back = shot("volta-ao-pessoal", lambda pic: locate(pic, refs[4]) is not None)
            # A quantidade de espaços no topo pode ter mudado.
            region = (510, 125, 875, 620)
            require(back.crop(region).tobytes() == calc.crop(region).tobytes(),
                    "A criação do quarto espaço alterou o cálculo")
        finally:
            log = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        require(not any(item in log for item in ("DUPLO ", "PANIC", "ERRO", "REJEITADO")), log)
        require(log.count("CLIQUE ") == 4 and log.count(OPEN) == 6, log)

    result = run(ISO, case, folder, [], "normal", resolution=MODE, script=script)
    result.update(ensaio=case[0].lower(), capturas=captures, documentos=docs, duplos_cliques=0,
                  espacos_iniciais=3, espacos_finais=4, restauracoes_exatas=3)
    return result


def main():
    refs = references()
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(exercise, CASES[:2], (refs, refs)))
    compare(results)
    for name, sha in results[0]["capturas"].items():
        require(results[1]["capturas"][name] == sha, f"Pixels BIOS e UEFI diferentes em {name}")
    report = dict(iso_sha256=digest(ISO.read_bytes()), testes=results)
    (DEST / "resultados.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Espaços verificados em BIOS e UEFI. Troca, criação, F8 e restauração do cálculo.")


if __name__ == "__main__":
    main()
