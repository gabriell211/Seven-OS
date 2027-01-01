"""Geometria, atalhos e conferência de ícones compartilhados pelos ensaios do Orbit."""
import time

from check import OUT, require
from console_checks import send_key

MODES = {
    # ISO, x, y, largura e recuo esquerdo da janela de 566 px.
    "1024x768": (OUT / "seven-genesis.iso", 62, 83, 900, 0),
    "1280x720": (OUT / "configuracoes/painel-1280x720.iso", 80, 59, 1120, 0),
}
SHORTCUTS = (("Seven OS · GitHub", 2), ("Documentação", 6),
             ("Música", 7), ("Google Drive", 3))


def empty_cycle(send, record):
    """Sem abas, os dois sentidos de troca devem ser inertes."""
    start = record.stat().st_size
    for chord in (("ctrl", "tab"), ("ctrl", "shift", "tab")):
        send_key(send, *chord)
        time.sleep(.12)
    require(not record.read_bytes()[start:].strip(), "O Orbit reagiu à troca sem abas")


def tiles(data):
    require(data[:4] == b"SGO1", "Formato desconhecido do atlas do Seven Orbit")
    items = {}
    pos = 4
    while pos < len(data):
        require(pos + 6 <= len(data), "Registro de ícone incompleto")
        icon, size, x, y, w, h = data[pos:pos + 6]
        pos += 6
        end = pos + 4 * w * h
        require(end <= len(data) and x + w <= size and y + h <= size and w and h,
                "Ícone truncado ou fora da área declarada")
        require((icon, size) not in items, "Ícone duplicado")
        items[icon, size] = (x, y, w, data[pos:end])
        pos = end
    return items


def check_icon(pic, items, label, icon, size, x, y):
    dx, dy, w, pixels = items[icon, size]
    count = translucent = 0
    for j in range(0, len(pixels), 4):
        r, g, b, alpha = pixels[j:j + 4]
        if not alpha:
            continue
        point = (x + dx + j // 4 % w, y + dy + j // 4 // w)
        actual = pic.getpixel(point)
        if alpha == 255:
            require(actual == (r, g, b), f"Ícone {label} divergente em {point}")
            count += 1
        else:
            # Conferir os limites de Canvas::mix para qualquer cor de fundo.
            a = alpha + (alpha >> 7)
            require(all((v * a >> 8) <= c <= ((v * a + 255 * (256 - a)) >> 8)
                        for v, c in zip((r, g, b), actual)), f"Alfa de {label} em {point}")
            translucent += 1
    require(count > size * size // 10, f"Poucos pixels opacos em {label}")
    return dict(nome=label, origem_px=[x, y], tamanho_px=size,
                opacos=count, translucidos=translucent)


def new_tab_ready(pic, items, x, y):
    """O registro serial da aba pode chegar antes da troca do quadro na GPU."""
    try:
        check_icon(pic, items, "Nova aba", 0, 20, x, y)
        return True
    except RuntimeError:
        return False
