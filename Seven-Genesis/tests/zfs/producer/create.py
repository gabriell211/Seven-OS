#!/usr/bin/env python3
"""Gera um disco de teste ZFS em QEMU sem montar discos no hospedeiro."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent


def sha(file):
    with file.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def fetch(line, cache):
    checksum, folder, item = line.split()
    if not re.fullmatch(r'pool/[-A-Za-z_0-9+./~]+\.deb', item) or folder not in ('base', 'zroot'):
        raise ValueError(item)
    file = Path(Path(item).name)
    if cache:
        shutil.copyfile(cache / file, file)
    else:
        subprocess.run(['curl', '--retry', '2', '-fsSL', 'https://deb.debian.org/debian/' + item,
                        '-o', file], check=True)
    if sha(file) != checksum:
        raise ValueError('Pacote divergente ' + str(file))
    return file, folder


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('destino', type=Path, help='Pasta nova em disco temporário')
    parser.add_argument('--origem', type=Path, default=Path.cwd(),
                        help='Raiz do código do Seven Genesis')
    parser.add_argument('--cache', type=Path, help='Diretório com os .deb já baixados')
    args = parser.parse_args()
    root = args.origem.resolve(strict=True)
    cache = args.cache.resolve(strict=True) if args.cache else None
    for system, ext in [('windows', 'exe'), ('linux', 'elf'), ('android', 'apk')]:
        if not (root / 'tests' / system / ('saida.' + ext)).is_file():
            raise FileNotFoundError(root)
    out = args.destino.resolve()
    if os.geteuid() == 0 or out.is_relative_to('/dev') or re.search(r'[^A-Za-z0-9_.+/-]', str(out)):
        raise ValueError('Use um usuário comum e um diretório novo fora de /dev sem espaços')
    out.mkdir(mode=0o700, exist_ok=False)
    os.chdir(out)
    os.environ.update(TMPDIR=str(out), ROOT=str(root))
    for name in ('compile', 'env', 'mkinit', 'vm', 'init.guest'):
        shutil.copyfile(HERE / name, name if name != 'init.guest' else 'init')
    with ThreadPoolExecutor(max_workers=4) as pool:
        lines = (HERE / 'packages.lock').read_text().splitlines()
        for file, folder in pool.map(lambda line: fetch(line, cache), lines):
            subprocess.run(['dpkg-deb', '-x', file, folder], check=True)
    for name in ('compile', 'mkinit'):
        subprocess.run(['bash', name], check=True)
    subprocess.run(['bash', 'vm', 'genesis'], check=True)
    subprocess.run(['bash', HERE / 'verify'], check=True)
    print(sha(out / 'genesis.raw'), out / 'genesis.raw')


if __name__ == '__main__':
    main()
