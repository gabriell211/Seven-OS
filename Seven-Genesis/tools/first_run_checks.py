#!/usr/bin/env python3
"""Instala e confere os ajustes em quatro inicializações do mesmo disco descartável."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
import time
import zlib

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, expect, mouse, send_key
from desktop_checks import settle
from personal_disk import GPT_SIZE, gpt_marker
from seven_disk import MIB, SECTOR
from setup_gpt_checks import install, sha, ISO

SYSTEM = OUT / 'sistema-gpt.raw'
MARK = 1024 * SECTOR
START = 1025 * SECTOR
END = 1031 * SECTOR
PREFS = 'br=true contraste=false tema=1'
SAMPLE = 'Gabriel França'.encode('utf-8')
PREFS_SIZE = 136
PIN = '0372'
WRONG_PIN = '0495'
ITERATIONS = 600_000


def type_pin(send, digits=PIN):
    for digit in digits:
        send_key(send, digit)


def public_log(record, start=0):
    data = record.read_bytes()[start:]
    require(not any(secret in data for secret in (PIN.encode(), WRONG_PIN.encode(), SAMPLE)),
            'Dados pessoais expostos na serial')
    return data


def wait_pin(record, offset, event):
    # A derivação do verificador sob emulação TCG pode ultrapassar a espera
    # padrão da serial. Nunca reenviar a ação para contornar a latência.
    deadline = time.monotonic() + 45
    while True:
        section = public_log(record, offset)
        require(b'PANIC' not in section and b'PRIMEIRO falha=' not in section,
                'Falha no processamento do PIN')
        if event.encode() in section:
            return
        require(time.monotonic() < deadline, f'Tempo esgotado aguardando {event}')
        time.sleep(.05)


def require_locked(record):
    require(not any(marker in record.read_bytes() for marker in
                    (b'RELOGIO ', b'JANELA ', b'TERMINAL_', b'DUPLO ', b'PRIMEIRO desbloqueado')),
            'Sessão iniciada sem autorização')


def source_sha():
    require(SYSTEM.is_file() and SYSTEM.stat().st_size == GPT_SIZE, 'Esperava uma GPT de 500 MiB')
    with SYSTEM.open('rb') as src:
        return hashlib.file_digest(src, 'sha256').hexdigest()


def verify_disk(disk):
    """Conferir todos os bytes e enumerar exatamente os setores do diário que mudaram."""
    require(os.fstat(disk.fileno()).st_size == GPT_SIZE, 'Capacidade alterada pela VM')
    modified = []
    checksum = hashlib.sha256()
    with SYSTEM.open('rb') as src:
        for pos in range(0, GPT_SIZE, MIB):
            expected = src.read(MIB)
            actual = os.pread(disk.fileno(), MIB, pos)
            require(len(actual) == len(expected) == MIB, 'Leitura incompleta da cópia instalada')
            checksum.update(actual)
            if pos == 0:
                modified = [i // SECTOR for i in range(START, END, SECTOR)
                            if actual[i:i+SECTOR] != expected[i:i+SECTOR]]
                expected = expected[:MARK] + gpt_marker(1024) + actual[START:END] + expected[END:]
            require(actual == expected, f'Gravação fora do diário a partir do byte {pos}')
    return dict(sha256=checksum.hexdigest(), setores_alterados=modified)


def journal(disk, interrupted):
    # O diário guarda o perfil local, o sal e o verificador. Nenhuma
    # tentativa deve introduzir os dígitos do PIN em texto simples.
    raw = os.pread(disk.fileno(), END - START, START)
    require(all(code.encode() not in raw for code in (PIN, WRONG_PIN)), 'PIN exposto no diário')
    header, body = raw[:SECTOR], raw[SECTOR:3*SECTOR]
    # O caso interrompido recebeu só o início dos dados do segundo registro.
    pending = bytearray(3*SECTOR)
    if interrupted:
        pending[SECTOR:SECTOR+8] = b'S7PREF03'
    require(raw[3*SECTOR:] == pending, 'Segundo registro inesperado')
    expected = bytearray(SECTOR)
    struct.pack_into('<16sQII', expected, 0, b'GENESIS-SETUP-V1', 1, PREFS_SIZE, zlib.crc32(body))
    struct.pack_into('<I', expected, 508, zlib.crc32(expected[:508]))
    require(header == expected, 'Cabeçalho ou CRC inválido no diário de ajustes')
    require(body[:8] == b'S7PREF03' and (body[8] & 6) == 4 and body[9] == 1
            and body[40:88] == SAMPLE.ljust(48, b'\0')
            and not any(body[PREFS_SIZE:]), 'Ajustes, apelido ou preenchimento divergentes')
    salt = body[88:104]
    require(any(salt) and body[104:136] == hashlib.pbkdf2_hmac(
        'sha256', PIN.encode('ascii'), salt, ITERATIONS, dklen=32),
        'O verificador não corresponde ao PIN cadastrado')
    return dict(geracao=1, bytes=PREFS_SIZE, nome_abnt2=True, tema=body[9], br=bool(body[8] & 4),
                contraste=bool(body[8] & 2), algoritmo='PBKDF2-HMAC-SHA256', iteracoes=ITERATIONS,
                sal_sha256=digest(salt), perfil_sha256=digest(body[:88]), crc32=f'{zlib.crc32(body):08x}')


def compare_profiles(rows):
    # Duas instalações têm perfis idênticos, mas sais independentes. O CRC
    # inclui o verificador e é conferido byte a byte em journal().
    compare(rows)
    a, b = rows
    require(a['disco']['setores_alterados'] == b['disco']['setores_alterados'],
            'Setores diferentes entre as instalações')
    require(a['ajustes']['perfil_sha256'] == b['ajustes']['perfil_sha256'],
            'Perfis divergentes entre os firmwares')
    require(a['ajustes']['sal_sha256'] != b['ajustes']['sal_sha256'],
            'Duas instalações receberam o mesmo sal')
    def comparable(row):
        shots = row['capturas'].copy()
        if 'sistema' in shots:
            shots['sistema'] = row['sistema_sem_firmware']
        return shots
    require(comparable(a) == comparable(b), 'Telas divergentes entre os firmwares')


def writes(send, baseline, bios_ro):
    stats = [r['stats'] for r in send('query-blockstats') if r.get('device') == 'seven']
    require(len(stats) == 1 and stats[0]['rd_bytes'] > 0, 'A GPT não foi consultada')
    row = stats[0]
    require(not any(row[k] for k in ('invalid_wr_operations', 'unmap_operations',
                                      'failed_flush_operations', 'failed_rd_operations')), stats)
    # O boot BIOS tenta gravar o primeiro setor antes de GENESIS_READY.
    # Registrar a tentativa anterior, mas nenhuma adicional é admissível.
    failures = baseline.setdefault('falhas_anteriores', row['failed_wr_operations'])
    require(failures == row['failed_wr_operations'] and
            (not failures or (bios_ro and failures == 1 and row['wr_highest_offset'] == SECTOR)),
            stats)
    if bios_ro:
        require(row['wr_bytes'] == 0, stats)
    return stats[0]['wr_bytes']


def boot(case, disk, output, phase):
    first = phase == 'primeiro-acesso'
    locked = phase in ('somente-leitura', 'interrompido')
    folder = output / case[0].lower() / phase
    folder.mkdir(parents=True, exist_ok=True)
    photos = {}
    system = {}
    stats = {}

    def test(send, tty, record, path, png, initial):
        start = record.stat().st_size
        def written():
            return writes(send, stats, case[0] == 'BIOS' and phase == 'somente-leitura')

        stats['inicio'] = written()

        def key(code, event):
            offset = record.stat().st_size
            send_key(send, code)
            if event.startswith(('PRIMEIRO etapa=acessibilidade', 'PRIMEIRO pin ',
                                 'PRIMEIRO desbloqueado', 'PRIMEIRO salvo ')):
                wait_pin(record, offset, event)
            else:
                expect(record, offset, event)

        def shot(name):
            frame = settle(send, path, folder / (name + '.png'), initial.size)
            photos[name] = digest(frame.tobytes())
            return frame

        def step(name, code='ret'):
            key(code, 'PRIMEIRO etapa=' + name)
            return shot(name)

        expect(record, 0, 'MIDIA instalador=false')
        expect(record, 0, 'INICIO disco=true sistema=true instalado=true laboratorio=false')
        try:
            if first:
                expect(record, 0, 'PRIMEIRO etapa=boas-vindas')
                send_key(send, 'f4')
                require(shot('boas-vindas').tobytes() == initial.tobytes(), 'F4 saiu das boas-vindas')
                region = step('regiao')
                send_key(send, 'ret')
                require(changed(shot('nome-vazio'), region.tobytes()) > 50,
                        'Faltou o aviso de nome em branco')
                for code in ('tab', 'ret'):
                    send_key(send, code)
                shot('idioma')
                for code in ('ret', 'ret', 'down'):
                    send_key(send, code)
                shot('teclado')
                key('ret', 'PRIMEIRO br=false')
                require(changed(shot('teclado-alternativo'), region.tobytes()) > 50,
                        'A opção de teclado não mudou')
                for code in ('tab', 'tab', 'ret', 'up'):
                    send_key(send, code)
                key('ret', 'PRIMEIRO br=true')
                send_key(send, 'shift', 'g')
                for code in 'abriel':
                    send_key(send, code)
                named = shot('primeiro-acesso')
                x, y = initial.width // 2 - 246, initial.height // 2 - 24
                avatar = (x-72, y-72, x+72, y+72)
                require(changed(named.crop(avatar), region.crop(avatar).tobytes()) > 250,
                        'A inicial não apareceu no avatar')
                send_key(send, 'spc')
                send_key(send, 'shift', 'f')
                for code in ('r', 'a', 'n', 'semicolon', 'x', 'backspace', 'a'):
                    send_key(send, code)
                profile = shot('nome-abnt2')
                step('pin')
                key('esc', 'PRIMEIRO etapa=regiao')
                require(shot('retorno-ao-perfil').tobytes() == profile.tobytes(),
                        'Voltar descartou o nome digitado')
                empty_pin = step('pin')
                type_pin(send)
                send_key(send, 'tab')
                type_pin(send, WRONG_PIN)
                masked = shot('pin-mascarado')
                require(changed(masked, empty_pin.tobytes()) > 50, 'Os campos de PIN não reagiram')
                send_key(send, 'ret')
                mismatch = shot('pin-divergente')
                require(changed(mismatch, masked.tobytes()) > 50 and
                        b'PRIMEIRO etapa=acessibilidade' not in public_log(record, start),
                        'A confirmação divergente foi aceita ou não exibiu erro')
                require(written() == stats['inicio'], 'A divergência gravou dados no disco')
                type_pin(send)
                send_key(send, 'ret')
                type_pin(send)
                corrected = shot('pin-confirmado')
                fields = (452, 352, 878, 496)
                require(corrected.crop(fields).tobytes() == masked.crop(fields).tobytes(),
                        'Dígitos diferentes ficaram distinguíveis nos campos de PIN')
                accessibility = step('acessibilidade')
                key('spc', 'PRIMEIRO contraste=true')
                require(changed(shot('alto-contraste'), accessibility.tobytes()) > 50,
                        'A escolha de contraste não apareceu')
                key('spc', 'PRIMEIRO contraste=false')
                dark = step('aparencia')
                key('tab', 'PRIMEIRO tema=1')
                light = shot('claro')
                require(changed(light, dark.tobytes()) > 50, 'A escolha de tema não apareceu')
                key('esc', 'PRIMEIRO etapa=acessibilidade')
                key('ret', 'PRIMEIRO etapa=aparencia')
                require(shot('tema-ao-voltar').tobytes() == light.tobytes(),
                        'Voltar descartou a escolha do tema')
                step('resumo')
                stages = ['boas-vindas', 'regiao', 'pin', 'acessibilidade', 'aparencia', 'resumo']
                require(len({photos[k] for k in stages}) == len(stages), 'Etapas visuais repetidas')
                pre = record.read_bytes()
                require(all(x not in pre for x in (b'JANELA ', b'DUPLO ', b'TERMINAL_', b'RELOGIO ',
                                                   b'PRIMEIRO salvo')),
                        'O assistente deu acesso antecipado à sessão ou gravou sem confirmação')
                stats['resumo'] = written()
                require(stats['resumo'] == stats['inicio'], 'Gravação antes de confirmar o resumo')
                key('ret', 'PRIMEIRO salvo ' + PREFS)
            else:
                expect(record, 0, 'PRIMEIRO restaurado ' + PREFS +
                       (' somente_leitura=true' if locked else ' somente_leitura=false'))
                expect(record, 0, 'PRIMEIRO etapa=desbloqueio')
                send_key(send, 'f4')
                lock = shot('desbloqueio')
                require_locked(record)
                if phase == 'reinicio':
                    type_pin(send, WRONG_PIN)
                    key('ret', 'PRIMEIRO pin incorreto')
                    require(changed(shot('pin-incorreto'), lock.tobytes()) > 50,
                            'O PIN incorreto não exibiu aviso')
                    require_locked(record)
                type_pin(send)
                require_locked(record)
                require(written() == stats['inicio'], 'Escrita antes do desbloqueio')
                key('ret', 'PRIMEIRO desbloqueado')

            expect(record, 0, 'RELOGIO 10:07')
            desktop = shot('mesa')
            require(changed(desktop, initial.tobytes()) > 10000, 'Faltou a área de trabalho')
            key('f4', 'JANELA Notas')
            note = shot('notas').convert('RGB')
            require(changed(note, desktop.tobytes()) > 10000, 'F4 não abriu Notas')
            # O rodapé identifica Seven Dados ou Só leitura. O botão Salvar
            # só aparece no disco gravável. Conferir o rótulo pixel a pixel.
            status = (218, 512, 307, 532)
            labels = {
                False: '4287017fae254754e48920fe46f27d39ac8cc74dcfb75ac6a69b2a96fa51b5f8',
                True: '65172da802b20ceb997b82fb535bdaa5a119f8d810dc5954402ef0fc993f8cea',
            }
            require(digest(note.crop(status).tobytes()) == labels[locked], 'Estado do disco incorreto')
            note.paste((0, 0, 0), status)
            button = (557, 507, 643, 540)
            system['salvar'] = digest(note.crop(button).tobytes())
            note.paste((0, 0, 0), button)
            system['notas_sem_controles'] = digest(note.tobytes())
            key('esc', 'FECHAR Notas')
            key('f6', 'JANELA Ajustes')
            shot('perfil-local')
            if locked:
                key('1', 'CONFIG pagina=1')
                # A tela de 1024 × 768 identifica o firmware na linha Inicialização.
                # Verificar o texto separadamente e comparar todo o resto da tela.
                frame = shot('sistema').convert('RGB')
                label = (920, 264, 960, 282)
                expected = {
                    'BIOS': '522699eb4a02565b4b119421933d9826a1244a950075a12fb478942067a2ce79',
                    'UEFI': 'f582a7afb4686dfa50c0b12d1f7c10d271795cd882f350461cc856feed603994',
                }
                require(digest(frame.crop(label).tobytes()) == expected[case[0]],
                        f'Identificação incorreta de {case[0]} em Sistema')
                frame.paste((0, 0, 0), label)
                system['sistema_sem_firmware'] = digest(frame.tobytes())
                key('c', 'CONTRASTE ativo=true')
                key('esc', 'FECHAR Ajustes')
                require(changed(shot('contraste-na-sessao'), desktop.tobytes()) > 1000,
                        'A escolha de contraste não foi aplicada à sessão')
            else:
                key('esc', 'FECHAR Ajustes')
            if phase == 'reinicio':
                # Abrir a partir da instalação com perfil já autenticado, sem CD.
                # O teste de mouse exige seis cliques e verifica os três retornos.
                offset = record.stat().st_size
                mouse(send, record, path, folder / 'aplicativos.png',
                      desktop.tobytes(), [], initial.size)
                trace = public_log(record, offset).decode(errors='replace')
                for ext in ('elf', 'exe', 'apk'):
                    source = f'ZFS abertura=teste.{ext} '
                    result = f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}'
                    require(trace.count(source) == trace.count(result) == 1
                            and trace.index(source) < trace.index(result),
                            f'Faltou a execução de {ext} a partir da base instalada')
                system['duplos_cliques'] = 3
            send('stop')
            stats['fim'] = written()
            require(stats['fim'] - stats['inicio'] == (3 * SECTOR if first else 0),
                    f'Quantidade de bytes escritos inesperada {stats}')
        finally:
            log = public_log(record).decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(
                public_log(record, start).decode(errors='replace').replace('\r', ''), encoding='utf-8')
        require(all(x not in log for x in ('INSTALADOR Menu', 'PANIC', 'ERRO', 'REJEITADO')), log)
        require(log.count('PRIMEIRO salvo ') == int(first) and
                log.count('PRIMEIRO restaurado ') == int(not first) and
                log.count('PRIMEIRO pin incorreto') == int(phase == 'reinicio'), log)
        if not first:
            require(log.count('PRIMEIRO etapa=') == log.count('PRIMEIRO etapa=desbloqueio') == 1 and
                    log.count('PRIMEIRO desbloqueado') == 1 and
                    log.index('PRIMEIRO desbloqueado') < log.index('RELOGIO '),
                    'A sessão abriu fora da sequência de desbloqueio')

    row = run(None, case, folder, [], 'first-run' if first else 'restored', disk=disk,
              disk_kind='zfs-setup-ro' if phase == 'somente-leitura' else 'zfs-setup', script=test)
    row.update(system)
    row.update(capturas=photos, qmp_bytes_gravados=stats, disco=verify_disk(disk), ajustes=journal(disk, phase == 'interrompido'), somente_leitura=locked)
    return row


def exercise(case, output):
    # Manter o mesmo descritor após o encerramento do instalador. Antes
    # de expor a GPT ao próximo boot, o diretório temporário é fechado.
    with TemporaryDirectory(prefix='genesis-inicio-') as tmp:
        path = Path(tmp)/'destino.raw'
        setup = install(case, path, output/case[0].lower()/'instalacao', 'vazio', 600)
        handle = path.open('r+b')
    with handle as disk:
        before = verify_disk(disk)
        require(before['sha256'] == setup['depois_sha256'] and not before['setores_alterados'],
                'O diário deve começar vazio no mesmo disco instalado')
        first = boot(case, disk, output, 'primeiro-acesso')
        require(first['disco']['setores_alterados'] == [1025, 1026], 'O diário não foi salvo')
        second = boot(case, disk, output, 'reinicio')
        ro = boot(case, disk, output, 'somente-leitura')
        require(first['disco'] == second['disco'] == ro['disco'], 'O reinício alterou os dados')
        # Simular a interrupção da geração 2 antes de publicar o cabeçalho.
        require(os.pwrite(disk.fileno(), b'S7PREF03', START + 4*SECTOR) == 8, 'Falha na simulação')
        interrupted = verify_disk(disk)
        require(interrupted['setores_alterados'] == [1025, 1026, 1029], 'Interrupção inválida')
        recovered = boot(case, disk, output, 'interrompido')
        require(interrupted == recovered['disco'], 'Reescrita indevida da cópia incompleta')
        require(first['ajustes'] == second['ajustes'] == ro['ajustes'] == recovered['ajustes'],
                'Perfil ou verificador diferentes no mesmo disco após reiniciar')
        require(first['capturas']['notas'] == second['capturas']['notas']
                and first['salvar'] != ro['salvar']
                and ro['capturas']['notas'] == recovered['capturas']['notas']
                and all(first['notas_sem_controles'] == row['notas_sem_controles']
                        for row in (second, ro, recovered)), 'A aparência de notas não persistiu')
        for shot in ('mesa', 'perfil-local'):
            require(all(first['capturas'][shot] == row['capturas'][shot]
                        for row in (second, ro, recovered)), f'A aparência de {shot} não persistiu')
    return dict(instalacao=setup, antes=before, primeiro=first, reinicio=second, leitura=ro,
                interrupcao=interrupted, recuperado=recovered)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUT / 'primeiro-acesso')
    parser.add_argument('--firmware', choices=['BIOS', 'UEFI'], help='padrão ambos')
    args = parser.parse_args()
    output = args.output.resolve()
    cases = [(*case[:4], 64 if case[0] == 'BIOS' else 128) for case in CASES[:2]
             if not args.firmware or case[0] == args.firmware]
    original, iso_digest = source_sha(), sha(ISO)
    with ThreadPoolExecutor(len(cases)) as jobs:
        results = list(jobs.map(lambda case: exercise(case, output), cases))
    if len(results) == 2:
        compare([row['instalacao'] for row in results])
        require(results[0]['antes'] == results[1]['antes'], 'GPTs iniciais divergentes')
        for phase in ('primeiro', 'reinicio', 'leitura', 'recuperado'):
            compare_profiles([row[phase] for row in results])
    require(original == source_sha(), 'O arquivo original da GPT mudou')
    require(iso_digest == sha(ISO), 'ISO alterada durante o teste')
    report = dict(sistema_sha256=original, rede=False, iso_sha256=iso_digest, iso_apos_instalar=False, testes=results)
    (output / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n',
                                            encoding='utf-8')
    print(f'{len(results)} instalações, {len(results)} primeiros acessos e {3*len(results)} reinícios validados.')


if __name__ == '__main__':
    main()
