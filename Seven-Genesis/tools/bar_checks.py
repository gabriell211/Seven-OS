#!/usr/bin/env python3
"""Aciona barra e Dock pelo PS/2, depois reabre o mesmo perfil em UEFI."""
import json
from pathlib import Path
import tempfile

from check import CASES, OUT, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady
from personal_disk import create
from spaces_checks import MODE, PANEL, locate, references

DEST = OUT / 'barra'
ISO = OUT / 'seven-genesis.iso'
CLOCK = (666, 47, 1008, 193)
STATUS = (784, 9, 1008, 39)
CALC = (535, 128, 857, 570)
SAVED = 'PERFIL salvo bytes=9'


def exercise(case, refs, disk, previous=None):
    firmware = case[0].lower()
    folder = DEST / firmware
    folder.mkdir(parents=True, exist_ok=True)
    captures = {}
    clicks = []

    def script(send, tty, record, path, png, desktop):
        start = record.stat().st_size
        x, y = MODE[0] // 2, MODE[1] // 2

        def hit(u, v, *markers):
            nonlocal x, y
            move(send, 'x', u - x)
            move(send, 'y', v - y)
            x, y = u, v
            mark = record.stat().st_size
            click(send)
            expect(record, mark, f'CLIQUE {u} {v}\n')
            for marker in markers:
                expect(record, mark, marker + '\n')
            clicks.append([u, v])

        def key(code, *markers):
            mark = record.stat().st_size
            send_key(send, code)
            for marker in markers:
                expect(record, mark, marker + '\n')

        def shot(label, ready=lambda pic: True):
            frame = steady(send, path, ready, label)
            frame.save(folder / (label + '.png'))
            captures[label] = digest(frame.tobytes())
            return frame

        def app(label, index):
            return shot(label, lambda pic: locate(pic, refs[index]) is not None)

        def change(label, base, region, count):
            raw = base.crop(region).tobytes()
            return shot(label, lambda pic: changed(pic.crop(region), raw) > count)

        def restored(label, base, region):
            raw = base.crop(region).tobytes()
            return shot(label, lambda pic: pic.crop(region).tobytes() == raw)

        def verify_keyboard(br):
            hit(158, 24, 'JANELA Busca')
            key('backspace')
            empty = app('lupa' if br else 'busca-vazia', 0)
            # As mesmas cinco teclas produzem quatro caracteres em ABNT2 e
            # cinco em US. A quantidade de exclusões distingue os dois.
            for code in ('a', 'semicolon', 'apostrophe', 'a', 'o'):
                key(code)
            query = (329, 180, 670, 245)
            change('busca-acao' if br else 'busca-us', empty, query, 50)
            for _ in range(4):
                key('backspace')
            if not br:
                change('busca-us-restou-a', empty, query, 10)
                key('backspace')
            restored('busca-limpa', empty, query)
            key('esc', 'FECHAR Busca')

        def fresh():
            expect(record, 0, 'PERFIL lido bytes=0 claro=false contraste=false br=true\n')
            verify_keyboard(True)

            hit(930, 24, 'CALENDARIO aberto=true')
            change('calendario', desktop, CLOCK, 35000)
            hit(930, 24, 'CALENDARIO aberto=false')
            restored('calendario-fechado', desktop, CLOCK)

            hit(811, 24, 'JANELA Ajustes')
            settings = app('monitor', 20)
            key('esc', 'FECHAR Ajustes')
            hit(983, 24, 'JANELA Ajustes')
            restored('controles', settings, (325, 140, 850, 605))
            key('esc', 'FECHAR Ajustes')

            hit(845, 24, 'TECLADO br=false', SAVED)
            # Esc oculta o cursor antes de comparar o indicador de idioma.
            key('esc')
            us = change('teclado-us', desktop, (863, 15, 893, 34), 30)
            hit(271, 718, 'ESPACOS aberto=true')
            change('espacos', us, PANEL, 50000)
            hit(271, 718, 'ESPACOS aberto=false')
            restored('espacos-fechados', us, PANEL)

            hit(634, 718, 'JANELA Calculadora')
            zero = app('calculadora', 4)
            key('4')
            key('2')
            calc = change('calculadora-42', zero, CALC, 10)
            hit(730, 718, 'MESA oculta=true')
            hidden = restored('mostrar-mesa', us, CALC)
            require(locate(hidden, refs[4]) is None, 'Calculadora ainda visível')
            hit(730, 718, 'MESA oculta=false')
            restored('calculo-restaurado', calc, CALC)
            key('esc', 'FECHAR Calculadora')

            hit(983, 24, 'JANELA Ajustes')
            app('ajustes-us', 20)
            key('r', 'MOSTRAR_RELOGIO false', SAVED)
            change('desativar-relogio', us, STATUS, 1000)
            key('esc', 'FECHAR Ajustes')
            short = change('barra-curta', us, STATUS, 1000)
            require(locate(short, refs[20]) is None, 'Ajustes ainda visível')

        def reopen():
            expect(record, 0, 'PERFIL lido bytes=9 claro=false contraste=false br=false\n')
            require(digest(desktop.tobytes()) == previous['capturas']['barra-curta'],
                    'A barra curta e o idioma não foram restaurados')
            # Com o relógio ativo x=900 pertencia à data. Agora pertence ao
            # monitor. O antigo alvo do calendário deve abrir Ajustes.
            hit(900, 24, 'JANELA Ajustes')
            app('antiga-area-relogio', 20)
            key('esc', 'FECHAR Ajustes')
            restored('sem-calendario', desktop, CLOCK)

            verify_keyboard(False)

        try:
            if previous is None:
                fresh()
            else:
                reopen()
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(not any(bad in trace for bad in ('DUPLO ', 'PANIC', 'ERRO', 'falha ao salvar')), trace)
        require(trace.count('CLIQUE ') == len(clicks), trace)
        require(trace.count('PERFIL salvo') == (2 if previous is None else 0), trace)
        require(trace.count('CALENDARIO aberto=') == (2 if previous is None else 0), trace)

    result = run(ISO, case, folder, [], 'normal', resolution=MODE, script=script,
                 personal=disk, attached=True)
    result.update(ensaio=firmware, capturas=captures, cliques=clicks, duplos_cliques=0)
    return result


def main():
    refs = references()
    with tempfile.TemporaryDirectory(prefix='genesis-bar-') as temp:
        disk = Path(temp) / 'perfil.raw'
        create(disk)
        bios = exercise(CASES[0], refs, disk)
        saved = disk.read_bytes()
        for sector, flags in ((2, 0), (5, 8)):
            offset = sector * 512
            require(saved[offset:offset+9] == b'GNS-UI01' + bytes([flags]),
                    f'Perfil incorreto no setor {sector}')
        uefi = exercise(CASES[1], refs, disk, bios)
        require(disk.read_bytes() == saved, 'O teste UEFI modificou o perfil')
    report = dict(iso_sha256=digest(ISO.read_bytes()), testes=[bios, uefi],
                  perfil_sha256=digest(saved), teclado_inicial='BR', teclado='US', relogio_visivel=False)
    (DEST / 'resultados.json').write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print('Barra, Dock e troca de ABNT2 para US sem relógio verificados em BIOS e UEFI.')


if __name__ == '__main__':
    main()
