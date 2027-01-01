#!/usr/bin/env python3
"""Instala em BIOS, usa o app e o Orbit separados em UEFI e confere a remoção em BIOS."""
import json
from pathlib import Path
import struct
import tempfile
import time
import zlib

from check import CASES, OUT, ROOT, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from icon_checks import MODE, steady
from network_checks import (AREA, HEADING, HTML, LINK, LOCAL, PARAGRAPH,
                            network, verify_text, wait_network)
from orbit_top import TOOLS, menu_row, submenu_y
from personal_disk import SIZE, create, header

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'orbit-instalacao'
RTC = '2026-12-30T21:48:00'
SHORTCUT = (16, 48, 155, 175)
ICON = (61, 71, 109, 119)
ORBIT_ICON = (308, 259, 356, 307)
SITE_DOCK = (816, 709, 848, 741)
WINDOW = (62, 83, 962, 649)
# Três linhas de leitura. Excluir a borda, a seta do link e os controles.
BODY = (192, 210, 812, 312)
APP_BODY = (192, 134, 812, 236)
TOOLS_Y = submenu_y(83, 6, len(TOOLS))
INSTALL = 'Instalar página como app'
MANAGE = 'Apps instalados'
REMOVE = 'Desinstalar app'
PAGE = (('Biblioteca local', 0, 192, 180), (HEADING, 3, 192, 216),
        (PARAGRAPH, 2, 192, 250), (LINK, 1, 192, 284))
APP = (('Biblioteca local', 1, 106, 96), ('HTTP · 10.0.2.90', 0, 713, 97),
       (HEADING, 3, 192, 140),
       (PARAGRAPH, 2, 192, 174), (LINK, 1, 192, 208))
LABEL = (('10.0.2.90', 0, 55, 126),)
TAB = (('Ajuda', 0, 190, 101),)
DOC = TAB + (('Ajuda', 0, 192, 180), ('Abra um arquivo HTML', 3, 192, 216))
APPS = (('Desinstalar um app', 3, 334, 176), (LOCAL, 0, 336, 221))


def site_icon(pic, desktop, dialog):
    """A URL numérica recebe o globo do sistema. Comparar pixels reais, sem atlas."""
    icon = pic.crop(ICON)
    pixels = changed(icon, desktop.crop(ICON).tobytes())
    different = changed(icon, dialog.crop(ORBIT_ICON).tobytes())
    # A faixa central do globo é opaca e não depende da cor de fundo.
    require(pixels > 1800 and different > 1800 and all(
        min(icon.getpixel((x, y))) > 240 for y in (23, 24) for x in range(10, 38)),
        'Ícone do site ausente ou indistinguível do Orbit')
    return dict(origem_px=[61, 71], tamanho_px=48, pixels_ativos=pixels,
                pixels_diferentes_orbit=different, rgb_sha256=digest(icon.tobytes()))


def standalone(pic):
    """Conferir as áreas que teriam abas e barra de endereço, sem cobrir a origem HTTP."""
    return all(len(pic.crop(box).getcolors(1) or []) == 1
               for box in ((464, 91, 668, 121), (548, 132, 803, 163)))


def profile(raw, generation):
    """Ler apenas o registro corrente. A cópia anterior ainda pode conter a URL."""
    require(len(raw) == SIZE and raw[:512] == header(), 'Mídia de perfil incorreta')
    start = (1 if generation == 1 else 4) * 512
    meta = raw[start:start+512]
    data = raw[start+512:start+1536]
    seq, length, checksum = struct.unpack_from('<QII', meta, 16)
    require(meta[:16] == b'GENESIS-STATE-V1' and seq == generation and 0 < length <= 1024
            and zlib.crc32(meta[:508]) == int.from_bytes(meta[508:], 'little')
            and zlib.crc32(data) == checksum and not any(data[length:]),
            f'Registro pessoal inválido na geração {generation}')
    expected = b'GNS-UI01\x04'
    if generation == 1:
        styles = bytes((0, 0, 0, 60, 0, 100)) * 5
        expected = b'GNS-UI04\x04' + styles + bytes((255, 1, len(LOCAL))) + LOCAL.encode('ascii')
    require(data[:length] == expected, f'Conteúdo inesperado na geração {generation}')
    return length


