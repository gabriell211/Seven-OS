#!/usr/bin/env python3
"""Confere a marca nas capturas da VM, em escala nativa e sobre fundos diferentes."""
from colorsys import rgb_to_hsv
from functools import lru_cache
from math import sin, cos, radians
from pathlib import Path
import struct
from PIL import Image

from check import require, digest

ROOT = Path(__file__).resolve().parents[1]


@lru_cache(maxsize=6)
def samples(size):
    """Referência em canais separados para as peças BGRA pré-multiplicadas."""
    atlas = (ROOT/'assets/prisma.bin').read_bytes()
    source = 64 if size <= 80 else 336
    step = ((source << 14) + size//2)//size
    axis = [((out*step+step//2) >> 6)-128 for out in range(size)]
    layers = []
    for part in ([7] if source == 64 else range(7)):
        x, y, w, h, start = struct.unpack_from('<hhHHI', atlas, part*12)
        require(w > 2 and h > 2 and start+4*w*h <= len(atlas), 'Peça inválida no prisma')
        for j, v in enumerate(axis):
            row, ty = divmod(v - y*256, 256)
            if not 0 <= row < h-1:
                continue
            for i, u in enumerate(axis):
                col, tx = divmod(u - x*256, 256)
                if not 0 <= col < w-1:
                    continue
                off = start + (row*w+col)*4
                rgba = []
                for k in (2, 1, 0, 3):
                    a, b = off+k, off+k+4*w
                    top = (atlas[a]*(256-tx)+atlas[a+4]*tx+128)//256
                    bottom = (atlas[b]*(256-tx)+atlas[b+4]*tx+128)//256
                    rgba.append((top*(256-ty)+bottom*ty+128)//256)
                alpha = rgba.pop()
                if alpha:
                    rgb = tuple((v*255+alpha//2)//alpha for v in rgba)
                    layers.append((i, j, rgb, alpha+(alpha >> 7)))
    return layers


@lru_cache(maxsize=3)
def landscape(w,h,x,y,size):
    """Fundo sem a marca obtido diretamente da fonte de horizonte.slk."""
    def axis(n, span, length):
        p = max(0, (((2*n+1)*length << 19)//span)-(1<<19))
        i = min(length-2, p>>20)
        return i, min(256, (p-(i<<20)+2048)>>12)
    with Image.open(ROOT/'assets/horizonte.png') as src:
        src.load()
        @lru_cache(maxsize=2048)
        def sample(i,j):
            colors = [src.getpixel(((i*4+u)*src.width//4096,(j*4+v)*src.height//2304))
                      for u in (1,3) for v in (1,3)]
            return tuple((sum(c)+2)//4 for c in zip(*colors))
        columns = [axis(x+i,w,1024) for i in range(size)]
        pixels = bytearray()
        for line in range(y,y+size):
            j,ty = axis(line,h,576)
            for i,tx in columns:
                for a,b,c,d in zip(sample(i,j),sample(i+1,j),sample(i,j+1),sample(i+1,j+1)):
                    top = (a*(256-tx)+b*tx+128)//256
                    bottom = (c*(256-tx)+d*tx+128)//256
                    pixels.append((top*(256-ty)+bottom*ty+128)//256)
    return bytes(pixels)


def check_install(folder, menu, selection):
    results = []
    with Image.open(folder/menu) as initial, Image.open(folder/selection) as selected:
        w, h = initial.size
        require(selected.size == (w, h), 'Resolução mudou entre o menu e a seleção do disco')
        small = h < 680 or w < 840
        header = (38, 28, 46) if small else (58, 51, 64)
        opening = (w//2, h*318//1000, min(336, h*440//1000))
        for image, file, name, (cx, cy, size) in [
                (initial, menu, 'Instalador', opening),
                (selected, selection, 'Disco selecionado', header)]:
            x, y = cx-size//2, cy-size//2
            area = (x, y, x+size, y+size)
            header_check = image is selected
            # Na seleção, o fundo do cabeçalho vem da captura do menu.
            # No menu, use o PNG original, sem o decodificador da VM.
            background = initial.crop(area).tobytes() if header_check else landscape(w,h,x,y,size)
            expected = bytearray(background)
            cover = bytearray(size*size)
            for i, j, rgb, alpha in samples(size):
                pos = j*size+i
                cover[pos] = max(cover[pos], min(alpha, 255))
                for n, src in enumerate(rgb, start=pos*3):
                    expected[n] = (src*alpha+expected[n]*(256-alpha)) >> 8
            pixels = image.crop(area).tobytes()
            if pixels != expected:
                n = next(k//3 for k, (a,b) in enumerate(zip(pixels, expected)) if a != b)
                raise RuntimeError(f'{file} marca ou fundo diferente em {(x+n%size, y+n//size)}')
            if header_check:
                # Margem sem alcançar o texto ou o painel inferior em 800 × 600.
                for j in range(-4, size+3):
                    for i in range(-4, size+4):
                        if 0 <= i < size and 0 <= j < size:
                            continue
                        pt = x+i, y+j
                        require(image.getpixel(pt) == initial.getpixel(pt), f'Sombra em {file} em {pt}')
            solid, transparent = cover.count(255), cover.count(0)
            edge = len(cover)-solid-transparent
            require(solid > size*size//4 and transparent > .44*size*size and edge,
                    f'Marca incompleta ou com fundo em {file}')
            results.append(dict(tela=str(file), local=name, tamanho=size, opacos=solid,
                                borda=edge, transparentes=transparent,
                                fundo_sha256=digest(background), sha256=digest(pixels)))
    return results


def verify(folder):
    atlas = (ROOT/'assets/icones.bin').read_bytes()
    magic, count = struct.unpack_from('<4sI', atlas)
    require(magic == b'GSI1', 'Atlas inválido')
    tiles = {}
    for i in range(count):
        icon, w, h, _, offset = struct.unpack_from('<4BI', atlas, 8 + i*8)
        if icon not in (10, 16):
            continue
        pixels = atlas[offset:offset+w*h*4]
        require(w == h and len(pixels) == w*h*4 and (icon, w) not in tiles, 'Marca inválida')
        tiles[icon, w] = pixels

    require(set(tiles) == {(10, 20), (10, 24), (10, 32), (10, 96), (16, 38)}, 'Faltam tamanhos')
    icons = ROOT/'assets/icons'
    require((icons/'brand.svg').read_bytes() == (icons/'launcher.svg').read_bytes(),
            'O ícone do Dock diverge da marca do sistema')
    # As amostras ficam a dois terços do raio. Recusar placa de fundo ou
    # perda da sequência de cores mesmo na miniatura de vinte pixels.
    for (_, w), pixels in tiles.items():
        require(pixels[3::4].count(0) > .44*w*w, f'Fundo inesperado em {w} px')
        for n, (lo, hi) in enumerate([(180,204), (205,235), (250,290),
                                      (310,350), (15,52), (135,170)]):
            angle = radians(60*n)
            x = round((w-1)/2 + w*sin(angle)/3)
            y = round((w-1)/2 - w*cos(angle)/3)
            red, green, blue, alpha = struct.unpack_from('4B', pixels, (y*w+x)*4)
            hue, sat, _ = rgb_to_hsv(red/255, green/255, blue/255)
            require(alpha == 255 and sat > .3 and lo <= hue*360 <= hi,
                    f'Cor da ponta {n+1} alterada em {w} px')
    results = []

    def match(file, name, pos, size, icon=10):
        with Image.open(folder/file) as im:
            w, h = im.size
            x, y = pos(w, h)
            tile = tiles[icon, size]
            # A parede de cada página é um gradiente vertical. Para cada
            # ponto transparente, conferir o fundo sem sombra na mesma linha.
            if name == 'Olá':
                for j in range(-6, size+6):
                    ref = im.getpixel((x-14, y+j))
                    for i in range(-6, size+6):
                        if 0 <= i < size and 0 <= j < size and tile[4*(j*size+i)+3]:
                            continue
                        require(im.getpixel((x+i, y+j)) == ref, f'Sombra em {file} na marca')
            solid = edge = 0
            for n, (r, g, b, a) in enumerate(struct.iter_unpack('4B', tile)):
                if not a:
                    continue
                alpha = a + (a >> 7)
                pt = x + n % size, y + n // size
                actual = im.getpixel(pt)
                # Cada canal deve estar na faixa de Canvas::mix com fundo de 0 a 255.
                # Para um pixel opaco os dois limites coincidem.
                require(all((src*alpha >> 8) <= dst <= ((src*alpha+255*(256-alpha)) >> 8)
                            for src, dst in zip((r, g, b), actual)), f'{file} marca diferente em {pt}')
                solid += a == 255
                edge += a < 255
            require(solid > size*size//12 and edge, f'Marca ilegível em {name}')
            results.append(dict(tela=str(file), local=name, tamanho=size, opacos=solid,
                                borda=edge, sha256=digest(tile)))

    for fw in ('bios', 'uefi'):
        fname = fw+'-virtio-gpu.png'
        for mode in ('800x600', '1280x720'):
            menu = Path('telas')/mode/fname
            selection = Path('telas')/mode/'gpt'/(fw+'-virtio-gpu-Selected.png')
            results.extend(check_install(folder, menu, selection))
        dest = Path('instalacao-gpt/vazio')/fw
        results.extend(check_install(folder, dest/fname, dest/'destino-selecionado.png'))
        start = Path('primeiro-acesso')/fw
        match(start/'primeiro-acesso/boas-vindas.png', 'Olá', lambda w,h: (w//2-48, h//2-146), 96)
        for path in (dest/'sem-iso'/fname, start/'primeiro-acesso/mesa.png', start/'reinicio/mesa.png'):
            match(path, 'Menu', lambda w,h: (28, 14), 20)
            match(path, 'Espaços', lambda w,h: (w//2-271, h-63), 38, 16)
    return results
