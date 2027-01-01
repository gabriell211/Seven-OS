#!/usr/bin/env python3
"""Verifica o ambiente exclusivo da ISO e o primeiro acesso pelo disco instalado."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import tempfile
import time

from check import CASES, OUT, digest, require, run
from console_checks import changed, event, expect, move, send_key
from desktop_checks import settle
from install_checks import ISO, PROFILE, SYSTEM, restart
from personal_disk import SIZE, create


def await_install(record, offset):
    deadline = time.monotonic() + 100
    while time.monotonic() < deadline:
        data = record.read_bytes()[offset:]
        if b'INSTALADOR concluido' in data:
            return
        require(b'PANIC' not in data and b'INSTALADOR recusado' not in data, data[-500:])
        time.sleep(.1)
    raise RuntimeError(f'Instalação sem resposta. Últimos eventos {record.read_bytes()[-500:]!r}')


def check_media(case, output, disk=None, *, installed=False):
    attached = disk is not None
    target = attached and not installed
    stage = 'recuperar' if installed else 'instalar' if target else 'sem-disco'
    label = f'{case[0].lower()}-{stage}'
    folder = output / label
    folder.mkdir(parents=True, exist_ok=True)
    before = disk.read_bytes() if attached else None
    panels = {}
    access = {}

    def test(send, tty, record, path, png, initial):
        x, y = 512, 384

        def hit(u, v, *, power=False):
            nonlocal x, y
            move(send, 'x', u - x)
            move(send, 'y', v - y)
            x, y = u, v
            time.sleep(.12)
            offset = record.stat().st_size
            event(send, 'btn', button='left', down=True)
            try:
                expect(record, offset, f'CLIQUE {u} {v}')
            finally:
                # A VM não recebe a soltura do botão após o desligamento.
                if not power:
                    event(send, 'btn', button='left', down=False)
                    time.sleep(.1)
            return offset

        def keys(*codes):
            offset = record.stat().st_size
            for code in codes:
                send_key(send, code)
            return offset

        def shot(name):
            return settle(send, path, folder / (name + '.png')).tobytes()

        def accessibility():
            # Voltar ao menu com o painel fechado em cada comparação.
            # Assim, a mudança no interruptor não conta como ajuste visual.
            pointers = []
            for index, option in enumerate(('contraste', 'ponteiro')):
                for active, suffix in [('true', 'ativo'), ('false', 'restaurado')]:
                    expect(record, hit(910, 712), 'INSTALADOR painel=Access')
                    expect(record, hit(785, 605 + index*48),
                           f'INSTALADOR acesso={index} ativo={active}')
                    if index:
                        # Fechar com o mouse no mesmo lugar, sem acionar um botão.
                        hit(595, 479)
                    else:
                        keys('esc')
                    frame = settle(send, path, folder / f'{option}-{suffix}.png')
                    difference = changed(frame, menu)
                    access[f'{option}_{suffix}'] = difference
                    if index:
                        pointers.append(difference)
                    elif active == 'true':
                        require(difference > 1000, 'O contraste não alterou a tela')
                    else:
                        require(difference == 0, 'O contraste do menu não foi restaurado')
            require(pointers[0] > pointers[1] > 0, f'O ponteiro não aumentou {pointers}')
            keys('esc')
            require(shot('acessibilidade-restaurada') == menu, 'Ajustes não restaurados')

        def locked(screen, name):
            # Esc, Enter, atalhos de aplicativos e entrada direta pela UART.
            # As teclas ocultam o cursor e permitem comparar os pixels exatos.
            keys('esc', 'ret', 'f1', 'f2', 'f3', 'f4', 'f5', 'f6', 'f7', 'f8')
            send_key(send, 'ctrl', 's')
            tty.sendall(b'\x1b\nhelp\n')
            require(shot(name) == screen, f'A tela exclusiva foi alterada em {name}')

        expect(record, 0, 'MIDIA instalador=true')
        expect(record, 0, 'INSTALADOR Menu')
        system = str(installed).lower()
        expect(record, 0, f'sistema={system} instalado=false laboratorio=false')
        start = record.stat().st_size
        menu = initial.tobytes()
        try:
            if not attached:
                # O rodapé funciona antes de existir um disco de destino.
                for u, panel, title in [(120, 'Language', 'idioma'),
                                        (910, 'Access', 'acessibilidade'),
                                        (970, 'Power', 'energia')]:
                    expect(record, hit(u, 712), 'INSTALADOR painel=' + panel)
                    page = settle(send, path, folder / (title + '.png'))
                    require(changed(page, menu) > 3000, f'Faltou o painel de {title}')
                    panels[title] = digest(page.tobytes())
                    keys('esc')
                    require(shot('fechar-' + title) == menu, f'Esc não fechou o painel de {title}')
                require(len(set(panels.values())) == 3, 'Os painéis do rodapé se repetem')
                accessibility()
                hit(30, 23)  # menu da sessão normal
                hit(512, 720)  # região do Dock
                locked(menu, 'atalhos')
            offset = keys('tab', 'tab', 'ret')
            expect(record, offset, 'INSTALADOR Recovery')
            expect(record, offset, f'RECUPERACAO midia=true destino={str(target).lower()} sistema={system}')
            recovery = settle(send, path, folder / 'recuperacao.png')
            require(changed(recovery, menu) > 10000, 'Não apareceu o diagnóstico')
            expect(record, hit(682, 510), 'INSTALADOR Menu')
            keys('esc')
            require(shot('voltar') == menu, 'Voltar não restaurou o menu da ISO')
            offset = hit(512, 558)
            if not target:
                expect(record, offset, 'INSTALADOR Unavailable')
                require(shot('indisponivel') != menu, 'Faltou o aviso de destino ausente')
                expect(record, keys('esc'), 'INSTALADOR Menu')
                require(shot('sem-destino') == menu, 'Esc abriu a sessão sem disco')
                expect(record, hit(970, 712), 'INSTALADOR painel=Power')
                expect(record, hit(894, 658, power=True), 'INSTALADOR desligar')
                deadline = time.monotonic() + 8
                while send('query-status')['status'] != 'shutdown':
                    require(time.monotonic() < deadline, 'Desligamento não observado pelo QMP')
                    time.sleep(.1)
            else:
                expect(record, offset, 'INSTALADOR Destination')
                empty = shot('destino')
                offset = hit(512, 365)
                expect(record, offset, 'INSTALADOR destino=0')
                expect(record, offset, 'INSTALADOR Selected')
                require(shot('selecionado') != empty, 'O disco de 8 MiB não recebeu destaque')
                expect(record, hit(823, 577), 'INSTALADOR Choose')
                hit(823, 577)  # ação ainda desabilitada
                expect(record, hit(440, 500), 'INSTALADOR Confirm')
                expect(record, hit(180, 577), 'INSTALADOR Menu')
                keys('esc')
                require(shot('cancelar') == menu, 'Cancelar abriu a sessão')
                require(disk.read_bytes() == before, 'O cancelamento alterou o disco')
                expect(record, hit(512, 558), 'INSTALADOR Destination')
                expect(record, keys('tab', 'ret'), 'INSTALADOR Selected')
                expect(record, keys('tab', 'tab', 'ret'), 'INSTALADOR Choose')
                expect(record, hit(440, 500), 'INSTALADOR Confirm')
                shot('confirmar')
                offset = hit(823, 577)
                expect(record, offset, 'INSTALADOR verificando')
                await_install(record, offset)
                keys('esc')
                success = shot('concluido')
                require(success != menu, 'Faltou a conclusão')
                locked(success, 'apos-instalacao')
        finally:
            log = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(log, encoding='utf-8')
        for marker in ('JANELA ', 'DUPLO ', 'TERMINAL_', 'INSTALADOR fechado',
                       'PERFIL salvo', 'PANIC', 'ERRO'):
            require(marker not in log, log)
        require(log.count('INSTALADOR verificando') == int(target), log)

    info = run(ISO, case, folder, [], 'setup', personal=disk, attached=attached, script=test)
    info.update(etapa=label, sistema_localizado=installed, desligamento_qmp=not target,
                paineis_sem_disco_rgb_sha256=panels, pixels_alterados_acessibilidade=access)
    if installed:
        actual = disk.read_bytes()
        require(actual == before, 'O diagnóstico alterou o disco instalado')
        info.update(antes_sha256=digest(before), depois_sha256=digest(actual))
    if target:
        expected = bytearray(SYSTEM.read_bytes())
        expected[PROFILE] = before[PROFILE]
        actual = disk.read_bytes()
        require(actual == expected, 'O disco gravado diverge da imagem do sistema')
        info.update(antes_sha256=digest(before), depois_sha256=digest(actual))
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUT / 'instalador')
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    require(SYSTEM.stat().st_size == SIZE, 'O destino deve ter exatamente 8 MiB')
    iso_hash = digest(ISO.read_bytes())
    system_hash = digest(SYSTEM.read_bytes())
    with tempfile.TemporaryDirectory(prefix='destinos-', dir=output) as temp:
        def exercise(case):
            disk = Path(temp) / (case[0] + '.raw')
            create(disk, install=True)
            return [
                check_media(case, output),
                check_media(case, output, disk),
                restart(case, disk, write=True, dest=output, account=True),
                check_media(case, output, disk, installed=True),
                restart(case, disk, dest=output, account=True),
            ]

        with ThreadPoolExecutor(max_workers=2) as pool:
            tests = [test for batch in pool.map(exercise, CASES[:2]) for test in batch]
    require(iso_hash == digest(ISO.read_bytes()) and system_hash == digest(SYSTEM.read_bytes()),
            'A mídia mudou durante os testes')
    result = dict(iso_sha256=iso_hash, sistema_sha256=system_hash, testes=tests)
    (output / 'resultados.json').write_text(
        json.dumps(result, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    print('BIOS e UEFI passaram. Menu exclusivo, diagnóstico, desligamento, instalação e dois boots sem CD.')


if __name__ == '__main__':
    main()