def exercise(stage, case, disk, original, before, expected_bytes):
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    frames, glyphs, clicks, stats = {}, {}, [], {}
    installed = stage == 'uefi'

    def script(send, tty, record, path, png, desktop):
        del png
        pos = (MODE[0] // 2, MODE[1] // 2)

        def key(code, marker=None):
            when = record.stat().st_size
            send_key(send, code)
            if marker:
                expect(record, when, marker)
            time.sleep(.16)

        def point(x, y):
            nonlocal pos
            move(send, 'x', x - pos[0])
            move(send, 'y', y - pos[1])
            pos = (x, y)
            time.sleep(.16)

        def hit(x, y, marker=None, double=False):
            point(x, y)
            when = record.stat().st_size
            for _ in range(2 if double else 1):
                click(send)
                clicks.append([x, y])
            expect(record, when, f'CLIQUE {x} {y}\n')
            if marker:
                expect(record, when, marker)
            return when

        def shot(name, labels=(), ready=None):
            checked = []
            diagnostic = ''

            def valid(pic):
                nonlocal diagnostic
                checked.clear()
                try:
                    for text, font, x, y in labels:
                        proof = verify_text(pic, text, font, y, x=x)
                        checked.append(dict(texto=text, fonte=font, origem_px=[x, y], **proof))
                except RuntimeError as exc:
                    diagnostic = str(exc)
                    return False
                diagnostic = ''
                return ready is None or ready(pic)

            try:
                pic = steady(send, path, valid, name)
            except RuntimeError as exc:
                raise RuntimeError(f'{exc}. {diagnostic}') from exc
            pic.save(folder / (name + '.png'))
            frames[name] = digest(pic.tobytes())
            if checked:
                glyphs[name] = checked
            return pic

        def menu(name, label):
            hit(792, 146)
            return shot(name, (('Nova aba', 0, 581, 182),
                               (label, 0, 581, menu_row(83, 7)-8)))

        def load():
            require(not visits, 'A página foi aberta sem uma ação do usuário')
            if installed:
                start = hit(85, 94, 'ORBIT app aberto', double=True)
                expect(record, start, 'JANELA Aplicativo da web\n')
                events = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
                require(events.split('JANELA Aplicativo da web')[0].count('CLIQUE 85 94\n') == 2,
                        'A ativação do app não corresponde ao duplo clique')
                point(990, 640)
            else:
                start = record.stat().st_size
                tty.sendall((LOCAL + '\n').encode('ascii'))
            wait_network(record, start, rf'INTERNET pagina tls=false bytes={len(HTML)} linhas=3\n', 35)
            require(len(visits) == 1 and visits[0], f'GET local inesperado {visits!r}')
            page = shot('app', APP, standalone) if installed else shot('pagina', PAGE)
            stats['conteudo_rgb_sha256'] = digest(page.crop(APP_BODY if installed else BODY).tobytes())
            return page

        def confirm(name):
            # Deixar o texto do aviso livre da seta mesmo ao entrar pelo submenu.
            point(763, pos[1])
            title = REMOVE if installed else INSTALL
            detail = ('O atalho sairá da área de trabalho.' if installed else
                      'Adicionar à área de trabalho e à busca.')
            info = ('A página atual continuará aberta.' if installed else
                    'HTTP sem proteção · Salvar no perfil local')
            action = ('Remover', 1, 626, 445) if installed else ('Instalar', 1, 630, 445)
            return shot(name, ((title+'?', 3, 370, 259), (detail, 0, 370, 290),
                               (LOCAL, 0, 318, 330), (info, 0, 312, 408),
                               ('Cancelar', 1, 504, 445), action))

        def install(page):
            menu('menu', INSTALL)
            hit(763, menu_row(83, 7), 'ORBIT confirmar app')
            confirm('confirmacao')
            key('esc')
            shot('cancelada', PAGE, lambda p: p.crop(WINDOW) == page.crop(WINDOW))
            require(digest(disk.read_bytes()) == before, 'Cancelar alterou o disco pessoal')

            menu('menu-apos-cancelar', INSTALL)
            hit(745, menu_row(83, 6))
            shot('ferramentas', (('Mais ferramentas', 1, 240, TOOLS_Y+12),
                                 (INSTALL, 0, 240, TOOLS_Y+51)))
            hit(450, TOOLS_Y+59, 'ORBIT confirmar app')
            dialog = confirm('instalar')
            key('ret', 'ORBIT app instalado')
            shot('instalado', PAGE, lambda p: p.crop(AREA) == page.crop(AREA))
            key('esc', 'FECHAR Seven Orbit\n')
            source = desktop.crop(SHORTCUT).tobytes()
            shortcut = shot('atalho', LABEL, ready=lambda p: changed(p.crop(SHORTCUT), source) > 600
                            and p.crop(AREA) == desktop.crop(AREA))
            stats['icone'] = site_icon(shortcut, desktop, dialog)
            stats['pixels_atalho'] = changed(shortcut.crop(SHORTCUT), source)
            stats['atalho_rgb_sha256'] = digest(shortcut.crop(SHORTCUT).tobytes())

        def independent_app(home):
            # Abrir uma aba de verdade e mantê-la ativa sob a janela do aplicativo.
            hit(342, 109, 'NAVEGADOR origem=interno linhas=8 ')
            point(990, 640)
            doc = shot('documentacao', DOC)
            key('f8', 'MESA oculta=true\n')
            shot('oculta', LABEL, lambda p: p.crop(WINDOW) == desktop.crop(WINDOW))
            app = load()
            require(app.crop(APP_BODY) == original['pagina'], 'O app não mostra o documento original')
            dock = doc.crop(SITE_DOCK).tobytes()
            require(changed(app.crop(SITE_DOCK), dock) > 650, 'Ícone do app ausente no Dock')

            hit(865, 104, 'JANELA Aplicativo da web Minimize\n')
            point(990, 640)
            shot('minimizado', DOC, lambda p: p.crop(WINDOW) == doc.crop(WINDOW)
                 and changed(p.crop(SITE_DOCK), dock) > 650)
            hit(832, 725, 'JANELA Aplicativo da web\n')
            point(990, 640)
            shot('restaurado', APP, lambda p: p.crop(WINDOW) == app.crop(WINDOW))
            hit(934, 104, 'FECHAR Aplicativo da web\n')
            point(990, 640)
            shot('fechado', DOC, lambda p: p.crop(WINDOW) == doc.crop(WINDOW)
                 and p.crop(SITE_DOCK).tobytes() == dock)

            hit(195, 146, 'ORBIT abas=1 ativa=0\n')
            point(990, 640)
            shot('inicio-com-aba', TAB, lambda p: p.crop(AREA) == home.crop(AREA))
            menu('menu', MANAGE)
            hit(763, menu_row(83, 7))
            shot('apps', APPS)
            hit(444, 230, 'ORBIT confirmar app')
            confirm('desinstalar')
            key('ret', 'ORBIT app removido')
            shot('removido', TAB, lambda p: p.crop(AREA) == home.crop(AREA))
            key('esc', 'FECHAR Seven Orbit\n')
            shot('sem-atalho', ready=lambda p: p == original['mesa'])

        try:
            expect(record, 0, f'PERFIL lido bytes={expected_bytes} claro=false contraste=false br=true\n')
            expect(record, 0, f'ORBIT atalhos={int(installed)}\n')
            wait_network(record, 0, r'REDE ipv4=ativo\b', 30)
            shot('mesa', LABEL if installed else (), ready=lambda p: p == desktop)
            if stage != 'final':
                key('f9', 'PARTICULAS fim\n')
                home = shot('inicio', ready=lambda p: changed(p, desktop.tobytes()) > 130000)
            if stage == 'bios':
                original['mesa'] = desktop.copy()
                page = load()
                original['pagina'] = page.crop(BODY)
                install(page)
            elif installed:
                require(digest(desktop.tobytes()) == original['com_atalho'],
                        'A mesa restaurada em UEFI não contém o atalho salvo em BIOS')
                independent_app(home)
            else:
                require(desktop == original['mesa'], 'O atalho reapareceu no último boot')
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha.png')
            raise
        finally:
            data = record.read_bytes()
            start = data.find(b'Seven Genesis\r\n')
            trace = data[max(0, start):].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(not any(bad in trace for bad in ('PANIC', 'ERRO', 'INTERNET erro',
                                                 'falha ao salvar', 'PERFIL protegido')), trace)
        require([s for s in trace.splitlines() if s.startswith('CLIQUE ')] ==
                [f'CLIQUE {x} {y}' for x, y in clicks], 'Cliques PS/2 divergentes')
        expected = {
            'bios': ['confirmar app', 'confirmar app', 'app instalado'],
            'uefi': ['app aberto', 'confirmar app', 'app removido'],
            'final': [],
        }[stage]
        actions = [s for s in trace.splitlines() if s.startswith('ORBIT app ')
                   or s.startswith('ORBIT confirmar app')]
        require(len(actions) == len(expected) and all(s.startswith('ORBIT '+event)
                for s, event in zip(actions, expected)), f'Ações inesperadas em {stage}\n{trace}')
        require(trace.count('INTERNET pagina ') == trace.count('PERFIL salvo bytes=')
                == int(stage != 'final'), f'Requisição ou gravação inesperada em {stage}')
        if installed:
            require(trace.count('JANELA Seven Orbit\n') == trace.count('FECHAR Seven Orbit\n') == 1
                    and trace.count('JANELA Aplicativo da web\n') == 2
                    and trace.count('FECHAR Aplicativo da web\n') == 1
                    and 'NAVEGADOR origem=externo' not in trace,
                    'O aplicativo interferiu na navegação do Orbit')

    with network(False) as (netdev, visits):
        row = run(ISO, case, folder, [], 'normal', resolution=MODE, script=script,
                  personal=disk, attached=True, network=netdev, rtc=RTC)
    require(len(visits) == int(stage != 'final') and all(visits), f'GET inesperado em {stage}')
    require(frames['mesa'] == row['pixels_rgb_sha256'], 'Mesa inicial divergente')
    row.update(ensaio=stage, capturas=frames, glifos=glyphs, cliques_xy=clicks,
               duplos_cliques_atalho=int(installed), requisicoes=visits,
               perfil_antes_sha256=before, perfil_depois_sha256=digest(disk.read_bytes()),
               atalhos_iniciais=int(installed), **stats)
    return row


def main():
    iso_hash = digest(ISO.read_bytes())
    icon_hash = digest((ROOT / 'src/site_icon.rs').read_bytes())
    original = {}
    with tempfile.TemporaryDirectory(prefix='genesis-orbit-app-') as tmp:
        disk = Path(tmp) / 'perfil.raw'
        create(disk)
        bios = exercise('bios', CASES[0], disk, original, digest(disk.read_bytes()), 0)
        saved = disk.read_bytes()
        length = profile(saved, 1)
        original['com_atalho'] = bios['capturas']['atalho']
        uefi = exercise('uefi', CASES[1], disk, original, digest(saved), length)
        removed = disk.read_bytes()
        length = profile(removed, 2)
        require(removed[:2048] == saved[:2048], 'A remoção alterou a geração anterior')
        final = exercise('final', CASES[0], disk, original, digest(removed), length)
        require(disk.read_bytes() == removed, 'O último boot regravou o disco pessoal')
    require(iso_hash == digest(ISO.read_bytes()), 'A ISO mudou durante os ensaios')
    result = dict(iso_sha256=iso_hash, site_icon_sha256=icon_hash,
                  placa='rtl8139', publica=False, rtc=RTC, url=LOCAL,
                  html_sha256=digest(HTML), recorte_atalho=list(SHORTCUT), testes=[bios, uefi, final])
    (DEST / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n',
                                         encoding='utf-8')
    print('Instalação, janela independente, restauração pelo Dock e remoção validadas em três boots.')


if __name__ == '__main__':
    main()
