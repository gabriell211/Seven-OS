#!/usr/bin/env python3
"""Cria uma imagem pessoal RAW vazia para os testes do Seven Genesis."""

import argparse
import os
from pathlib import Path
import struct
import zlib

SIZE = 8 * 1024 * 1024
GPT_SIZE = 500 * 1024 * 1024


def header() -> bytearray:
    sector = bytearray(512)
    sector[:16] = b"SEVEN-GENESIS-V1"
    struct.pack_into("<4I", sector, 16, 1, 512, SIZE // 512, 1024)
    sector[32:48] = b"ALLOW-SAVE-ONLY!"
    struct.pack_into("<I", sector, 508, zlib.crc32(sector[:508]))
    return sector


def destination():
    sector = header()
    sector[:16] = b"GENESIS-DEST-V01"
    sector[32:48] = b"ALLOW-VM-INSTALL"
    struct.pack_into("<I", sector, 508, zlib.crc32(sector[:508]))
    return sector


def gpt_marker(lba: int) -> bytes:
    magic = {0: b"GENESIS-GPT-D001", 1024: b"GENESIS-GPT-P001"}[lba]
    sector = bytearray(512)
    sector[:16] = magic
    struct.pack_into("<4I", sector, 16, 1, 512, GPT_SIZE // 512, lba)
    sector[32:48] = b"ALLOW-VM-INSTALL"
    struct.pack_into("<I", sector, 508, zlib.crc32(sector[:508]))
    return bytes(sector)


def _exclusive(path: Path):
    parent = path.parent.resolve(strict=True)
    if path.absolute().is_relative_to("/dev") or parent.is_relative_to("/dev"):
        raise ValueError("Escolha uma pasta de arquivos fora de /dev.")
    # Criação exclusiva inclusive se o último componente for um link simbólico.
    fd = os.open(parent / path.name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    return os.fdopen(fd, "wb")


def create_gpt(path: Path) -> None:
    """Somente um arquivo novo. O setor 1024 fica antes da primeira partição."""
    with _exclusive(path) as stream:
        stream.truncate(GPT_SIZE)
        for lba in (0, 1024):
            stream.seek(lba * 512)
            stream.write(gpt_marker(lba))
        stream.flush()
        os.fsync(stream.fileno())


def create(path: Path, *, install=False) -> None:
    with _exclusive(path) as stream:
        stream.truncate(SIZE)
        if install:
            stream.write(destination())
            stream.seek(1024*512)
        stream.write(header())
        stream.flush()
        os.fsync(stream.fileno())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", metavar="PATH", type=Path, help="novo arquivo RAW da VM")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--gpt", action="store_true",
                       help="preparar destino de 500 MiB para o sistema em ZFS")
    group.add_argument("--instalacao", action="store_true",
                        help="criar destino vazio exclusivo para o instalador gráfico da VM")
    args = parser.parse_args()
    try:
        if args.gpt:
            create_gpt(args.path)
        else:
            create(args.path, install=args.instalacao)
    except FileExistsError:
        parser.error("O arquivo já existe. Escolha um caminho novo.")
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(f"Disco de testes criado em {args.path} ({500 if args.gpt else 8} MiB).")
