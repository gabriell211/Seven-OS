"""Cobertura de glifos do assistente. Fonte e licença iguais às da área de trabalho."""
from fonts import encode, ROOT
import sys

def atlas():
    lut = bytearray()
    pixels = bytearray()
    for suffix, height in [("-Bold", 46), ("", 26)]:
        data = encode([(suffix, height)])
        base = 224 * 9
        for offset in range(0, base, 9):
            desc = data[offset:offset+9]
            start = base + int.from_bytes(desc[:4], 'little')
            block = data[start:start+desc[6]*desc[7]]
            lut.extend(len(pixels).to_bytes(4, 'little') + desc[4:])
            pixels.extend(block)
    if len(pixels)%2:
        pixels.append(0)
    return lut + bytes((a & 240) | (b >> 4) for a,b in zip(pixels[::2], pixels[1::2]))

if __name__ == '__main__':
    dst = ROOT / 'assets/titulos.bin'
    if '--check' in sys.argv:
        if atlas()!=dst.read_bytes():
            raise SystemExit('Cobertura de glifos divergente')
    else:
        dst.write_bytes(atlas())
