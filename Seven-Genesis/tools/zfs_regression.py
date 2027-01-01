#!/usr/bin/env python3
"""Confere custo do leitor em dois pools reais com a mesma instrumentação."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

from zfs_bench import ROOT, REF, digest


def check(flag, reason):
    if not flag:
        raise RuntimeError(reason)


def measure(source, second, output):
    data = subprocess.check_output([sys.executable, '-B', ROOT / 'tools/zfs_bench.py',
                                    '--fonte', source, '--disco', second])
    result = json.loads(data)
    output.write_bytes(data)
    return result


def main():
    path = Path(os.environ.get('GENESIS_OUT', ROOT / 'out')) / 'memoria'
    path.mkdir(exist_ok=True, parents=True)
    ref = REF / 'memoria'
    for line in (ref / 'SHA256SUMS').read_text().splitlines():
        sha, name = line.split()
        check(digest(REF / name) == sha, f'Referência alterada {name}')
    with tempfile.TemporaryDirectory(prefix='medida-seven-') as temp:
        tmp = Path(temp)
        original = tmp / 'base'
        original.mkdir()
        # Abrir exclusivamente as seis fontes conhecidas em diretório novo.
        with (tmp / 'base.tar').open('xb') as stream:
            subprocess.run(['zstd', '-dqc', ref / 'medida-fonte-base.tar.zst'],
                           stdout=stream, check=True)
        with tarfile.open(tmp / 'base.tar') as archive:
            for name in ['zfs.rs', *('zfs/' + n + '.rs' for n in ('block','dmu','gpt','label','zap'))]:
                member = archive.getmember(name)
                check(member.isfile() and member.size < 65536, 'Fonte inválida')
                archive.extract(member, original, filter='data')
        second = tmp / 'segundo.raw'
        subprocess.run(['zstd', '-qd', ref / 'medida-segundo.raw.zst', '-o', second], check=True)
        old = measure(original, second, path / 'antes.json')
        new = measure(ROOT / 'src', second, path / 'depois.json')
    for key in ('rustc', 'aplicativos_bytes', 'repeticoes_identicas'):
        check(old[key] == new[key], f'Parâmetro diferente {key}')
    check(len({v['sha256'] for v in new['volumes']}) == 2, 'Falta o segundo volume')
    for a, b in zip(old['volumes'], new['volumes'], strict=True):
        check(a['sha256'] == b['sha256'], 'Volume divergente')
        before, after = a['integral']['total'], b['integral']['total']
        for key in ('pico_bytes', 'pedidos_bytes', 'leituras', 'repetidas'):
            check(after[key] < before[key], f'Regressão de consumo em {key}')
        stream = b['demanda']['total']
        check(stream['pico_bytes'] <= 48 * 1024 and stream['indice_residente_bytes'] <= 4096,
              'Excedeu o orçamento dos volumes de teste')
        check(stream['leituras_antes_do_clique'] < stream['leituras'] <= before['leituras'],
              'Leituras inesperadas')
        for ext in ('elf', 'exe', 'apk'):
            step = b['demanda']['etapas']['teste.' + ext]
            check(step['leituras'] > 0 and step['fim_bytes'] == stream['indice_residente_bytes'],
                  'Retenção após a abertura de ' + ext)
        print(a['sha256'][:12], 'pico integral', before['pico_bytes'], '→', after['pico_bytes'],
              'bytes, setores', before['leituras'], '→', after['leituras'])


if __name__ == '__main__':
    main()
