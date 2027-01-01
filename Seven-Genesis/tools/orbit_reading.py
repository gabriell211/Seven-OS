#!/usr/bin/env python3
"""Verifica a leitura em abas horizontais e o retorno à mesma posição em duas VMs.

Cria um HTML no Terminal do Genesis, percorre a página pelo mouse, abre
Ajuda em uma segunda aba e volta pelo menu. As VMs usam ABNT2, sem rede.
"""
import json
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from icon_checks import steady
from network_checks import AREA, verify_page, verify_text

DEST = OUT / 'orbit-leitura'
ISO = OUT / 'seven-genesis.iso'
WINDOW = (62, 83, 962, 649)
PANEL = (314, 162, 710, 486)
ROUTES = 'POA FLN CWB GRU GIG VIX CNF BSB SSA MCZ REC NAT FOR BEL MAO'.split()
VISIBLE = 11


def exercise(case):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, windows, content, clicks, glyphs = {}, {}, {}, [], {}

    def script(send, tty, record, path, png, desktop):
        del png
        start = record.stat().st_size
        pointer = (512, 384)

        def command(text):
            offset = record.stat().st_size
            tty.sendall((text + '\n').encode())
            reply = expect(record, offset, 'TERMINAL_DONE\n')
            require('seven > ' + text + '\n' in reply and 'Limite de' not in reply, reply)

        def key(*codes, marker=None):
            offset = record.stat().st_size
            send_key(send, *codes)
            if marker:
                expect(record, offset, marker)
            # Não sobrepor a liberação de AltGr ou Shift à próxima tecla em TCG.
            time.sleep(.16)

        def hit(label, x, y, marker=None):
            nonlocal pointer
            move(send, 'x', x - pointer[0])
            move(send, 'y', y - pointer[1])
            pointer = (x, y)
            time.sleep(.15)
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f'CLIQUE {x} {y}\n')
            if marker:
                expect(record, offset, marker)
            clicks.append([label, x, y])

        def shot(name, ready, area=None):
            # Retirar o ponteiro do texto sem perder nem recarregar a página.
            key('ctrl', 'l')
            key('esc')
            pic = steady(send, path, ready, name)
            pic.save(folder / (name + '.png'))
            shots[name] = digest(pic.tobytes())
            windows[name] = digest(pic.crop(WINDOW).tobytes())
            if area:
                content[name] = digest(pic.crop(area).tobytes())
            return pic

        try:
            key('f3', marker='JANELA Terminal')
            # Parágrafos com fechamento implícito para caber nos 120 bytes
            # do arquivo local. As quinze linhas têm identificadores distintos.
            command('set-content r.html <title>Rotas</title>')
            for i in range(0, len(ROUTES), 3):
                command('add-content r.html ' + ''.join('<p>' + s for s in ROUTES[i:i+3]))
            key('esc', marker='FECHAR Terminal')
            offset = record.stat().st_size
            key('f9', marker='JANELA Seven Orbit')
            deadline = time.monotonic() + 18
            while b'PARTICULAS fim' not in record.read_bytes()[offset:]:
                require(time.monotonic() < deadline, 'A animação inicial não terminou')
                time.sleep(.05)
            hit('Endereço', 530, 146)
            for ch in 'arquivo:///r.html':
                key(*{':': ('shift', 'slash'), '/': ('alt_r', 'q'), '.': ('dot',)}.get(ch, (ch,)))
            key('ret', marker=f'NAVEGADOR origem=arquivo linhas={len(ROUTES)} ')
            top = shot('primeira', lambda p: changed(p, desktop.tobytes()) > 100_000, AREA)
            glyphs['inicio'] = verify_page(top, ROUTES[0], 2, 216)
            first = top.crop(AREA)
            hit('Próxima', 901, 623)
            page = shot('antes', lambda p: changed(p.crop(AREA), first.tobytes()) > 400, AREA)
            glyphs['titulo'] = verify_page(page, 'Rotas', 0, 180)
            for i, name in enumerate(ROUTES[-VISIBLE:]):
                glyphs[name] = verify_page(page, name, 2, 216 + 34*i)
            last = page.crop(AREA)
            # A página inicial não conta como aba. Rotas ocupou a primeira
            # posição ao abrir o arquivo. Criar a outra só agora, pelo teclado.
            key('ctrl', 't', marker='ORBIT abas=2 ativa=2\n')
            key('alt', 'f')
            for _ in range(9):
                key('down')
            key('ret', marker='NAVEGADOR origem=interno linhas=8 ')
            help_page = shot('outra-aba', lambda p: changed(p.crop(AREA), last.tobytes()) > 3000)
            glyphs['outra-aba'] = verify_page(help_page, 'Ajuda', 0, 180)
            hit('Abas abertas', 704, 146)
            before = help_page.crop(PANEL).tobytes()
            menu = steady(send, path, lambda p: changed(p.crop(PANEL), before) > 2000, 'menu')
            menu.save(folder / 'menu.png')
            shots['menu'] = digest(menu.tobytes())
            windows['menu'] = digest(menu.crop(WINDOW).tobytes())
            glyphs['menu'] = verify_text(menu, 'Abas abertas', 3, 176, x=334)
            glyphs['primeira'] = verify_text(menu, 'Rotas', 0, 221, x=336)
            glyphs['segunda'] = verify_text(menu, 'Ajuda', 0, 253, x=336)
            hit('Rotas', 512, 229, 'ORBIT abas=2 ativa=1\n')
            # Conferir a rolagem ainda com Ajuda aberta. Depois de fechar
            # somente a aba inativa, a janela inteira deve voltar ao original.
            shot('selecionada', lambda p: p.crop(AREA) == last, AREA)
            hit('Fechar Ajuda', 62 + 92 + 2*184 - 18, 83 + 26, 'ORBIT abas=1 ativa=1\n')
            shot('retorno', lambda p: p.crop(WINDOW) == page.crop(WINDOW), AREA)
            hit('Anterior', 792, 623)
            shot('restaurada', lambda p: p.crop(WINDOW) == top.crop(WINDOW), AREA)
            require(content['selecionada'] == content['antes'] == content['retorno']
                    and content['primeira'] == content['restaurada'] != content['antes'],
                    'Posição ou texto mudaram durante a troca')
            key('esc', marker='FECHAR Seven Orbit')
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha-leitura.png')
            raise
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(trace.count('NAVEGADOR origem=arquivo') == 1
                and trace.count('NAVEGADOR origem=interno') == 1 and trace.count('ORBIT abas=') == 3
                and not any(word in trace for word in
                            ('PANIC', 'ERRO', 'INTERNET ', 'NAVEGADOR origem=externo', 'REDE ipv4=')), trace)

    row = run(ISO, case, folder, [], 'normal', script=script, rtc='2026-12-30T21:48:00')
    row.update(ensaio=stage, capturas=shots, janelas=windows, conteudo=content,
               cliques_xy=clicks, glifos=glyphs)
    return row


def main():
    image = digest(ISO.read_bytes())
    tests = [exercise(case) for case in CASES[:2]]
    require(image == digest(ISO.read_bytes()), 'A ISO foi trocada durante o ensaio')
    compare(tests)
    require(tests[0]['janelas'] == tests[1]['janelas'], 'Diferença de janelas entre BIOS e UEFI')
    report = dict(iso_sha256=image, rede=False, linhas=ROUTES,
                  documento_px=AREA, testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + '\n', encoding='utf-8')
    print('Conteúdo e posição preservados ao trocar e fechar abas em BIOS e UEFI.')


if __name__ == '__main__':
    main()
