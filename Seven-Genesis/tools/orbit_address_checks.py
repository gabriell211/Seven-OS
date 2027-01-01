#!/usr/bin/env python3
"""Busca, sugestões locais e edição da barra do Orbit por PS/2, sem placa de rede."""
import json
import time

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from icon_checks import steady
from network_checks import FONT, verify_text
from orbit_checks import SHORTCUTS, check_icon, tiles

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'orbit-endereco'
WINDOW = (62, 83, 962, 649)
PAGE = (182, 178, 842, 550)
CHOICE = (228, 211, 659, 245)
HOME = ('Pesquisar ou digitar endereço', 0, 258, 138)
HELP = (('seven://ajuda', 0, 258, 138), ('Ajuda', 0, 192, 180),
        ('Abra um arquivo HTML', 3, 192, 216))
PRIVACY = (('seven://privacidade', 0, 258, 138), ('Privacidade', 0, 192, 180),
           ('Seus dados nesta sessão', 3, 192, 216))


def nav(lines):
    return f'NAVEGADOR origem=interno linhas={lines} voltar=true avancar=false'


EVENTS = ['JANELA Seven Orbit', 'PARTICULAS inicio', 'PARTICULAS fim', 'CLIQUE 512 401',
          nav(8), 'ORBIT abas=1 ativa=0', nav(8), 'CLIQUE 430 235', nav(9), 'FECHAR Seven Orbit']


def hints(query, title, url):
    def right(text, y):
        width = sum(FONT[9 * (ord(ch) - 32) + 8] for ch in text)
        return text, 0, 648 - width, y
    return ((query, 0, 258, 138), (query, 0, 258, 183), right('Pesquisar', 183),
            (title, 0, 258, 220), right(url, 220))


def two_rows(frame):
    # Bordas do painel com 2 × 37 pixels de altura e 5 pixels em cada margem.
    return frame.getpixel((442, 168)) == frame.getpixel((442, 251)) != frame.getpixel((442, 250))


