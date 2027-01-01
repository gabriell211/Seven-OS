#!/usr/bin/env python3
"""Remove um app pela página inicial, em uma VM sem interface de rede."""
import json
from pathlib import Path
import struct
import tempfile
import time
import zlib

from check import CASES, OUT, digest, require, run
from console_checks import changed, click, move, send_key, snapshot
from network_checks import LOCAL, verify_text
from orbit_install_checks import INSTALL, MODE, RTC, SHORTCUT, profile
from orbit_top import menu_row
from personal_disk import create

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'orbit-apps-offline'
MENU = (532, 163, 814, 560)
APPS = (310, 158, 714, 490)
DIALOG = (286, 239, 738, 493)
LOGO = (442, 188, 582, 328)
LABEL = (('10.0.2.90', 0, 55, 126),)
LABELS = (('Desinstalar app?', 3, 370, 259), (LOCAL, 0, 318, 330),
          ('O atalho sairá da área de trabalho.', 0, 370, 290),
          ('Cancelar', 1, 504, 445), ('Remover', 1, 626, 445))


def record_bytes(seq, payload):
    """Dois setores de dados e um cabeçalho com ambos os CRCs do perfil."""
    body = payload.ljust(1024, b'\0')
    meta = bytearray(512)
    meta[:16] = b'GENESIS-STATE-V1'
    struct.pack_into('<QII', meta, 16, seq, len(payload), zlib.crc32(body))
    struct.pack_into('<I', meta, 508, zlib.crc32(meta[:508]))
    return meta + body


def prepare(path):
    create(path)
    url = LOCAL.encode('ascii')
    styles = bytes((0, 0, 0, 60, 0, 100)) * 5
    content = b'GNS-UI04\x04' + styles + bytes((255, 1, len(url))) + url
    with path.open('r+b') as disk:
        disk.seek(512)
        disk.write(record_bytes(1, content))
    raw = path.read_bytes()
    require(profile(raw, 1) == len(content), 'Falha ao preparar o registro de teste')
    return raw


