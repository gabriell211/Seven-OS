#!/usr/bin/env python3
"""Compila cinco programas em um diretório de saída, sem executar nenhum deles."""
import argparse
import os
from pathlib import Path
from struct import pack_into, unpack_from
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
FLAGS = ['gcc', '-m64', '-std=c11', '-Os', '-Wall', '-Wextra', '-Werror',
         '-ffreestanding', '-mgeneral-regs-only', '-mno-red-zone', '-fno-stack-protector',
         '-fno-asynchronous-unwind-tables', '-fno-ident', '-fcf-protection=none']


def coff(obj, env):
    """Converte os PC32 de .text em REL32, preservando o adendo de cada referência."""
    relocs = subprocess.check_output(['readelf', '-Wr', obj], text=True, env=env)
    entries = []
    for line in relocs.splitlines():
        if 'R_X86_64_' in line:
            address, _, kind, _, _, sign, amount = line.split()
            if kind != 'R_X86_64_PC32' or sign not in ('+', '-'):
                raise ValueError(f'Relocação não prevista: {line}')
            entries.append((int(address, 16), int(sign + amount, 16)))
    target = obj.with_suffix('.obj')
    subprocess.run(['objcopy', '-O', 'pe-x86-64', '-R', '.note.GNU-stack', obj, target],
                   check=True, env=env)
    data = bytearray(target.read_bytes())
    # A primeira seção do COFF gerado pelo objcopy deve ser .text.
    name, size, code, table, count = unpack_from('<8s8xIII4xH', data, 20)
    if name.rstrip(b'\0') != b'.text' or not count or count != len(entries):
        raise ValueError('Seção .text inesperada na conversão ELF para COFF')
    for address, addend in entries:
        offset, _, kind = unpack_from('<IIH', data, table)
        if offset != address or offset + 4 > size or kind not in (2, 4):
            raise ValueError('Relocação COFF inesperada')
        # GNU objcopy pode manter o número 2 do tipo ELF. COFF exige 4 e
        # soma a partir da instrução seguinte. O adendo fica no próprio código.
        pack_into('<H', data, table + 8, 4)
        pack_into('<i', data, code + offset, addend + 4)
        table += 10
    target.write_bytes(data)
    return target


def build(dest):
    dest = dest.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    sysroot = subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip()
    linker = Path(sysroot) / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
    with TemporaryDirectory(prefix='objetos-', dir=dest) as tmp:
        env = dict(os.environ, TMPDIR=tmp, LC_ALL='C', SOURCE_DATE_EPOCH='0')

        def run(*args):
            subprocess.run(args, cwd=tmp, env=env, check=True)

        elf = FLAGS + ['-nostdlib', '-static', '-fno-pie', '-no-pie',
                       '-Wl,--build-id=none,-z,noexecstack,-z,max-page-size=4096,-s']
        run(*elf, HERE / 'linux.c', '-o', 'nativo.elf')
        for tag in ('invalida', 'nulo', 'limite'):
            run(*elf, '-D' + tag.upper(), HERE / 'falhas.c', '-o', tag + '.elf')
        run(*FLAGS, '-mabi=ms', '-fPIE', '-c', HERE / 'windows.c', '-o', 'windows.o')
        obj = coff(Path(tmp) / 'windows.o', env)
        link = [linker, '-flavor', 'link']
        run(*link, '/lib', '/machine:x64', '/out:kernel32.lib', f'/def:{HERE}/kernel32.def')
        run(*link, '/nodefaultlib', '/entry:inicio', '/subsystem:console', '/machine:x64',
            '/timestamp:0', '/out:nativo.exe', obj.name, 'kernel32.lib')
        for item in Path(tmp).iterdir():
            if item.suffix in ('.elf', '.exe'):
                item.chmod(0o644)
                item.replace(dest / item.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('destino', type=Path)
    build(parser.parse_args().destino)