def exercise(case, atlas):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    frames, windows, glyphs, changes = {}, {}, {}, {}

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        pos = (512, 384)

        def key(*codes, marker=None):
            step = record.stat().st_size
            send_key(send, *codes)
            if marker:
                expect(record, step, marker + '\n')
            time.sleep(.09)

        def type_br(text):
            # Teclas físicas no ABNT2 de fábrica, inclusive dois-pontos e barras.
            for ch in text:
                key(*{':': ('shift', 'slash'), '/': ('alt_r', 'q')}.get(ch, (ch,)))

        def hit(x, y, marker=None):
            nonlocal pos
            move(send, 'x', x - pos[0])
            move(send, 'y', y - pos[1])
            pos = (x, y)
            time.sleep(.16)
            step = record.stat().st_size
            click(send)
            expect(record, step, f'CLIQUE {x} {y}\n')
            if marker:
                expect(record, step, marker + '\n')

        def observe(name, *labels, save=True, ready=None):
            results = []
            last = ''

            def visible(frame):
                nonlocal last
                results.clear()
                try:
                    for text, font, x, y in labels:
                        # verify_text começa em x=292 no modo lateral.
                        area = frame.crop((x - 292, 0, frame.width, frame.height))
                        proof = verify_text(area, text, font, y)
                        results.append(dict(texto=text, fonte=font, origem_px=[x, y], **proof))
                except RuntimeError as exc:
                    last = str(exc)
                    return False
                last = ''
                return ready is None or ready(frame)

            try:
                frame = steady(send, path, visible, name)
            except RuntimeError as exc:
                raise RuntimeError(f'{exc}. {last}') from exc
            if save:
                frame.save(folder / (name + '.png'))
                frames[name] = digest(frame.tobytes())
                windows[name] = digest(frame.crop(WINDOW).tobytes())
                glyphs[name] = results
            return frame

        try:
            key('f9', marker='PARTICULAS fim')
            home = observe('inicio', HOME, ready=lambda p: p.crop(WINDOW) != desktop.crop(WINDOW))
            check_icon(home, atlas, 'Seven Orbit', 0, 140, 442, 188)
            for i, (label, icon) in enumerate(SHORTCUTS):
                check_icon(home, atlas, label, icon, 20, 163 + 155 * i, 99)

            hit(512, 401)
            type_br('aju')
            labels = hints('aju', 'Ajuda', 'seven://ajuda')
            typed = observe('digitacao', *labels, ready=two_rows)
            first = typed.crop(CHOICE).tobytes()
            key('down')
            selected = observe('sugestao', *labels,
                               ready=lambda p: two_rows(p) and changed(p.crop(CHOICE), first) > 1000)
            changes['realce_ajuda'] = changed(selected.crop(CHOICE), first)
            key('ret', marker=nav(8))
            help_page = observe('ajuda', *HELP)
            key('alt', 'home', marker='ORBIT abas=1 ativa=0')
            restored = observe('casinha', HOME)
            check_icon(restored, atlas, 'Seven Orbit', 0, 140, 442, 188)
            check_icon(restored, atlas, 'Ajuda', 6, 20, 163, 99)

            # Digitar a URL inteira sem o j e corrigir sem apagar o sufixo.
            key('alt', 'd')
            type_br('seven://auda')
            draft = observe('rascunho', ('seven://auda', 0, 258, 138), save=False)
            key('home')
            for _ in range(9):
                key('right')
            key('j')
            corrected = observe('edicao', HELP[0])
            text = (258, 138, 365, 155)
            changes['insercao_j'] = changed(corrected.crop(text), draft.crop(text).tobytes())
            require(changes['insercao_j'] > 25, 'A edição não mudou o texto da barra')
            key('ret', marker=nav(8))
            observe('ajuda após edição', *HELP, save=False,
                    ready=lambda p: p.crop(PAGE) == help_page.crop(PAGE))

            key('ctrl', 'l')
            type_br('pri')
            observe('opção de privacidade', *hints('pri', 'Privacidade', 'seven://privacidade'),
                    save=False, ready=two_rows)
            hit(430, 235, marker=nav(9))
            # O fim do cabeçalho fica sob a ponta do ponteiro após o clique.
            move(send, 'x', 100)
            observe('privacidade', *PRIVACY)
            key('esc', marker='FECHAR Seven Orbit')
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha.png')
            raise
        finally:
            serial = record.read_bytes()
            trace = serial[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(not any(token in serial for token in
                        (b'PANIC', b'ERRO', b'PROBE rtl8139 OK', b'INTERNET ',
                         b'REDE ipv4=', b'NAVEGADOR origem=externo')),
                'Falha ou atividade de rede na serial')
        require(trace.splitlines() == EVENTS, f'Sequência inesperada na serial\n{trace}')
        require(len(set(windows.values())) == 7, 'Quadros da barra repetidos')

    row = run(ISO, case, folder, [], 'normal', script=script, network=None,
              resolution=(1024, 768), rtc='2026-12-30T21:48:00')
    row.update(ensaio=case[0].lower(), capturas=frames, janelas=windows, glifos=glyphs,
               pixels_alterados=changes)
    return row


def main():
    iso_hash = digest(ISO.read_bytes())
    atlas = tiles((ROOT / 'assets/orbit.bin').read_bytes())
    tests = [exercise(case, atlas) for case in CASES[:2]]
    compare(tests)
    require(tests[0]['janelas'] == tests[1]['janelas'], 'Barra diferente entre BIOS e UEFI')
    require(digest(ISO.read_bytes()) == iso_hash, 'ISO modificada durante o ensaio')
    result = dict(iso_sha256=iso_hash, rede=False, testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n',
                                         encoding='utf-8')
    print('Barra de endereço e sugestões locais em BIOS e UEFI, sem placa de rede.')


if __name__ == '__main__':
    main()