def exercise(folder, disk, initial):
    captures, clicks, checks = {}, [], {}

    def script(send, tty, record, path, png, desktop):
        del tty, png
        pos = (512, 384)
        start = record.stat().st_size

        def wait_line(offset, text):
            deadline = time.monotonic() + 60
            while True:
                data = record.read_bytes()[offset:].decode(errors='replace').replace('\r', '')
                if text in data.splitlines():
                    return
                require('PANIC' not in data and time.monotonic() < deadline,
                        f'Faltou {text!r} na serial. Últimos dados {data[-480:]!r}')
                time.sleep(.08)

        def hit(x, y, marker=None):
            nonlocal pos
            move(send, 'x', x-pos[0])
            move(send, 'y', y-pos[1])
            pos = (x, y)
            time.sleep(.23)
            offset = record.stat().st_size
            click(send)
            wait_line(offset, f'CLIQUE {x} {y}')
            clicks.append([x, y])
            if marker:
                wait_line(offset, marker)

        def shot(name, box, labels=(), ready=None):
            # Só o recorte é persistido. A estabilidade é conferida na tela inteira.
            previous = None
            detail = ''
            deadline = time.monotonic() + 25
            while time.monotonic() < deadline:
                time.sleep(.16)
                picture = snapshot(send, path)
                require(picture.size == MODE, 'Resolução inesperada no Orbit')
                if picture == previous and (ready is None or ready(picture)):
                    try:
                        glyphs = [dict(texto=text, fonte=font, xy=[x, y],
                                       **verify_text(picture, text, font, y, x=x))
                                  for text, font, x, y in labels]
                    except RuntimeError as exc:
                        detail = str(exc)
                    else:
                        crop = picture.crop(box)
                        crop.save(DEST / (name + '.png'))
                        captures[name] = dict(recorte_xyxy=list(box), rgb_sha256=digest(crop.tobytes()),
                                              glifos=glyphs)
                        return picture
                previous = picture
            raise RuntimeError(f'Quadro ausente em {name}. {detail}')

        def menu(name, item):
            hit(792, 146)
            return shot(name, MENU, (('Nova aba', 0, 581, 182), (item, 0, 581, menu_row(83, 7)-8)))

        def select(suffix):
            menu('menu'+suffix, 'Apps instalados')
            hit(763, menu_row(83, 7))
            shot('lista'+suffix, APPS, (('Desinstalar um app', 3, 334, 176), (LOCAL, 0, 336, 221)))
            hit(444, 231, 'ORBIT confirmar app')
            shot('confirmacao'+suffix, DIALOG, LABELS)

        try:
            wait_line(0, 'PERFIL lido bytes=64 claro=false contraste=false br=true')
            wait_line(0, 'ORBIT atalhos=1')
            shot('atalho', SHORTCUT, LABEL, lambda p: p == desktop)
            send_key(send, 'f9')
            wait_line(start, 'PARTICULAS fim')
            home = shot('inicio', LOGO, ready=lambda p: p.crop(LOGO) != desktop.crop(LOGO))

            select('')
            hit(542, 453)
            shot('cancelado', LOGO, ready=lambda p: p.crop(LOGO) == home.crop(LOGO))
            require(disk.read_bytes() == initial, 'O cancelamento modificou o disco')
            checks['perfil_cancelado_sha256'] = digest(disk.read_bytes())
            select('-repetida')
            hit(636, 453, 'ORBIT app removido')
            shot('removido', LOGO, ready=lambda p: p.crop(LOGO) == home.crop(LOGO))
            menu('menu-sem-app', INSTALL)
            send_key(send, 'esc')
            time.sleep(.32)
            offset = record.stat().st_size
            send_key(send, 'esc')
            wait_line(offset, 'FECHAR Seven Orbit')
            source = desktop.crop(SHORTCUT).tobytes()
            area = (0, 48, MODE[0], MODE[1])
            old = desktop.crop(area).tobytes()

            def gone(p):
                n = changed(p.crop(SHORTCUT), source)
                return n > 600 and changed(p.crop(area), old) == n

            final = shot('sem-atalho', SHORTCUT, ready=gone)
            checks['pixels_atalho'] = changed(final.crop(SHORTCUT), source)
        finally:
            data = record.read_bytes()
            first = data.find(b'Seven Genesis\r\n')
            log = data[max(0, first):].decode(errors='replace').replace('\r', '')
            (DEST / 'interacao.log').write_text(log, encoding='utf-8')

        require(not any(t in log for t in ('PANIC', 'ERRO', 'INTERNET ', 'REDE ', 'rtl8139',
                                            'NAVEGADOR origem=', 'ORBIT app aberto', 'falha ao salvar')),
                'Falha ou navegação inesperada na serial')
        sequence = ['CLIQUE 792 146', 'CLIQUE 763 423', 'CLIQUE 444 231', 'ORBIT confirmar app']
        actions = ['JANELA Seven Orbit', 'PARTICULAS inicio', 'PARTICULAS fim',
                   *sequence, 'CLIQUE 542 453', *sequence, 'CLIQUE 636 453', 'PERFIL salvo bytes=9',
                   'ORBIT app removido', 'CLIQUE 792 146', 'FECHAR Seven Orbit']
        require(log.partition('GENESIS_READY\n')[2].splitlines() == actions,
                f'Ações divergentes na serial\n{log}')
        for name in ('menu', 'lista', 'confirmacao'):
            require(captures[name] == captures[name+'-repetida'], f'{name} mudou após cancelar')

    row = run(ISO, CASES[0], folder, [], 'normal', resolution=MODE, script=script,
              personal=disk, attached=True, network=None, rtc=RTC)
    boot = row['caso'] + '.log'
    (DEST / boot).write_bytes((folder / boot).read_bytes())
    row.update(cliques_xy=clicks, capturas=captures, **checks)
    return row


def main():
    expected = {name: value for value, name in
                (line.split() for line in (OUT / 'SHA256SUMS').read_text().splitlines())}
    sha = digest(ISO.read_bytes())
    require(sha == expected[ISO.name], 'A ISO diverge do manifesto')
    DEST.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='orbit-offline-') as temp:
        folder = Path(temp)
        disk = folder / 'perfil.raw'
        initial = prepare(disk)
        row = exercise(folder, disk, initial)
        final = disk.read_bytes()
        # A geração 1 não é apagada. A geração 2 passa a ser a corrente.
        after = bytearray(initial)
        after[2048:3584] = record_bytes(2, b'GNS-UI01\x04')
        require(profile(final, 2) == 9 and final == after, 'Gravação inesperada no perfil')
    require(sha == digest(ISO.read_bytes()), 'A ISO mudou durante o ensaio')
    result = dict(iso_sha256=sha, rede=False, rtc=RTC, url=LOCAL,
                  perfil_inicial_sha256=digest(initial), perfil_final_sha256=digest(final),
                  testes=[row])
    (DEST / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n',
                                          encoding='utf-8')
    names = ['interacao.log', row['caso']+'.log', 'resultados.json',
             *(key+'.png' for key in row['capturas'])]
    (DEST / 'evidencias.sha256').write_text(''.join(
        f'{digest((DEST / name).read_bytes())}  {name}\n' for name in sorted(names)), encoding='utf-8')
    print(f'Cancelamento e remoção de app sem rede verificados em BIOS. Evidências em {DEST}')


if __name__ == '__main__':
    main()
