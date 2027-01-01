"""Empacota uma mídia de instalação sem repetir o ELF já carregado pelo Limine."""
from pathlib import Path
import struct
import sys
import zlib

from personal_disk import SIZE

SECTOR = 512
LIMIT = 3 * 1024 * 1024


def pack(raw, elf, target):
    data = raw.read_bytes()
    kernel = elf.read_bytes()
    if len(data) != SIZE or not kernel.startswith(b"\x7fELF") or len(kernel) < SECTOR:
        raise ValueError("Tamanho de carga ou kernel inválido")
    offset = data.find(kernel)
    if offset < 2048 * SECTOR or offset % SECTOR or data.find(kernel, offset + 1) != -1:
        raise ValueError("O kernel precisa estar contíguo e alinhado na partição FAT")
    first = offset // SECTOR
    end = first + len(kernel) // SECTOR
    # O último setor parcial, se presente, entra como dado normal.
    mask = bytearray(SIZE // SECTOR // 8)
    parts = []
    for index in range(SIZE // SECTOR):
        if first <= index < end:
            continue
        block = data[index * SECTOR:(index + 1) * SECTOR]
        if block != bytes(SECTOR):
            mask[index // 8] |= 1 << (index % 8)
            parts.append(block)
    header = struct.pack("<16sIIII", b"GENESIS-IMAGE-V2", SIZE, zlib.crc32(data), first, len(kernel))
    packet = header.ljust(SECTOR, b"\0") + mask + b"".join(parts)
    if len(packet) > LIMIT:
        raise ValueError("Módulo de instalação excede o limite do carregador")
    with target.open("xb") as output:
        output.write(packet)
    print(f"Mídia de instalação de {SIZE} bytes em {len(packet)} bytes")


if __name__ == "__main__":
    pack(*map(Path, sys.argv[1:]))
