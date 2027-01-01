"""Fixa a raiz do modelo de dados produzido na VM após verificar com zdb."""
import hashlib
from pathlib import Path
import struct
import subprocess
import sys

base = Path(sys.argv[1])
output = Path(sys.argv[2])
pool = base / 'pessoas.raw'
data = pool.read_bytes()
if len(data) != 128 * 1024**2 or 'No leaks' not in (base / 'homes-blocks.txt').read_text():
    raise ValueError('Tamanho ou mapa de espaço inválido')
for name in ('A', 'B'):
    if (base / (name + '.s7')).read_bytes() != name.encode() * 32768:
        raise ValueError('Conteúdo inicial inesperado')
roots = []
for start in (0, 262144, len(data) - 524288, len(data) - 262144):
    choices = []
    for pos in range(start + 131072, start + 262144, 1024):
        magic, version, txg = struct.unpack_from('<QQQ', data, pos)
        if (magic, version) == (0xbab10c, 28):
            choices.append((txg, data[pos + 40:pos + 168]))
    if not choices:
        raise ValueError('Etiqueta sem raiz')
    roots.append(max(choices))
if len(set(roots)) != 1:
    raise ValueError('Raízes divergentes')
with (output / 'pessoas.bp').open('xb') as pointer:
    pointer.write(roots[0][1])
with (output / 'raw.sha256').open('x') as checksum:
    checksum.write(hashlib.sha256(data).hexdigest() + '  pessoas.raw\n')
subprocess.run(['zstd', '-q', '-15', pool, '-o', output / 'pessoas.raw.zst'], check=True)
