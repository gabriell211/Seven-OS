"""Compacta os seis recursos internos sem mudar pixels, tamanhos ou índices."""
from pathlib import Path
import struct
import sys
import zlib

def main(dest):
    for name in ('icones','prisma','titulos','letras','hora','orbit'):
        original = (Path('assets')/(name+'.bin')).read_bytes()
        raw = zlib.compressobj(9, zlib.DEFLATED, -15)
        packed = raw.compress(original) + raw.flush()
        assert zlib.decompress(packed, -15) == original
        (dest/(name+'.deflate')).write_bytes(struct.pack('<I', zlib.crc32(original))+packed)

if __name__ == '__main__':
    main(Path(sys.argv[1]))
