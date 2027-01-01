#!/usr/bin/env python3
"""Instala em destinos GPT VirtIO descartáveis e reinicia pelo disco, sem CD nem rede."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import math
from pathlib import Path
import re
from tempfile import TemporaryDirectory
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, event, expect, move, send_key, snapshot
from desktop_checks import settle
import personal_disk
from seven_disk import LAB_MIB, MIB, SECTOR

ISO = OUT / 'seven-genesis.iso'
SYSTEM = OUT / 'sistema-gpt.raw'
SIZE = LAB_MIB * MIB
MARK = 1024 * SECTOR
PARTIAL_END = 6 * MIB
SCENARIOS = ('vazio', 'ocupado', 'retomada', 'divergente')
FORMATS = ('elf', 'exe', 'apk')


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def prepare(disk, scenario):
    personal_disk.create_gpt(disk)
    require(disk.is_file() and disk.stat().st_size == SIZE, 'Destino GPT inválido')
    with disk.open('r+b') as target, SYSTEM.open('rb') as source:
        require(target.read(SECTOR) == personal_disk.gpt_marker(0), 'Marcador do LBA 0 inválido')
        target.seek(MARK)
        marker = target.read(SECTOR)
        require(marker == personal_disk.gpt_marker(1024), 'Marcador do LBA 1024 inválido')
        if scenario == 'ocupado':
            # Último byte do cabeçalho de reserva, bem depois da área do pool.
            source.seek(SIZE - 1)
            require(source.read(1) == b'\0', 'Fim da GPT inesperado')
            target.seek(SIZE - 1)
            target.write(b'\x7f')
        if scenario in ('retomada', 'divergente'):
            # Cópia interrompida antes de publicar o MBR. Preservar os dois
            # marcadores e copiar o estágio BIOS e o início da ESP, setor a setor.
            for start, end in ((SECTOR, MARK), (MARK + SECTOR, PARTIAL_END)):
                source.seek(start)
                target.seek(start)
                while start < end:
                    chunk = source.read(min(MIB, end - start))
                    require(chunk, 'Origem truncada durante a preparação')
                    target.write(chunk)
                    start += len(chunk)
            # Um byte diferente em um setor previamente copiado deve impedir
            # toda a instalação, mesmo quando a assinatura FAT32 continua válida.
            source.seek(3 * MIB)
            first = source.read(SECTOR)
            require(first[82:90] == b'FAT32   ', 'Início da ESP inesperado')
            if scenario == 'divergente':
                target.seek(3 * MIB + 67)
                target.write(bytes([first[67] ^ 1]))
    return marker


def verify_copy(disk, marker, scenario):
    # Comparação integral em fluxo para evitar manter duas imagens na RAM.
    require(disk.stat().st_size == SYSTEM.stat().st_size == SIZE, 'Tamanho GPT divergente')
    # O destino já continha os setores da cópia parcial e o marcador. Contar
    # somente os setores não nulos que faltavam, inclusive o MBR, publicado no fim.
    zero = bytes(SECTOR)
    writes = 0
    with SYSTEM.open('rb') as source, disk.open('rb') as target:
        for pos in range(0, SIZE, MIB):
            expected = source.read(MIB)
            actual = target.read(MIB)
            require(len(expected) == len(actual) == MIB, 'Leitura GPT incompleta')
            if scenario == 'retomada' and pos < PARTIAL_END:
                writes += int(pos == 0)
            elif expected != bytes(MIB):
                writes += sum(expected[i:i+SECTOR] != zero for i in range(0, MIB, SECTOR))
            if pos == 0:
                require(expected[MARK:MARK+SECTOR] == zero, 'A origem ocupa o LBA 1024')
                require(actual[MARK:MARK+SECTOR] == marker, 'O marcador no LBA 1024 mudou')
                expected = expected[:MARK] + marker + expected[MARK+SECTOR:]
            if actual != expected:
                offset = next(i for i, pair in enumerate(zip(actual, expected)) if pair[0] != pair[1])
                raise RuntimeError(f'Divergência no byte {pos + offset} (LBA {(pos + offset) // SECTOR})')
    return writes * SECTOR


def counters(send):
    rows = [r['stats'] for r in send('query-blockstats') if r.get('device') == 'personal']
    require(len(rows) == 1 and rows[0]['rd_bytes'] > 0, 'Destino VirtIO não lido')
    return {k: rows[0][k] for k in ('rd_bytes', 'wr_bytes', 'wr_operations', 'wr_highest_offset',
                                    'failed_wr_operations', 'invalid_wr_operations', 'unmap_operations')}


def no_writes(initial, current):
    require(all(current[k] == v for k, v in initial.items() if k != 'rd_bytes'),
            f'Houve tentativa de gravação indevida {initial} -> {current}')


def ring_percent(frame):
    """Mede o arco pela tela da VM de 1024 × 768, sem usar a serial."""
    # Cada ponto cobre 1% de uma volta no sentido horário, desde o topo.
    # Uma margem de um ponto é permitida na emenda e no brilho da ponta.
    lit = []
    for i in range(100):
        theta = (i + .5) * math.tau / 100
        x = 512 + round(168 * math.sin(theta))
        y = 256 - round(168 * math.cos(theta))
        lit.append(max(frame.getpixel((x, y))) > 185)
    size = sum(lit)
    if not all(lit[:max(0, size-1)]) or any(lit[size+1:-1]):
        return None
    return size


def await_result(record, offset, reject, timeout, started, capture):
    deadline = started + timeout
    captures = []
    sequence = [1] if reject else [1, 2, 3]
    last = 0
    expected = 'INSTALADOR recusado Destino contem outros dados' if reject else 'INSTALADOR concluido'
    while True:
        data = record.read_bytes()[offset:].decode(errors='replace').replace('\r', '')
        require('PANIC' not in data and 'ERRO' not in data, data)
        passes = [int(n) for n in re.findall(r'^INSTALADOR GPT etapa=(\d+)\n', data, re.M)]
        require(passes == sequence[:len(passes)], data)
        if re.search(r'^INSTALADOR (?:concluido|recusado[^\n]*)\n', data, re.M):
            require(expected + '\n' in data and passes == sequence, data)
            require(reject or captures == sequence,
                    f'Anel de progresso incompleto nas três etapas {captures}')
            return dict(etapas=passes, capturas_progresso=captures,
                        segundos_apos_clique=round(time.monotonic() - started, 3))
        if passes and passes[-1] not in captures and time.monotonic() - last >= .12:
            last = time.monotonic()
            if capture(passes[-1]):
                captures.append(passes[-1])
        require(time.monotonic() < deadline, f'Sem resultado do instalador em {timeout}s {data[-500:]}')
        time.sleep(.1)


def install(case, disk, folder, scenario, timeout):
    folder.mkdir(parents=True, exist_ok=True)
    marker = prepare(disk, scenario)
    before = sha(disk)
    reject = scenario in ('ocupado', 'divergente')
    stats = {}
    progress = {'arco_percentual_aproximado': {}}

    def test(send, tty, record, path, png, initial):
        x, y = initial.width // 2, initial.height // 2
        started = None

        def hit(u, v):
            nonlocal x, y, started
            move(send, 'x', u - x)
            move(send, 'y', v - y)
            x, y = u, v
            time.sleep(.12)
            offset = record.stat().st_size
            started = time.monotonic()
            # Em TCG sob carga, o host pode enviar a soltura antes de
            # o PS/2 amostrar a pressão. Aguardar o evento real do convidado.
            # Não repetir cliques, em especial a autorização de instalação.
            event(send, 'btn', button='left', down=True)
            try:
                expect(record, offset, f'CLIQUE {u} {v}')
            finally:
                event(send, 'btn', button='left', down=False)
            time.sleep(.10)
            return offset

        def shot(name):
            return settle(send, path, folder / (name + '.png'), initial.size)

        def keys(*codes):
            offset = record.stat().st_size
            for code in codes:
                send_key(send, code)
            return offset

        def unchanged(name):
            stats[name] = counters(send)
            no_writes(stats['menu'], stats[name])

        def capture(step):
            # Cada passagem pelo disco responde por um terço do arco.
            # Aguardar o avanço da própria etapa, pois a serial pode
            # antecipar o primeiro quadro desenhado na tela.
            frame = snapshot(send, path)
            percent = ring_percent(frame)
            if percent is None or not (100*(step-1)//3 + 4 <= percent < 100*step//3):
                return False
            frame.save(folder / f'progresso-{step}.png')
            progress['arco_percentual_aproximado'][step] = percent
            return True

        expect(record, 0, 'MIDIA v4 ')
        expect(record, 0, 'MIDIA instalador=true')
        expect(record, 0, 'INICIO disco=false sistema=false instalado=false laboratorio=false')
        expect(record, 0, 'INSTALADOR Menu')
        menu = initial.tobytes()
        stats['menu'] = counters(send)
        start = record.stat().st_size
        try:
            # Selecionar o disco deve levar diretamente ao aviso de confirmação.
            expect(record, hit(512, 558), 'INSTALADOR Destination')
            destination = shot('destino')
            require(changed(destination, menu) > 10000, 'Faltou a escolha do destino')
            hit(823, 577)  # Revisar instalação desabilitado até escolher o disco
            expect(record, hit(512, 365), 'INSTALADOR Selected')
            selected = shot('destino-selecionado')
            require(changed(selected, destination.tobytes()) > 10000,
                    'O disco selecionado não recebeu destaque')
            unchanged('destino')
            expect(record, hit(823, 577), 'INSTALADOR Choose')
            prompt = shot('autorizar')
            require(changed(prompt, selected.tobytes()) > 10000,
                    'Faltou a confirmação após selecionar o destino')
            unchanged('autorizar')
            expect(record, keys('esc'), 'INSTALADOR Selected')
            expect(record, keys('tab', 'tab', 'ret'), 'INSTALADOR Choose')
            hit(823, 577)  # desabilitado até marcar o aceite
            expect(record, hit(440, 500), 'INSTALADOR Confirm')
            expect(record, hit(300, 577), 'INSTALADOR Selected')
            expect(record, hit(823, 577), 'INSTALADOR Choose')
            # Voltar deve invalidar o aceite e recuperar o botão desabilitado.
            require(shot('voltar-ao-aviso').tobytes() == prompt.tobytes(),
                    'A autorização anterior permaneceu ativa')
            expect(record, keys('tab', 'spc'), 'INSTALADOR Confirm')
            expect(record, hit(180, 577), 'INSTALADOR Menu')
            send_key(send, 'esc')
            require(shot('cancelar').tobytes() == menu, 'Cancelar não restaurou o menu')
            unchanged('cancelar')
            require(sha(disk) == before, 'O cancelamento alterou o disco')

            if scenario == 'retomada':
                offset = keys('tab', 'tab', 'ret')
                expect(record, offset, 'INSTALADOR Recovery')
                expect(record, offset, 'RECUPERACAO midia=true destino=true sistema=false')
                require(changed(shot('retomar'), menu) > 10000, 'Faltou o diagnóstico da cópia')
                expect(record, hit(350, 508), 'INSTALADOR Destination')
                unchanged('recuperacao')
            else:
                expect(record, keys('tab', 'ret'), 'INSTALADOR Destination')
            expect(record, keys('tab', 'ret'), 'INSTALADOR Selected')
            expect(record, keys('tab', 'tab', 'ret'), 'INSTALADOR Choose')
            expect(record, hit(440, 500), 'INSTALADOR Confirm')
            confirm = shot('confirmar')
            require(changed(confirm, prompt.tobytes()) > 1000, 'Faltou a confirmação explícita')
            unchanged('confirmar')
            offset = hit(823, 577)
            expect(record, offset, 'INSTALADOR verificando')
            progress.update(await_result(record, offset, reject, timeout, started, capture))
            result = shot('recusa' if reject else 'concluido')
            # Título e explicação ficam em alturas diferentes na recusa e no
            # sucesso. O desaparecimento do aviso anterior não basta.
            bands = ((330, 389), (408, 440)) if reject else ((381, 435), (449, 485))
            for top, bottom in bands:
                box = (144, top, 880, bottom)
                text = result.crop(box)
                require(changed(text, confirm.crop(box).tobytes()) > 500
                        and sum(text.convert('L').histogram()[145:]) > 200,
                        f'Faltou o resultado visual da instalação em {box}')
            if reject:
                expect(record, hit(823, 577), 'INSTALADOR Menu')
                send_key(send, 'esc')
                require(shot('voltar').tobytes() == menu, 'A recusa não retornou ao menu')
            send('stop')
            stats['fim'] = counters(send)
            if reject:
                no_writes(stats['menu'], stats['fim'])
            else:
                require(stats['fim']['wr_bytes'] > stats['menu']['wr_bytes'], stats)
        finally:
            log = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(log, encoding='utf-8')
        for forbidden in ('PANIC', 'ERRO', 'JANELA ', 'DUPLO ', 'TERMINAL_', 'PERFIL salvo',
                          'INSTALADOR fechado'):
            require(forbidden not in log, log)
        require(log.count('INSTALADOR verificando') == 1 and
                log.count('INSTALADOR concluido') == int(not reject) and
                log.count('INSTALADOR recusado') == int(reject), log)

    row = run(ISO, case, folder, [], 'setup', personal=disk, attached=True, script=test)
    after = sha(disk)
    reads = stats['fim']['rd_bytes'] - stats['cancelar']['rd_bytes']
    writes = stats['fim']['wr_bytes'] - stats['cancelar']['wr_bytes']
    if reject:
        require(before == after, 'A recusa alterou o destino')
        if scenario == 'ocupado':
            require(reads >= SIZE, 'Faltou ler o fim do destino ocupado')
    else:
        require(reads >= 2 * SIZE, 'Faltou reler o destino após a cópia')
        expected = verify_copy(disk, marker, scenario)
        require(writes == expected, f'Foram escritos {writes} bytes. Esperados {expected}')
    row.update(bytes_lidos=reads, bytes_gravados=writes, **progress)
    row.update(cenario=scenario, recusado=reject, qmp=stats, antes_sha256=before,
               depois_sha256=after, marcador_lba1024_sha256=digest(marker))
    return row


def restart(case, disk, folder, checksum):
    folder.mkdir(parents=True, exist_ok=True)
    expected = [f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}' for ext in FORMATS]
    row = run(None, case, folder, expected, 'extra', disk=disk, disk_kind='zfs-virtio')
    name = row['caso']
    boot = (folder / (name + '.log')).read_text()
    require('MIDIA instalador=false' in boot and 'INSTALADOR Menu' not in boot and
            'bytes_residentes_apps=0' in boot and 'etiquetas=4' in boot and 'ZFS abertura=' not in boot,
            boot)
    log = (folder / (name + '-mouse.log')).read_text()
    opened = re.findall(r'ZFS abertura=teste\.(\w+) bytes=(\d+) setores=(\d+)', log)
    require(tuple(ext for ext, _, _ in opened) == FORMATS, log)
    for ext, count, reads in opened:
        require(int(count) > 0 and int(reads) > 0 and log.index('ZFS abertura=teste.' + ext)
                < log.index('DUPLO ' + ext), log)
    require(sha(disk) == checksum, 'O reinício alterou o disco')
    row.update(setores_ao_abrir={ext: int(n) for ext, _, n in opened}, disco_sha256=checksum)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUT / 'instalacao-gpt')
    parser.add_argument('--cenario', choices=SCENARIOS, action='append', help='repetível, padrão todos')
    parser.add_argument('--firmware', choices=['BIOS', 'UEFI'], help='padrão ambos')
    parser.add_argument('--timeout', type=int, default=600, help='limite em segundos após confirmar')
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    cases = [(*case[:4], 64 if case[0] == 'BIOS' else 128) for case in CASES[:2]
             if not args.firmware or case[0] == args.firmware]
    require(SYSTEM.is_file() and SYSTEM.stat().st_size == SIZE, 'Esperava sistema-gpt.raw de 500 MiB')
    original = sha(ISO), sha(SYSTEM)
    rows = []
    with ThreadPoolExecutor(max_workers=len(cases)) as jobs:
        for scenario in dict.fromkeys(args.cenario or SCENARIOS):
            def exercise(case):
                folder = output / scenario / case[0].lower()
                with TemporaryDirectory(prefix='genesis-gpt-') as temp:
                    disk = Path(temp) / 'destino.raw'
                    row = install(case, disk, folder, scenario, args.timeout)
                    if not row['recusado']:
                        row['reinicio'] = restart(case, disk, folder / 'sem-iso', row['depois_sha256'])
                    return row

            print(f'Cenário GPT {scenario}', flush=True)
            batch = list(jobs.map(exercise, cases))
            if len(batch) == 2:
                compare(batch)
                require(batch[0]['depois_sha256'] == batch[1]['depois_sha256'], 'Discos divergentes')
                if 'reinicio' in batch[0]:
                    compare([item['reinicio'] for item in batch])
            rows.extend(batch)
    require((sha(ISO), sha(SYSTEM)) == original, 'Alteração nas origens durante o teste')
    data = dict(iso_sha256=original[0], sistema_sha256=original[1], rede=False,
                transporte='VirtIO', capacidade_mib=LAB_MIB, testes=rows)
    (output / 'resultados.json').write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n',
                                            encoding='utf-8')
    print(f'{len(rows)} ensaios de instalação GPT e {sum("reinicio" in r for r in rows)} '
          'reinícios pelo disco concluídos.')


if __name__ == '__main__':
    main()
