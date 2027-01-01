#!/usr/bin/env python3
"""Monta um novo arquivo RAW de laboratório em uma pasta local, sem discos físicos."""
import argparse
import hashlib
import os
from pathlib import Path
import struct
import subprocess
import tempfile

SECTOR = 512
FIRST = 2048
COUNT = 14336
SIZE = (FIRST + COUNT) * SECTOR
PREFIX = Path(__file__).resolve().parents[1] / 'boot' / 'limine-mbr.bin'
PREFIX_SHA = 'e756ccf81469fe31b041028b009344df90db688fab8435ff46b31451518909b3'
FILES = (
    'Seven/Nucleo/Genesis.elf', 'limine.conf', 'limine-bios.sys',
    'Seven/Inicio/LICENSE', 'EFI/BOOT/BOOTX64.EFI', 'Seven/Aplicativos/teste.elf',
    'Seven/Aplicativos/teste.exe', 'Seven/Aplicativos/teste.apk',
    'FONT-LICENSE', 'COPYING-MIT', 'AVISOS.txt',
)


def prefix():
    data = PREFIX.read_bytes()
    if (hashlib.sha256(data).hexdigest() != PREFIX_SHA
            or len(data) > 1024*SECTOR or len(data) % SECTOR
            or data[446] != 0x80 or data[450] != 0xef
            or struct.unpack_from('<II', data, 454) != (FIRST, COUNT)
            or data[462:512] != bytes(48) + b'\x55\xaa'):
        raise ValueError('Prefixo BIOS incompatível ou incompleto.')
    return data


def make_volume(root, temp):
    # Os utilitários só recebem o arquivo temporário da partição.
    volume = temp / 'sistema.fat'
    env = dict(os.environ, TZ='UTC', SOURCE_DATE_EPOCH='946684800', LC_ALL='C')
    def tool(command, *args, capture=False):
        return subprocess.run([command, '-i', str(volume), *args],
                              check=True, env=env, stdout=subprocess.PIPE if capture else None).stdout
    tool('mformat', '-C', '-T', str(COUNT), '-c', '1', '-h', '255', '-n', '63',
         '-H', str(FIRST), '-N', '0x534e4547', '-v', 'GENESIS', '::')
    tool('mmd', '::/Seven', '::/Seven/Nucleo', '::/Seven/Inicio', '::/Seven/Aplicativos',
         '::/EFI', '::/EFI/BOOT')
    for name in FILES:
        source = (root / name).resolve(strict=True)
        if not source.is_relative_to(root) or not source.is_file():
            raise ValueError(f'Entrada inválida {name}')
        tool('mcopy', str(source), '::/' + name)
        if tool('mcopy', '::/' + name, '-', capture=True) != source.read_bytes():
            raise ValueError(f'Cópia divergente de {name}')
    data = volume.read_bytes()
    if (len(data) != COUNT*SECTOR or data[54:62] != b'FAT16   '
            or data[11:14] != b'\0\x02\x01'
            or struct.unpack_from('<I', data, 28)[0] != FIRST
            or struct.unpack_from('<H', data, 19)[0] != COUNT):
        raise ValueError('Geometria FAT16 inesperada.')
    return data


def build(root, dest):
    root = root.resolve(strict=True)
    parent = dest.parent.resolve(strict=True)
    if parent.is_relative_to('/dev') or dest.absolute().is_relative_to('/dev'):
        raise ValueError('Use uma pasta de arquivos fora de /dev.')
    output = parent / dest.name
    if os.path.lexists(output):
        raise FileExistsError(output)
    bios = prefix()
    with tempfile.TemporaryDirectory(prefix='.genesis-', dir=parent) as path:
        tmp = Path(path)
        partition = make_volume(root, tmp)
        image = tmp / 'novo.raw'
        with image.open('xb') as stream:
            stream.write(bios)
            # Espaço entre os estágios do Limine e o início da ESP.
            # O instalador reserva os setores 1024 a 1030 desta lacuna.
            stream.seek(FIRST*SECTOR)
            stream.write(partition)
            stream.flush()
            os.fsync(stream.fileno())
        if image.stat().st_size != SIZE:
            raise ValueError('Tamanho inesperado da imagem.')
        # Publicação exclusiva e atômica. Nunca abrir o destino para escrita.
        os.link(image, output)
        return hashlib.sha256(image.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('raiz', type=Path)
    parser.add_argument('destino', type=Path)
    args = parser.parse_args()
    try:
        checksum = build(args.raiz, args.destino)
    except FileExistsError:
        parser.error('O destino já existe. Escolha um nome novo.')
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))
    print(f'{checksum}  {args.destino}')


if __name__ == '__main__':
    main()
