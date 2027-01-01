#!/usr/bin/env python3
"""Troca o destino da instalação entre dois discos VirtIO novos e verifica ambos."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory, TemporaryFile
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, event, expect, move, send_key, snapshot
from desktop_checks import settle
from setup_gpt_checks import (ISO, SYSTEM, SIZE, await_result, no_writes, prepare,
                              restart, ring_percent, sha, verify_copy)

DRIVES = ('personal', 'destino2')
SCENARIOS = ('vazio', 'divergente')


def counters(send):
    rows = {r['device']: r['stats'] for r in send('query-blockstats')
            if r.get('device') in DRIVES}
    require(set(rows) == set(DRIVES) and all(s['rd_bytes'] > 0 for s in rows.values()),
            'Os dois discos VirtIO precisam ser lidos')
    return [{k: rows[name][k] for k in ('rd_bytes', 'wr_bytes', 'wr_operations',
                                       'wr_highest_offset', 'failed_wr_operations',
                                       'invalid_wr_operations', 'unmap_operations')}
            for name in DRIVES]


def addresses(send, record):
    slots = {d['qdev_id']: f'{bus["bus"]:02x}:{d["slot"]:02x}.{d["function"]}'
             for bus in send('query-pci') for d in bus['devices']
             if d.get('qdev_id') in ('disco0', 'disco1')}
    require(len(set(slots.values())) == 2, 'Faltou um endereço PCI para os discos')
    pci = [slots[f'disco{i}'] for i in (0, 1)]
    for address in pci:
        expect(record, 0, f'PCI {address} 1af4:1042 virtio-blk')
    return pci


def probe_writes(stats):
    # Com dois destinos, OVMF pode repetir a sondagem do bloco inicial.
    # Conferir o endereço máximo, os bytes e a identidade de ambos os discos.
    for start in stats:
        require(start['wr_highest_offset'] <= 4096
                and start['wr_bytes'] == start['wr_operations'] * start['wr_highest_offset']
                and not any(start[k] for k in ('failed_wr_operations',
                                               'invalid_wr_operations', 'unmap_operations')),
                f'Gravação inesperada durante o boot {start}')


def restart_pair(case, drives, folder, checksums, pci, *, clones=False):
    """Distinguir o destino vazio de uma segunda instalação com os mesmos UUIDs."""
    folder.mkdir(parents=True, exist_ok=True)
    stats = {}
    if clones:
        drives = [drives[1], drives[1]]
        checksums = [checksums[1], checksums[1]]

    def test(send, tty, record, path, png, initial):
        expect(record, 0, 'MIDIA instalador=false')
        require(addresses(send, record) == pci, 'A ordem PCI mudou no reinício')
        stats['inicio'] = counters(send)
        probe_writes(stats['inicio'])
        offset = record.stat().st_size
        if clones:
            expect(record, 0, 'INSTALADOR origem ambigua')
            send_key(send, 'esc')
            expect(record, offset, 'INSTALADOR Menu')
            offset = record.stat().st_size
            send_key(send, 'tab')
            send_key(send, 'ret')
            expect(record, offset, 'INSTALADOR Unavailable')
            blocked = settle(send, path, folder/'bloqueado.png', initial.size)
            require(blocked.tobytes() == initial.tobytes(), 'O aviso de origem ambígua mudou')
        else:
            expect(record, 0, 'PERFIL disco secundario ignorado')
            expect(record, 0, 'PRIMEIRO etapa=boas-vindas')
            send_key(send, 'ret')
            expect(record, offset, 'PRIMEIRO etapa=regiao')
            region = settle(send, path, folder/'regiao.png', initial.size)
            require(changed(region, initial.tobytes()) > 10000, 'O assistente não avançou')
        send('stop')
        stats['fim'] = counters(send)
        for before, after in zip(stats['inicio'], stats['fim']):
            no_writes(before, after)
        log = record.read_bytes().decode(errors='replace').replace('\r', '')
        log = log[log.index('Seven Genesis\n'):]
        (folder/'interacao.log').write_text(log, encoding='utf-8')
        if clones:
            require([line for line in log.splitlines() if 'ERRO' in line] ==
                    ['PROBE virtio-blk ERRO segundo disco GPT'], log)
            require([line for line in log.splitlines() if line.startswith('PERFIL ')] ==
                    ['PERFIL temporario'], log)
            require(not any(s in log for s in ('PRIMEIRO ', 'INSTALADOR Destination',
                                               'INSTALADOR verificando', 'PANIC', 'JANELA ')), log)
        else:
            require(log.count('PERFIL disco secundario ignorado') == 1 and not any(
                    s in log for s in ('INSTALADOR Menu', 'PRIMEIRO restaurado ', 'ERRO', 'PANIC')), log)

    # As duas unidades precisam de FLUSH para que o kernel as reconheça como
    # destino disponível e sistema com diário gravável. Usar cópias sem nome.
    with TemporaryFile() as first, TemporaryFile() as installed:
        def hashes():
            values = []
            for stream in (first, installed):
                stream.seek(0)
                values.append(hashlib.file_digest(stream, 'sha256').hexdigest())
            return values

        zeros = bytes(1024 * 1024)
        for source, dest in zip(drives, (first, installed)):
            with source.open('rb') as stream:
                while chunk := stream.read(len(zeros)):
                    if chunk == zeros:
                        dest.seek(len(chunk), 1)
                    else:
                        dest.write(chunk)
            dest.truncate()
        before = hashes()
        require(before == checksums, 'Cópias anônimas divergentes antes de iniciar')
        profile = 'clones' if clones else 'first-run'
        row = run(None, case, folder, [], profile, personal=first, second_target=installed,
                  attached=True, disk_kind='zfs-pair', script=test)
        after = hashes()
        require(after == checksums == list(map(sha, drives)), 'Discos alterados no reinício duplo')
    row.update(disco_inicial=1, pci=pci, qmp=stats, antes_sha256=before, depois_sha256=after,
               etapas=['origem ambigua', 'Menu', 'Unavailable'] if clones else ['boas-vindas', 'regiao'])
    return row


def exercise(case, scenario, output, tmp):
    folder = output / scenario / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    drives = [tmp / f'disco-{i}.raw' for i in (0, 1)]
    prepare(drives[0], 'vazio')
    marker = prepare(drives[1], scenario)
    before = list(map(sha, drives))
    reject = scenario == 'divergente'
    stats, photos, result = {}, {}, {}

    def test(send, tty, record, path, png, initial):
        x, y = 512, 384

        def hit(u, v):
            nonlocal x, y
            move(send, 'x', u-x)
            move(send, 'y', v-y)
            x, y = u, v
            time.sleep(.12)
            start = record.stat().st_size
            event(send, 'btn', button='left', down=True)
            try:
                # Nunca repetir a confirmação por causa da latência do PS/2.
                expect(record, start, f'CLIQUE {u} {v}')
            finally:
                event(send, 'btn', button='left', down=False)
            time.sleep(.10)
            return start

        def keys(*codes):
            start = record.stat().st_size
            for code in codes:
                send_key(send, code)
            return start

        def shot(name):
            frame = settle(send, path, folder / (name + '.png'), initial.size)
            photos[name] = digest(frame.tobytes())
            return frame

        def unchanged(name):
            stats[name] = counters(send)
            for start, current in zip(stats['menu'], stats[name]):
                no_writes(start, current)

        def progress(step):
            frame = snapshot(send, path)
            pc = ring_percent(frame)
            if pc is None or not (100*(step-1)//3 + 4 <= pc < 100*step//3):
                return False
            frame.save(folder / f'progresso-{step}.png')
            return True

        expect(record, 0, 'MIDIA instalador=true')
        expect(record, 0, 'INICIO disco=false sistema=false instalado=false laboratorio=false')
        result['pci'] = addresses(send, record)
        stats['menu'] = counters(send)
        probe_writes(stats['menu'])
        require(list(map(sha, drives)) == before, 'Um disco mudou antes do menu')
        begin = record.stat().st_size
        try:
            expect(record, hit(512, 558), 'INSTALADOR Destination')
            empty = shot('destinos')
            offset = hit(512, 320)
            expect(record, offset, 'INSTALADOR destino=0')
            expect(record, offset, 'INSTALADOR Selected')
            first = shot('disco-0')
            require(changed(first, empty.tobytes()) > 10000, 'Disco 0 sem destaque')
            expect(record, keys('tab', 'tab', 'tab', 'ret'), 'INSTALADOR Choose')
            prompt0 = shot('aviso-0')
            expect(record, hit(440, 500), 'INSTALADOR Confirm')
            expect(record, hit(300, 577), 'INSTALADOR Selected')
            unchanged('voltar')

            # Selecionar o segundo destino pelo teclado e trocar novamente com o mouse.
            expect(record, keys('tab', 'tab', 'ret'), 'INSTALADOR destino=1')
            keyboard = shot('teclado-1')
            expect(record, hit(512, 320), 'INSTALADOR destino=0')
            expect(record, hit(512, 444), 'INSTALADOR destino=1')
            second = shot('disco-1')
            for center in (320, 444):
                box = (144, center-40, 880, center+40)
                require(changed(first.crop(box), second.crop(box).tobytes()) > 3000,
                        f'Cartão em y={center} sem troca de seleção')
                require(changed(keyboard.crop(box), second.crop(box).tobytes()) < 1500,
                        'A seleção pelo teclado diverge da seleção pelo mouse')
            expect(record, keys('tab', 'tab', 'tab', 'ret'), 'INSTALADOR Choose')
            prompt1 = shot('aviso-1')
            require(changed(prompt1, prompt0.tobytes()) > 30,
                    'O aviso não identificou a troca de disco')
            expect(record, keys('tab', 'spc'), 'INSTALADOR Confirm')
            confirm = shot('confirmar-1')
            require(changed(confirm, prompt1.tobytes()) > 1000,
                    'A autorização do primeiro disco foi reutilizada')
            unchanged('antes_da_acao')
            require(list(map(sha, drives)) == before, 'O disco mudou antes da autorização final')
            start = time.monotonic()
            offset = hit(823, 577)
            expect(record, offset, 'INSTALADOR verificando')
            result.update(await_result(record, offset, reject, 600, start, progress))
            final = shot('recusa' if reject else 'concluido')
            require(changed(final, confirm.tobytes()) > 10000, 'Faltou a resposta do instalador')
            send('stop')
            stats['fim'] = counters(send)
            no_writes(stats['menu'][0], stats['fim'][0])
            if reject:
                no_writes(stats['menu'][1], stats['fim'][1])
        finally:
            log = record.read_bytes()[begin:].decode(errors='replace').replace('\r', '')
            (folder/'interacao.log').write_text(log, encoding='utf-8')
        require(log.count('INSTALADOR verificando') == 1
                and log.count('INSTALADOR concluido') == int(not reject)
                and log.count('INSTALADOR recusado') == int(reject)
                and not any(s in log for s in ('ERRO', 'PANIC', 'JANELA ', 'TERMINAL_')), log)

    row = run(ISO, case, folder, [], 'setup', personal=drives[0], second_target=drives[1],
              attached=True, resolution=(1024, 768), script=test)
    after = list(map(sha, drives))
    require(before[0] == after[0], 'O instalador alterou o disco não selecionado')
    writes = [end['wr_bytes'] - start['wr_bytes'] for start, end in zip(stats['menu'], stats['fim'])]
    reads = [end['rd_bytes'] - start['rd_bytes'] for start, end in zip(stats['menu'], stats['fim'])]
    require(writes[0] == 0, 'Houve gravação no Disco 0')
    if reject:
        require(after == before and writes[1] == 0, 'A recusa alterou um dos discos')
    else:
        expected = verify_copy(drives[1], marker, scenario)
        require(reads[1] >= SIZE * 2 and writes[1] == expected > 0,
                f'Contadores divergentes no Disco 1 {reads} {writes}')
        row['reinicio'] = restart(case, drives[1], folder/'sem-iso', after[1])
        row['reinicio_duplo'] = restart_pair(case, drives, folder/'sem-iso-duplo', after,
                                              result['pci'])
        row['clones'] = restart_pair(case, drives, folder/'clones', after, result['pci'], clones=True)
    row.update(cenario=scenario, destino=1, recusado=reject, qmp=stats, capturas_rgb_sha256=photos,
               antes_sha256=before, depois_sha256=after, bytes_gravados_desde_menu=writes,
               bytes_lidos_desde_menu=reads, **result)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUT/'dois-discos')
    parser.add_argument('--cenario', choices=SCENARIOS)
    parser.add_argument('--firmware', choices=('BIOS', 'UEFI'))
    args = parser.parse_args()
    cases = [(*case[:4], 64 if case[0] == 'BIOS' else 128) for case in CASES[:2]
             if not args.firmware or case[0] == args.firmware]
    original = (sha(ISO), sha(SYSTEM))
    rows = []
    with ThreadPoolExecutor(max_workers=len(cases)) as pool:
        for scenario in ([args.cenario] if args.cenario else SCENARIOS):
            def test(case):
                with TemporaryDirectory(prefix='genesis-dupla-') as tmp:
                    return exercise(case, scenario, args.output, Path(tmp))

            print(f'Dois destinos, segundo disco {scenario}', flush=True)
            batch = list(pool.map(test, cases))
            if len(batch) == 2:
                compare(batch)
                # Os cartões exibem o endereço PCI, que muda entre pc e q35.
                for key in ('antes_sha256', 'depois_sha256', 'bytes_gravados_desde_menu'):
                    require(batch[0][key] == batch[1][key], f'Divergência entre firmwares em {key}')
                if 'reinicio' in batch[0]:
                    compare([item['reinicio'] for item in batch])
                    compare([item['reinicio_duplo'] for item in batch])
                    compare([item['clones'] for item in batch])
            rows.extend(batch)
    require((sha(ISO), sha(SYSTEM)) == original, 'A mídia original mudou durante a prova')
    data = dict(iso_sha256=original[0], sistema_sha256=original[1], rede=False, transporte='VirtIO',
                dispositivos=DRIVES, bytes_por_disco=SIZE, testes=rows)
    (args.output/'resultados.json').write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n',
                                               encoding='utf-8')
    reboots = sum(key in r for r in rows for key in ('reinicio', 'reinicio_duplo', 'clones'))
    print(f'{len(rows)} ensaios com dois discos e {reboots} reinícios.')


if __name__ == '__main__':
    main()
