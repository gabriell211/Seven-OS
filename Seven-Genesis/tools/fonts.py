"""Gera tabelas de cobertura de glifos DejaVu. A compilação normal usa a tabela no repositório."""
from pathlib import Path
from struct import pack
from PIL import ImageFont

ROOT = Path(__file__).resolve().parents[1]
SOURCE = Path("/usr/share/fonts/truetype/dejavu")
FACES = [("",13), ("-Bold",13), ("",16), ("-Bold",20), ("-Bold",30), ("Mono",15)]

def encode(faces=FACES, codes=range(32,256)):
    # offset, deslocamento horizontal e vertical, largura, altura e avanço
    indices = bytearray()
    data = bytearray()
    for suffix, size in faces:
        face = ImageFont.truetype(str(SOURCE/f"DejaVuSans{suffix}.ttf"), size,
                                  layout_engine=ImageFont.Layout.BASIC)
        for code in codes:
            glyph = chr(63 if 127<=code<=159 else code)
            mask, (x,y) = face.getmask2(glyph,mode="L")
            indices.extend(pack("<IbbBBB",len(data),x,y,*mask.size,round(face.getlength(glyph))))
            data.extend(bytes(mask))
    return indices + data

if __name__=="__main__":
    (ROOT/"assets"/"letras.bin").write_bytes(encode())
    (ROOT/"assets"/"hora.bin").write_bytes(encode([("",68)],range(48,59)))
