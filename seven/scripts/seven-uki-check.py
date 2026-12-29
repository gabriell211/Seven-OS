#!/usr/bin/env python3
"""Validate the Seven x86-64 UKI before publishing it, without unpacking files."""

import gzip
import re
import stat
import sys
from pathlib import Path

import pefile


def require(condition, message):
    if not condition:
        raise ValueError(message)


def section(pe, name):
    found = [s for s in pe.sections if s.Name.rstrip(b"\0") == name]
    require(len(found) == 1, f"Seção ausente ou repetida: {name.decode()}")
    entry = found[0]
    require(0 < entry.Misc_VirtualSize <= entry.SizeOfRawData, "Tamanho de seção inválido.")
    return entry.get_data(length=entry.Misc_VirtualSize)


def load(path):
    pe = pefile.PE(str(path), fast_load=True)
    require(pe.FILE_HEADER.Machine == 0x8664 and pe.OPTIONAL_HEADER.Subsystem == 10,
            "O executável precisa ser uma aplicação EFI x86-64.")
    return pe


def command_line(archive):
    # The installed-system image uses exactly one gzip-compressed newc archive.
    # Inspect it as data. Do not extract any paths from the archive to the host.
    command = None
    with gzip.open(archive, "rb") as stream:
        def read(size):
            data = stream.read(size)
            require(len(data) == size, "Arquivo CPIO truncado.")
            return data

        while True:
            header = read(110)
            require(header[:6] == b"070701", "Formato CPIO inesperado.")
            mode = int(header[14:22], 16)
            size = int(header[54:62], 16)
            length = int(header[94:102], 16)
            require(1 < length <= 4096, "Nome inválido no CPIO.")
            name = read(length)
            require(name.endswith(b"\0") and b"\0" not in name[:-1], "Nome CPIO inválido.")
            path = name[:-1].removeprefix(b"./")
            read(-(110 + length) % 4)
            if path == b"TRAILER!!!":
                require(size == 0 and not stream.read().strip(b"\0"), "Dados extras após o CPIO.")
                break
            if path in (b"lib/seven-apfs.cmdline", b"lib/seven-ab.cmdline"):
                require(command is None and stat.S_ISREG(mode) and 2 <= size <= 2048,
                        "Linha de inicialização inválida ou repetida.")
                data = read(size)
                require(re.fullmatch(rb"[ -~]+\n", data) and data.strip() == data[:-1],
                        "A linha de inicialização precisa de uma única linha ASCII com LF final.")
                command = data[:-1]
            else:
                stream.seek(size, 1)
            read(-size % 4)
    require(command is not None, "Faltou /lib/seven-apfs.cmdline ou /lib/seven-ab.cmdline no sistema inicial.")
    return command


def main(mode, image, *paths):
    pe = load(image)
    if mode == "extract":
        initrd, output = paths
        require(b"LoaderInfo: systemd-stub " in section(pe, b".sdmagic")
                and b".cmdline\0" in image.read_bytes(),
                "Use o systemd-stub com suporte a .cmdline.")
        output.write_bytes(command_line(initrd))
    elif mode == "verify":
        kernel, initrd, command = paths
        require(section(pe, b".linux") == kernel.read_bytes(), "Kernel divergente na UKI.")
        require(section(pe, b".initrd") == initrd.read_bytes(), "Sistema inicial divergente na UKI.")
        require(section(pe, b".cmdline").removesuffix(b"\0") == command.read_bytes()
                == command_line(initrd), "Linha de inicialização divergente na UKI.")
    else:
        raise ValueError("Operação inválida.")


if __name__ == "__main__":
    try:
        main(sys.argv[1], *map(Path, sys.argv[2:]))
    except (OSError, EOFError, ValueError, pefile.PEFormatError) as error:
        sys.exit(f"[Seven UKI] {error}")
