#!/usr/bin/env python3
"""Prova de leitura sob demanda na VM, com e sem a mídia óptica."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

from check import OUT, ROOT, compare, require, run
from seven_disk import build, SECTOR

DEST = OUT / 'zfs'
ISO = OUT / 'seven-genesis.iso'
FIXTURE = ROOT / 'tests/zfs'
FORMATS = ['elf', 'exe', 'apk']


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def exercise(disk, transport, firmware, scenario):
    folder = DEST / scenario / transport
    folder.mkdir(parents=True, exist_ok=True)
    via = transport == 'virtio'
    ram = 128 if firmware == 'UEFI' else 64
    case = (firmware, 'q35' if via else 'pc', 'virtio-vga', True, ram)
    desktop = scenario == 'disco'
    expected = [f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}' for ext in FORMATS]
    result = run(ISO if scenario == 'midia' else None, case, folder, expected,
                 'extra' if desktop else 'setup', disk=disk,
                 disk_kind='zfs-virtio' if via else 'zfs',
                 script=None if desktop else lambda *_: None)
    name = result['caso']
    boot = (folder / (name + '.log')).read_text()
    require('laboratorio=false' in boot and 'ZFS abertura=' not in boot, boot)
    if scenario != 'danificado':
        require('bytes_residentes_apps=0' in boot and 'etiquetas=4' in boot, boot)
        sectors = int(re.search(r'Seven/Aplicativos total=3 setores=(\d+)', boot)[1])
        result['setores_zfs_ate_indice'] = sectors
    if desktop:
        actions = (folder / (name + '-mouse.log')).read_text()
        opened = re.findall(r'ZFS abertura=teste\.(\w+) bytes=(\d+) setores=(\d+)', actions)
        require([ext for ext, _, _ in opened] == FORMATS, actions)
        for ext, count, reads in opened:
            require(int(count) > 0 and int(reads) > 0 and actions.index('ZFS abertura=teste.' + ext)
                    < actions.index('DUPLO ' + ext), actions)
        result['leituras_ao_abrir'] = {ext: int(reads) for ext, _, reads in opened}
    else:
        require('INSTALADOR Menu' in boot and 'instalado=false' in boot and
                all(x not in boot for x in ('RELOGIO ', 'NATIVE ', 'DUPLO ', 'TERMINAL_')), boot)
        if scenario == 'danificado':
            require('GPT/ZFS REJEITADO' in boot and 'sistema=false' in boot, boot)
        elif scenario == 'midia':
            require('disco=false sistema=true' in boot, boot)
    result.update(transporte=transport, cenario=scenario)
    return result


def main():
    DEST.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='zfs-seven-') as temp:
        temp = Path(temp)
        pool = temp / 'genesis.raw'
        disk = temp / 'disco.raw'
        subprocess.run(['zstd', '-qd', FIXTURE / 'genesis.raw.zst', '-o', pool], check=True)
        require(digest(pool) == (FIXTURE / 'raw.sha256').read_text().split()[0], 'Pool divergente')
        plan = build(OUT / 'genesis.elf', pool, disk)
        slot = plan['particoes'][3]
        rows = []
        with ThreadPoolExecutor(2) as jobs:
            for scenario in ('disco', 'midia', 'danificado'):
                if scenario == 'danificado':
                    # Somente no arquivo descartável gerado acima. Corromper
                    # os nvlists sem alterar a GPT ou os carregadores.
                    with disk.open('r+b') as stream:
                        for offset in (0, 512, 262144-1024, 262144-512):
                            pos = (slot['inicio_lba'] + offset + 32) * SECTOR
                            stream.seek(pos)
                            byte = stream.read(1)[0]
                            stream.seek(pos)
                            stream.write(bytes([byte ^ 1]))
                before = digest(disk)
                if scenario != 'danificado':
                    require(before == plan['sha256'], 'Disco de partida divergente')
                for transport in ('ide', 'virtio'):
                    batch = [jobs.submit(exercise, disk, transport, fw, scenario)
                             for fw in ('BIOS', 'UEFI')]
                    results = [task.result() for task in batch]
                    compare(results)
                    rows.extend(results)
                require(digest(disk) == before, 'O conteúdo do disco de teste mudou')
        summary = dict(iso_sha256=digest(ISO), disco=plan, testes=rows)
        (DEST / 'resultados.json').write_text(json.dumps(summary, ensure_ascii=False, indent=2)
                                               + '\n', encoding='utf-8')
        print(f'{len(rows)} inicializações com disco GPT. BIOS e UEFI, IDE e VirtIO.')


if __name__ == '__main__':
    main()
