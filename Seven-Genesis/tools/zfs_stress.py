#!/usr/bin/env python3
"""Mantém a mesma sessão e abre as oito páginas de arquivos ZFS."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time

from check import OUT, ROOT, require, run
from console_checks import click, expect, move, send_key
from desktop_checks import settle
from seven_disk import build
from zfs_checks import digest, test_account, unlock

DEST = OUT / 'carga'
REF = ROOT / 'tests/zfs/carga'


def exercise(fw, disk):
    ram = 64 if fw == 'BIOS' else 128
    case = (fw, 'q35', 'virtio-vga', True, ram)
    io = []
    def stats(send):
        counters = [row['stats'] for row in send('query-blockstats') if row.get('device') == 'seven']
        require(len(counters) == 1, 'Disco de teste ausente')
        return counters[0]

    def session(send, tty, record, path, png, initial):
        start = record.stat().st_size
        expect(record, 0, 'bytes_residentes_apps=0')
        require('ZFS abertura=' not in record.read_text(errors='replace'), 'Leitura antecipada')
        move(send, 'x', 940-512)
        y = 384
        try:
            for page in range(8):
                for ext, target in [('elf',233), ('exe',361), ('apk',489)]:
                    move(send, 'y', target-y)
                    y = target
                    time.sleep(.17)
                    offset = record.stat().st_size
                    click(send)
                    first = expect(record, offset, f'CLIQUE 940 {target}')
                    require('ZFS abertura=' not in first and 'DUPLO ' not in first, first)
                    previous = stats(send)
                    click(send)
                    expected = f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}'
                    until = time.monotonic() + 35
                    while True:
                        result = record.read_bytes()[offset:].decode(errors='replace')
                        if expected in result:
                            break
                        require('REJEITADO' not in result and 'PANIC' not in result
                                and time.monotonic()<until, result)
                        time.sleep(.05)
                    after = stats(send)
                    matched = re.search(r'ZFS abertura=(\S+) bytes=(\d+) setores=(\d+)', result)
                    require(matched, result)
                    amount, ops = [after[key] - previous[key] for key in ('rd_bytes','rd_operations')]
                    require(0 < ops <= int(matched[3]) and amount == int(matched[3]) * 512,
                            f'Leituras QMP divergentes {ops} {amount} {matched[3]}')
                    for key in ('failed_rd_operations','wr_operations','invalid_rd_operations'):
                        require(after[key] == previous[key], f'Operação inesperada {key}')
                    io.append(dict(arquivo=matched[1], bytes=amount, operacoes=ops, setores=int(matched[3])))
                    if ext == 'elf' and page in (0,7):
                        settle(send, path, png.with_stem(png.stem+f'-pagina-{page+1}'))
                    send_key(send, 'esc')
                    expect(record, offset, 'PAINEL_FECHADO')
                offset = record.stat().st_size
                send_key(send, 'spc')
                expect(record, offset, f'PAGINA {(page+1)%8+1}/8')
        finally:
            log = record.read_bytes()[start:].decode(errors='replace').replace('\r','')
            png.with_suffix('.acoes.log').write_text(log, encoding='utf-8')
        names = re.findall(r'ZFS abertura=(\S+) bytes=(\d+) setores=(\d+)', log)
        require(len(names)==24 and log.count('DUPLO ')==24 and log.count('CLIQUE ')==48, log)
        expected = {f'app{i}.{ext}' for i in range(8) for ext in ('elf','exe','apk')}
        require({name for name, _, _ in names}==expected, names)
        require(all(int(sectors)>0 and (not name.endswith('.elf') or int(size)==3*1024*1024)
                    for name,size,sectors in names), names)

    case_info = run(None, case, DEST, [], 'restored', gui=unlock, disk=disk, disk_kind='zfs-virtio',
                    zfs_files=24, script=session)
    return dict(case_info, duplos_cliques=24, paginas=8, bytes_elf=8*3*1024*1024, leituras_qmp=io)


def main():
    DEST.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix='carga-seven-') as folder:
        disk = Path(folder)/'disco.raw'
        pool = Path(folder)/'pool.raw'
        source, = REF.glob('*.raw.zst')
        subprocess.run(['zstd', '-qd', source, '-o', pool], check=True)
        require(digest(pool)==(REF/'raw.sha256').read_text().split()[0], 'Pool de carga divergente')
        plan = build(OUT / 'genesis.elf', pool, disk)
        test_account(disk, plan)
        with ThreadPoolExecutor(2) as jobs:
            rows = list(jobs.map(lambda fw: exercise(fw, disk), ('BIOS','UEFI')))
        require(plan['sha256']==digest(disk), 'O disco mudou durante a prova')
        report = dict(disco=plan, testes=rows)
        (DEST/'resultados.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',
                                           encoding='utf-8')


if __name__ == '__main__':
    main()
