#!/usr/bin/env python3
"""Localiza um app instalado, abre com Enter e usa sua janela sem placa de rede."""
import json
from pathlib import Path
import tempfile
import time

from check import CASES, OUT, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from network_checks import FONT, LOCAL, verify_text
from orbit_install_checks import LABEL, MODE, RTC, SHORTCUT, SITE_DOCK, standalone
from orbit_offline_apps import prepare

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'orbit-busca-apps'
HOST = '10.0.2.90'
QUERY = '10.0'
RESULT = 'Aplicativo'
SEARCH = ((QUERY, 2, 331, 192), (HOST, 1, 347, 243),
          (RESULT, 0, 719 - sum(FONT[9 * (ord(ch) - 32) + 8] for ch in RESULT), 243))
OFFLINE = (('Sem acesso à internet', 3, 192, 140),
           ('Confira a conexão e recarregue a página.', 2, 192, 174),
           ('Arquivos locais funcionam sem internet.', 2, 192, 208),
           ('Abrir uma página local', 1, 192, 242), ('Voltar ao início', 1, 192, 276))
NORMAL = ((HOST, 1, 106, 96), *OFFLINE)
LARGE = ((HOST, 1, 48, 52), *((s, f, x, y - 44) for s, f, x, y in OFFLINE))
WINDOW = (62, 83, 962, 310)
DOCK = (804, 696, 862, 758)
APP = 'Aplicativo da web'
TOGGLE = 'JANELA ' + APP + ' Maximize'


def exercise(folder, disk):
    captures, clicks, checks = {}, [], {}

    def script(send, tty, record, path, png, desktop):
        del tty, png
        pos = (512, 384)
        start = record.stat().st_size

        def hit(x, y, marker):
            nonlocal pos
            move(send, 'x', x-pos[0])
            move(send, 'y', y-pos[1])
            pos = (x, y)
            time.sleep(.23)
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f'CLIQUE {x} {y}\n')
            expect(record, offset, marker + '\n')
            clicks.append([x, y])

        def save(name, picture, box, glyphs=()):
            crop = picture.crop(box)
            crop.save(DEST / (name + '.png'))
            captures[name] = dict(recorte_xyxy=list(box), rgb_sha256=digest(crop.tobytes()),
                                  glifos=list(glyphs))

        def shot(name, box, labels, ready=None):
            previous = None
            detail = ''
            deadline = time.monotonic() + 25
            while time.monotonic() < deadline:
                time.sleep(.16)
                pic = snapshot(send, path)
                require(pic.size == MODE, 'Resolução inesperada na Busca')
                if pic == previous and (ready is None or ready(pic)):
                    try:
                        glyphs = [dict(texto=text, fonte=font, xy=[x, y],
                                       **verify_text(pic, text, font, y, x=x))
                                  for text, font, x, y in labels]
                    except RuntimeError as exc:
                        detail = str(exc)
                    else:
                        save(name, pic, box, glyphs)
                        return pic
                previous = pic
            raise RuntimeError(f'Quadro ausente em {name}. {detail}')

        try:
            expect(record, 0, 'PERFIL lido bytes=64 claro=false contraste=false br=true\n')
            expect(record, 0, 'ORBIT atalhos=1\n')
            shot('atalho', SHORTCUT, LABEL, lambda p: p == desktop)
            save('dock-inicial', desktop, DOCK)
            send_key(send, 'f1')
            expect(record, start, 'JANELA Busca\n')
            for code in ('1', '0', 'dot', '0'):
                time.sleep(.13)
                send_key(send, code)
            shot('busca', (272, 128, 752, 285), SEARCH)
            send_key(send, 'ret')
            expect(record, start, 'ORBIT app aberto\n')
            app = shot('aplicativo', WINDOW, NORMAL)
            require(standalone(app), 'A janela exibiu barras do navegador')
            save('dock-aberto', app, DOCK)
            pixels = changed(app.crop(SITE_DOCK), desktop.crop(SITE_DOCK).tobytes())
            require(pixels > 650, 'O app não apareceu no Dock')
            checks['pixels_dock'] = pixels

            hit(899, 104, TOGGLE)
            large = shot('maximizado', (4, 39, 1020, 266), LARGE)
            body = app.crop((182, 134, 842, 304))
            require(large.crop((182, 90, 842, 260)) == body, 'Conteúdo alterado ao maximizar')
            checks['corpo_rgb_sha256'] = digest(body.tobytes())
            hit(957, 60, TOGGLE)
            restored = shot('restaurado', WINDOW, NORMAL)
            require(restored.crop((62, 83, 962, 649)) == app.crop((62, 83, 962, 649))
                    and restored.crop(DOCK) == app.crop(DOCK) == large.crop(DOCK),
                    'A janela ou o Dock mudou ao restaurar')

            hit(933, 104, 'FECHAR ' + APP)
            # Excluir o relógio e a pequena área ocupada pelo ponteiro após o clique.
            regions = [(0, 48, 1024, 100), (0, 100, 929, 136),
                       (963, 100, 1024, 136), (0, 136, 1024, 768)]
            final = shot('atalho-final', SHORTCUT, LABEL,
                         lambda p: all(p.crop(r) == desktop.crop(r) for r in regions))
            save('dock-final', final, DOCK)
        finally:
            data = record.read_bytes()
            first = data.find(b'Seven Genesis\r\n')
            log = data[max(0, first):].decode(errors='replace').replace('\r', '')
            (DEST / 'interacao.log').write_text(log, encoding='utf-8')

        require(not any(t in log for t in ('PANIC', 'ERRO', 'INTERNET ', 'REDE ', 'rtl8139',
                                            'NAVEGADOR origem=', 'JANELA Seven Orbit', 'PERFIL salvo')),
                'Falha, navegação ou alteração de perfil inesperada na serial')
        actions = ['JANELA Busca', 'FECHAR Busca', 'JANELA ' + APP, 'ORBIT app aberto',
                   'CLIQUE 899 104', TOGGLE, 'CLIQUE 957 60', TOGGLE,
                   'CLIQUE 933 104', 'FECHAR ' + APP]
        require(log.partition('GENESIS_READY\n')[2].splitlines() == actions,
                f'Ações divergentes na serial\n{log}')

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
    with tempfile.TemporaryDirectory(prefix='orbit-search-') as temp:
        folder = Path(temp)
        disk = folder / 'perfil.raw'
        initial = prepare(disk)
        row = exercise(folder, disk)
        final = disk.read_bytes()
        require(initial == final, 'O uso do app alterou o perfil offline')
    require(sha == digest(ISO.read_bytes()), 'A ISO mudou durante o ensaio')
    result = dict(iso_sha256=sha, rede=False, rtc=RTC, url=LOCAL, busca=QUERY,
                  perfil_inicial_sha256=digest(initial), perfil_final_sha256=digest(final),
                  testes=[row])
    (DEST / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n',
                                          encoding='utf-8')
    names = ['interacao.log', row['caso']+'.log', 'resultados.json',
             *(key+'.png' for key in row['capturas'])]
    (DEST / 'evidencias.sha256').write_text(''.join(
        f'{digest((DEST / name).read_bytes())}  {name}\n' for name in sorted(names)), encoding='utf-8')
    print(f'Busca, janela própria e perfil sem rede verificados em BIOS. Evidências em {DEST}')


if __name__ == '__main__':
    main()
