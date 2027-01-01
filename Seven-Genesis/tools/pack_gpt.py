"""Combina a instalação V2 e a GPT Seven sem repetir o núcleo do Limine."""
import argparse
import hashlib
import os
from pathlib import Path
import struct
import tempfile
import zlib

if __package__:
    from .seven_disk import LAB_MIB, MIB, SECTOR, layout, regular
else:
    from seven_disk import LAB_MIB, MIB, SECTOR, layout, regular

LIMIT = 3 * MIB
V2_DATA = SECTOR + (8 * MIB // SECTOR) // 8
COUNT = LAB_MIB * MIB // SECTOR
GROUP = 512
INDEX = ((COUNT // GROUP * 2 + SECTOR - 1) // SECTOR) * SECTOR
ZERO = bytes(SECTOR)


def check_v2(module, elf):
    """Confere inclusive o CRC dos 8 MiB reconstruídos com o ELF informado."""
    count = 8 * MIB // SECTOR
    start = V2_DATA
    if not start <= len(module) <= LIMIT:
        raise ValueError("Tamanho da mídia V2 inválido.")
    magic, size, crc, first, length = struct.unpack_from("<16sIIII", module)
    if (magic != b"GENESIS-IMAGE-V2" or size != count * SECTOR or length != len(elf)
            or first < 2048 or first * SECTOR + length > size or any(module[32:SECTOR])):
        raise ValueError("Cabeçalho da mídia V2 inválido.")
    end = first + length // SECTOR
    total = 0
    for i in range(count):
        if module[SECTOR + i // 8] & (1 << (i % 8)):
            if first <= i < end or start + SECTOR > len(module):
                raise ValueError("Mapa de setores V2 inválido.")
            block = module[start:start + SECTOR]
            start += SECTOR
        elif first <= i < end:
            off = (i - first) * SECTOR
            block = elf[off:off + SECTOR]
        else:
            block = ZERO
        if i == end and not block.startswith(elf[(end - first) * SECTOR:]):
            raise ValueError("Fim do núcleo divergente na mídia V2.")
        total = zlib.crc32(block, total)
    if total != crc or start != len(module):
        raise ValueError("Dados da mídia V2 divergentes.")


def sparse(stream, elf, limit, v2):
    """Uma passagem. O índice de cada grupo conta blocos gravados antes dele."""
    if os.fstat(stream.fileno()).st_size != COUNT * SECTOR:
        raise ValueError("A GPT de laboratório precisa ter 500 MiB.")
    esp = layout(LAB_MIB, lab=True)["particoes"][1]
    prefix = elf[:SECTOR]
    first = None
    mask = bytearray(COUNT // 8)
    index = bytearray(INDEX)
    # Na V4 cada bit presente usa uma referência de 16 bits. O dicionário
    # começa pelos setores armazenados da V2, sem modificar ou replicar a V2.
    blocks = (len(v2) - V2_DATA) // SECTOR
    known = {}
    for n in range(blocks):
        start = V2_DATA + SECTOR * n
        known.setdefault(v2[start:start + SECTOR], n)
    refs = bytearray()
    data = bytearray()
    empty = bytes(GROUP * SECTOR)
    for base in range(0, COUNT, GROUP):
        struct.pack_into("<H", index, 2 * (base // GROUP), len(refs) // 2)
        chunk = stream.read(len(empty))
        if len(chunk) != len(empty):
            raise ValueError("Leitura incompleta da GPT.")
        if chunk == empty and (first is None or (base - first) * SECTOR >= len(elf)):
            continue
        for j in range(GROUP):
            i = base + j
            block = chunk[j * SECTOR:(j + 1) * SECTOR]
            if i == 1024 and block != ZERO:
                raise ValueError("O setor reservado 1024 precisa estar vazio.")
            if block == prefix and (first is None or (i - first) * SECTOR >= len(elf)):
                if (first is not None or i < esp["inicio_lba"]
                        or i * SECTOR + len(elf) > (esp["fim_lba"] + 1) * SECTOR):
                    raise ValueError("Núcleo fora da partição Seven Inicio ou repetido.")
                first = i
            if first is not None:
                off = (i - first) * SECTOR
                if off < len(elf):
                    if not block.startswith(elf[off:off + SECTOR]):
                        raise ValueError("Núcleo divergente ou fragmentado na GPT.")
                    if off + SECTOR <= len(elf):
                        continue
                    # O setor incompleto mantém também os bytes após o ELF.
            if block != ZERO:
                if len(refs) // 2 == 65535:
                    raise ValueError("A GPT excede o limite de 65.535 referências.")
                if block not in known:
                    known[block] = blocks + len(data) // SECTOR
                    data.extend(block)
                refs.extend(struct.pack("<H", known[block]))
                if len(data) + len(refs) > limit:
                    raise ValueError("A mídia combinada excede 3 MiB.")
                mask[i // 8] |= 1 << (i % 8)
    if first is None or stream.read(1):
        raise ValueError("Núcleo ausente ou tamanho divergente na GPT.")
    refs.extend(bytes(-len(refs) % SECTOR))
    return first, mask, index, refs, data


def pack(v2, raw, kernel, target, *, compact=False):
    parent = target.parent.resolve(strict=True)
    if parent.is_relative_to("/dev") or target.name in ("", ".", ".."):
        raise ValueError("Escolha um arquivo novo fora de /dev.")
    dest = parent / target.name
    if os.path.lexists(dest):
        raise FileExistsError(dest)
    with regular(kernel) as src:
        elf = src.read(8 * MIB + 1)
        if not SECTOR <= len(elf) <= 8 * MIB or not elf.startswith(b"\x7fELF"):
            raise ValueError("Núcleo inválido.")
    with regular(v2) as src:
        module = src.read(LIMIT + 1)
    check_v2(module, elf)
    fixed = SECTOR + len(module) + COUNT // 8 + INDEX
    if fixed > LIMIT:
        raise ValueError("A mídia combinada excede 3 MiB.")
    with regular(raw) as src:
        first, mask, index, refs, data = sparse(src, elf, LIMIT - fixed, module)
    header = bytearray(SECTOR)
    struct.pack_into("<16sIIII", header, 0, b"GENESIS-IMAGE-V4", len(module), COUNT, first, len(elf))
    payload = (module, mask, index, refs, data)
    if compact:
        encoder = zlib.compressobj(9, zlib.DEFLATED, -15)
        packed = encoder.compress(mask + index) + encoder.flush()
        if len(packed) + 4 > len(mask) + len(index):
            raise ValueError("Mapa de instalação grande demais.")
        table = struct.pack('<I', len(packed)) + packed
        table += bytes(-len(table) % SECTOR)
        fixed += len(table) - len(mask) - len(index)
        payload = (module, table, refs, data)
        header[:16] = b"GENESIS-IMAGE-V5"
    digest = hashlib.sha256()
    for part in (header[:32], header[64:], *payload, elf):
        digest.update(part)
    header[32:64] = digest.digest()
    # O link publica apenas a cápsula completa, sem substituir arquivos.
    with tempfile.NamedTemporaryFile(dir=parent, prefix=".capsula-") as out:
        for part in (header, *payload):
            out.write(part)
        out.flush()
        os.fsync(out.fileno())
        os.link(out.name, dest)
    return fixed + len(refs) + len(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("v2", "gpt", "nucleo", "saida"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        size = pack(args.v2, args.gpt, args.nucleo, args.saida, compact=True)
    except FileExistsError:
        parser.error("O destino já existe. Escolha um nome novo.")
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(f"Mídia V5 de {size} bytes com instalação V2 e GPT de {LAB_MIB} MiB.")
