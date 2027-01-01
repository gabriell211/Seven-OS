#!/usr/bin/env python3
"""Valida os oito ícones do Dock por mouse e teclado PS/2 no QEMU."""
from concurrent.futures import ThreadPoolExecutor
import json
import struct
import time

from PIL import ImageChops

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "icones"
MODE = (1024, 768)
APPS = ("Busca", "Arquivos", "Terminal", "Notas", "Calculadora", "Ajustes",
        "Seven Orbit", "Lixeira")
KEYS = (1, 2, 3, 4, 5, 6, 9, 10)
IDS = (0, 1, 2, 3, 4, 5, 34, 35)
# Centros de App::tile na ordem dos atalhos, incluindo a Lixeira após o divisor.
XS = [MODE[0] // 2 + dx for dx in (-52, -168, 64, 6, 122, 180, -110, 258)]
Y = MODE[1] - 63 + 19
WINDOW = (0, 35, MODE[0], MODE[1] - 138)
FONT = (ROOT / "assets/letras.bin").read_bytes()


def steady(send, path, ready, label):
    """A serial pode indicar uma ação antes de a GPU transferir o quadro."""
    previous = None
    deadline = time.monotonic() + 7
    while time.monotonic() < deadline:
        time.sleep(.09)
        pic = snapshot(send, path)
        require(pic.size == MODE, f"Resolução inesperada em {label}")
        raw = pic.tobytes()
        if previous == raw and ready(pic):
            return pic
        previous = raw
    raise RuntimeError(f"Quadro esperado não apareceu em {label}")


def tooltip(name, x, initial, hot):
    # O texto precisa corresponder aos glifos de 13 px em negrito. O teste
    # compara a máscara com a tinta observada, independentemente do tema.
    glyphs = [struct.unpack_from("<IbbBBB", FONT, 9 * (224 + ord(c) - 32)) for c in name]
    width = sum(g[-1] for g in glyphs)
    top = MODE[1] - 72 - 39
    band = (x - 85, top - 3, x + 85, top + 31)
    box = ImageChops.difference(hot.crop(band), initial.crop(band)).getbbox()
    require(box is not None, f"Sem rótulo para {name}")
    left, up, right, down = box
    require((right-left, down-up) == (width+20, 28)
            and left + (right-left)//2 == 85 and up == 3,
            f"Rótulo desalinhado ou cortado em {name}: {box}")
    background = hot.getpixel((x, top+2))
    observed = []
    pen = x - width//2
    for offset, dx, dy, w, h, advance in glyphs:
        base = 224 * 6 * 9 + offset
        for j in range(h):
            for i in range(w):
                alpha = FONT[base + j*w + i]
                rgb = hot.getpixel((pen + dx + i, top + 5 + dy + j))
                delta = max(abs(a-b) for a, b in zip(rgb, background))
                observed.append((alpha, delta))
        pen += advance
    contrast = max(d for _, d in observed)
    require(contrast > 100, f"Rótulo ilegível em {name}")
    mismatches = sum((a >= 128) != (d * 2 >= contrast) for a, d in observed)
    require(mismatches <= len(observed) // 50, f"Texto divergente em {name}")
    return dict(largura=right-left, altura=down-up, contraste_rgb=contrast,
                pixels_comparados=len(observed), divergencias=mismatches)


def verify_atlas(initial, atlas, cy=Y, previous_y=None):
    """Compara os oito desenhos ao atlas, respeitando a cobertura de cada pixel."""
    magic, count = struct.unpack_from("<4sI", atlas)
    require(magic == b"GSI1", "Cabeçalho inválido na tabela de ícones")
    coverage = {}
    hashes = set()
    for n in range(count):
        index, w, h, _, offset = struct.unpack_from("<4BI", atlas, 8+n*8)
        if index not in IDS or w != 38:
            continue
        app = IDS.index(index)
        name, x = APPS[app], XS[app]
        require(h == w and name not in coverage, f"Dimensões ou entrada ambígua em {name}")
        data = atlas[offset:offset+w*h*4]
        require(len(data) == w*h*4, "Tabela de ícones truncada")
        hashes.add(digest(data))
        opaque = []
        translucent = remaining = 0
        for i, (r, g, b, alpha) in enumerate(struct.iter_unpack("4B", data)):
            if not alpha:
                continue
            dx, dy = i % w - 19, i // w - 19
            coord = x + dx, cy + dy
            rgb = (r, g, b)
            actual = initial.getpixel(coord)
            if alpha == 255:
                require(actual == rgb, f"Desenho de {name} divergente em {coord}")
                opaque.append((dx, dy, rgb))
                if previous_y is not None and initial.getpixel((x + dx, previous_y + dy)) == rgb:
                    remaining += 1
            else:
                # Canvas::mix tem fator de 0 a 256. Os extremos do fundo
                # (0 e 255) delimitam exatamente cada canal possível na tela.
                a = alpha + (alpha >> 7)
                require(all((src*a >> 8) <= dst <= ((src*a + 255*(256-a)) >> 8)
                            for src, dst in zip(rgb, actual)), f"Alfa de {name} divergente em {coord}")
                translucent += 1
        require(len(opaque) > w*h//(5 if name == "Lixeira" else 2),
                f"Área opaca insuficiente em {name}")
        require(remaining < len(opaque)//10, f"{name} permaneceu na posição anterior")
        coverage[name] = opaque, translucent
    require(len(hashes) == len(APPS), "Os oito ícones devem ser distintos e estar presentes")
    return coverage


def hover(name, x, initial, hot, opaque):
    # A metade esquerda do desenho exclui o ponteiro, que começa no centro.
    ref = [(x + dx, Y + dy, rgb) for dx, dy, rgb in opaque if dx < 0]
    require(ref, f"Sem amostras opacas à esquerda de {name}")
    errors = []
    for shift in range(9):
        error = sum(abs(src - dst) for u, v, rgb in ref
                    for src, dst in zip(rgb, hot.getpixel((u, v-shift))))
        errors.append(error / (3 * len(ref)))
    lift = min(range(len(errors)), key=errors.__getitem__)
    require(lift == 4 and errors[4] == 0, f"Elevação de {name}: {errors}")
    for other in XS:
        if other != x:
            tile = (other-27, Y-27, other+27, Y+27)
            require(hot.crop(tile).tobytes() == initial.crop(tile).tobytes(),
                    f"Realce de {name} atingiu outro ícone")
    return dict(elevacao_px=lift, erro_rgb_medio=round(errors[4], 3),
                rotulo=tooltip(name, x, initial, hot))


def indicator(x, hot, opened):
    strip = (x-27, Y+21, x+27, Y+30)
    box = ImageChops.difference(hot.crop(strip), opened.crop(strip)).getbbox()
    require(box is not None, "Indicador de aplicativo ativo ausente")
    left, top, right, bottom = box
    require(right-left == 16 and bottom-top == 4 and left+8 == 27,
            f"Indicador de foco divergente: {box}")
    return [right-left, bottom-top]


def exercise(case, atlas):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    entries = []

    def script(send, tty, record, path, png, original):
        start = record.stat().st_size
        px, py = MODE[0]//2, MODE[1]//2

        def close(name, desktop):
            begin = record.stat().st_size
            send_key(send, "esc")
            expect(record, begin, f"FECHAR {name}\n")
            steady(send, path, lambda pic: pic.tobytes() == desktop, f"restauração de {name}")

        def theme(light):
            begin = record.stat().st_size
            for code in ("f6", "t", "esc"):
                send_key(send, code)
            expect(record, begin, f"TEMA claro={str(light).lower()}\n")
            expect(record, begin, "FECHAR Ajustes\n")
            return steady(send, path, lambda pic: (
                changed(pic, original.tobytes()) > MODE[0]*MODE[1]//2 if light
                else pic.tobytes() == original.tobytes()), "troca de tema")

        try:
            for scheme in ("escuro", "claro"):
                initial = theme(True) if scheme == "claro" else original
                desktop = initial.tobytes()
                coverage = verify_atlas(initial, atlas)
                baseline = initial.crop(WINDOW).tobytes()
                dest = folder / scheme
                dest.mkdir(exist_ok=True)
                initial.save(dest / "mesa.png")
                for index, (name, x, key) in enumerate(zip(APPS, XS, KEYS, strict=True), 1):
                    tag = f"{index}-{name.lower()}"
                    mark = record.stat().st_size
                    move(send, "x", x - px)
                    move(send, "y", Y - py)
                    px, py = x, Y
                    hot = steady(send, path, lambda pic: pic.tobytes() != desktop, name)
                    hot.save(dest / f"{tag}-realce.png")
                    opaque, translucent = coverage[name]
                    metrics = hover(name, x, initial, hot, opaque)
                    require(b"JANELA " not in record.read_bytes()[mark:],
                            f"{name} abriu antes do clique")
                    mark = record.stat().st_size
                    click(send)
                    expect(record, mark, f"CLIQUE {x} {Y}\n")
                    expect(record, mark, f"JANELA {name}\n")
                    if name == "Seven Orbit":
                        expect(record, mark, "PARTICULAS fim\n")
                    opened = steady(send, path, lambda pic: changed(pic.crop(WINDOW), baseline)
                                     > 45_000, name)
                    opened.save(dest / f"{tag}-janela.png")
                    metrics["indicador_px"] = indicator(x, hot, opened)
                    window = opened.crop(WINDOW).tobytes()
                    close(name, desktop)

                    # O atalho deve abrir a mesma janela sem a seta nem o rótulo.
                    mark = record.stat().st_size
                    send_key(send, f"f{key}")
                    expect(record, mark, f"JANELA {name}\n")
                    if name == "Seven Orbit":
                        expect(record, mark, "PARTICULAS fim\n")
                    shortcut = steady(send, path, lambda pic: pic.crop(WINDOW).tobytes() == window,
                                      f"F{key} / {name}")
                    close(name, desktop)
                    entries.append(dict(tema=scheme, aplicativo=name, centro_px=[x, Y],
                                        tecla=f"F{key}", restauracoes_exatas=2,
                                        pixels_opacos_conferidos=len(opaque),
                                        pixels_translucidos_conferidos=translucent,
                                        mesa_sha256=digest(desktop),
                                        realce_sha256=digest(hot.tobytes()),
                                        janela_sha256=digest(opened.tobytes()),
                                        atalho_sha256=digest(shortcut.tobytes()),
                                        area_comum_sha256=digest(window), **metrics))
            theme(False)
        finally:
            log = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        require(not any(word in log for word in ("PANIC", "ERRO", "REJEITADO")), log)
        require(log.count("CLIQUE ") == 16 and log.count("JANELA ") == 34
                and log.count("FECHAR ") == 34, log)

    report = run(ISO, case, folder, [], "normal", resolution=MODE, script=script)
    report.update(icones=entries, cliques_dock=16, atalhos_verificados=16)
    return report


def main():
    atlas = (ROOT / "assets/icones.bin").read_bytes()
    with ThreadPoolExecutor(max_workers=2) as pool:
        reports = list(pool.map(exercise, CASES[:2], (atlas, atlas)))
    compare(reports)
    for bios, uefi in zip(reports[0]["icones"], reports[1]["icones"], strict=True):
        require(bios["realce_sha256"] == uefi["realce_sha256"],
                f"Realce divergente em {bios['aplicativo']}")
        if bios["aplicativo"] != "Ajustes":  # O painel informa o firmware da VM.
            require(bios["janela_sha256"] == uefi["janela_sha256"], "Janelas divergentes")
    result = dict(iso_sha256=digest(ISO.read_bytes()), atlas_sha256=digest(atlas),
                  tamanho_px=38, passo_px=58, centros_x=XS, testes=reports)
    (DEST / "resultados.json").write_text(json.dumps(result, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print("Dock em BIOS e UEFI. Dois temas, 32 cliques, 32 atalhos e 64 restaurações exatas.")


if __name__ == "__main__":
    main()
