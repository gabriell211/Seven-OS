#!/usr/bin/env python3
"""Prova de leitura sob demanda na VM, com e sem a mídia óptica."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import struct
import zlib
import subprocess
import tempfile

from check import OUT, ROOT, compare, require, run
from seven_disk import build, SECTOR
from first_run_checks import PIN, ITERATIONS, require_locked, type_pin, wait_pin
from personal_disk import gpt_marker
from console_checks import send_key
from desktop_checks import settle

DEST = OUT / 'zfs'
ISO = OUT / 'seven-genesis.iso'
FIXTURE = ROOT / 'tests/zfs'
FORMATS = ['elf', 'exe', 'apk']


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def test_account(disk, plan):
    """Adicionar a conta apenas à cópia recém-gerada no diretório temporário."""
    require(digest(disk) == plan['sha256'], 'Origem do ensaio divergente')
    body = bytearray(1024)
    body[:9] = b'S7PREF03\x04'
    body[9:39] = bytes([0, 0, 0, 60, 0, 100]) * 5
    body[39:45] = b'\xffSeven'
    body[88:104] = b'GenesisTesteZFS!'
    body[104:136] = hashlib.pbkdf2_hmac('sha256', PIN.encode(), body[88:104], ITERATIONS)
    header = bytearray(SECTOR)
    struct.pack_into('<16sQII', header, 0, b'GENESIS-SETUP-V1', 1, 136, zlib.crc32(body))
    struct.pack_into('<I', header, 508, zlib.crc32(header[:508]))
    with disk.open('r+b') as stream:
        stream.seek(1024 * SECTOR)
        require(stream.read(7 * SECTOR) == bytes(7 * SECTOR), 'Perfil preexistente')
        stream.seek(1024 * SECTOR)
        stream.write(gpt_marker(1024) + header + body)
    plan['modelo_sha256'] = plan['sha256']
    plan['sha256'] = digest(disk)


def unlock(send, tty, record, path, png, initial):
    require_locked(record)
    type_pin(send)
    offset = record.stat().st_size
    send_key(send, 'ret')
    wait_pin(record, offset, 'PRIMEIRO desbloqueado')
    settle(send, path, png.with_stem(png.stem + '-mesa'))


def exercise(disk, transport, firmware, scenario):
    folder = DEST / scenario / transport
    folder.mkdir(parents=True, exist_ok=True)
    via = transport == 'virtio'
    ram = 128 if firmware == 'UEFI' else 64
    case = (firmware, 'q35' if via else 'pc', 'virtio-vga', True, ram)
    desktop = scenario == 'disco'
    expected = [f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}' for ext in FORMATS]
    result = run(ISO if scenario == 'midia' else None, case, folder, expected,
                 'restored' if desktop else 'setup', disk=disk, gui=unlock if desktop else None,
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
        test_account(disk, plan)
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
