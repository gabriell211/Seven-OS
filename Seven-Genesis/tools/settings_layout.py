"""Verifica a geometria das capturas do painel sem confiar no Layout do kernel."""
from PIL import Image
from check import OUT, digest, require


def luminance(rgb):
    def linear(channel):
        v = channel / 255
        return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4
    return sum(c * linear(v) for c, v in zip((.2126, .7152, .0722), rgb))


def colors(im, bbox):
    part = im.crop(bbox)
    return part.getcolors(part.width * part.height)


def inspect(im, active, source):
    require(im.size == (1280, 720) and im.mode == 'RGB', str(source))

    # Interseções da borda fina com duas retas sem texto, botões ou ponteiro.
    # A primeira e a última ocorrência do traço devem delimitar a janela.
    px = im.load()
    edge = px[155, 330]
    xs = [x for x in range(1280) if px[x, 330] == edge]
    ys = [y for y in range(720) if px[685, y] == edge]
    require(len(xs) >= 2 and len(ys) >= 2, f'Borda descontínua em {source}')
    frame = [xs[0], ys[0], xs[-1] + 1 - xs[0], ys[-1] + 1 - ys[0]]
    require(frame == [155, 58, 970, 568], f'Janela deslocada em {source}')
    sidebar = px[419, 330]
    require(sidebar != px[420, 330] and sidebar != px[421, 330] and
            all(px[x, 330] == sidebar for x in range(406, 420)),
            f'Divisão da coluna ausente em {source}')

    seen = set()
    ratios = []
    for i in range(10):
        y = 264 + i * 36
        area = (177, y - 14, 205, y + 14)
        icon = colors(im, area)
        require(sum(n for n, c in icon if max(c) - min(c) > 90) >= 350 and
                sum(n for n, c in icon if min(c) > 190) >= 50,
                f'Ícone {i} deslocado ou incompleto em {source}')
        seen.add(digest(im.crop(area).tobytes()))
        label = colors(im, (222, y - 11, 401, y + 11))
        bg = max(label)[1]
        require((bg != sidebar) == (i == active), f'Destaque incorreto em {source}')
        bright = [(n, c) for n, c in label if min(c) > 190]
        require(sum(n for n, _ in bright) > 65, f'Rótulo {i} ausente em {source}')
        ink = max(bright)[1]
        ratio = (luminance(ink) + .05) / (luminance(bg) + .05)
        require(ratio >= 4.5, f'Baixo contraste no rótulo {i} em {source}')
        ratios.append(ratio)

    require(len(seen) == 10, f'Ícones repetidos em {source}')
    if active == 4:
        previews = set()
        for x in (450, 621, 792, 963):
            area = (x, 390, x + 130, 461)
            require(len(colors(im, area)) > 500, f'Miniatura vazia em {source}')
            previews.add(digest(im.crop(area).tobytes()))
        require(len(previews) == 4, f'Miniaturas repetidas em {source}')
    return frame, min(ratios)


def verify_layout():
    values = []
    for firmware in ('bios', 'uefi'):
        for name, selection in (('visao-geral', 0), ('aparencia', 4)):
            path = OUT / 'configuracoes' / firmware / (name + '.png')
            with Image.open(path) as image:
                frame, ratio = inspect(image, selection, path)
                values.append(ratio)
    return dict(capturas=len(values), janela_xywh=frame, divisao_x=420,
                icones_por_coluna=10, miniaturas_por_galeria=4,
                contraste_minimo_estimado_rotulos=round(min(values), 2))


if __name__ == '__main__':
    print(verify_layout())
