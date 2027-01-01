"""Abre e fecha o relatório pelo mouse UHCI e confere os temas nos dois firmwares."""
import argparse
import json

from check import CASES, OUT, compare, digest, require, run
from console_checks import click, expect, move, send_key
from desktop_checks import settle


def exercise(case, size):
    width, height = size
    dest = OUT / 'hardware' / 'painel' / case[0].lower()
    dest.mkdir(parents=True, exist_ok=True)
    shots = {}

    def script(send, tty, record, path, png, desktop):
        mark = record.stat().st_size
        send_key(send, "f6")
        expect(record, mark, "JANELA Ajustes")
        send_key(send, "3")
        expect(record, mark, "CONFIG pagina=3")
        # Centro da última linha e área de retorno na janela padrão.
        w, h = min(width-24, 970), min(height-142, 568)
        left = (width-w)//2 + min(265, max(172, w*265//970))
        top = (height-h)//2 - 18
        x = left + 106
        y = top + h*459//568
        move(send, 'x', x-width//2)
        move(send, 'y', y-height//2)
        click(send)
        expect(record, mark, "CONFIG pagina=13")
        expect(record, mark, "USB teclado ativo")
        expect(record, mark, "USB mouse ativo")
        expect(record, 0, "REDE ipv4=ativo")
        for name in ('escuro', 'claro'):
            if name == 'claro':
                send_key(send, 't')
                expect(record, mark, "TEMA claro=true")
            frame = settle(send, path, dest / f'{name}.png', size)
            shots[name] = digest(frame.tobytes())
        require(shots['escuro'] != shots['claro'], 'O tema não mudou')
        prev = record.stat().st_size
        move(send, 'y', top + h*523//568 - y)
        click(send)
        expect(record, prev, "CONFIG pagina=3")
        log = record.read_bytes()[mark:].decode().replace('\r', '')
        require(log.count('CLIQUE ') == 2 and 'PANIC' not in log, log)
        (dest / 'entrada.log').write_text(log)

    row = run(OUT / 'seven-genesis.iso', case, dest, [], 'normal', resolution=size, script=script,
              usb='piix4', network='user,id=eth0,restrict=on', nic='e1000e')
    row['temas'] = shots
    return row


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('size', choices=('800x600', '1024x768', '1280x720'))
    size = tuple(map(int, parser.parse_args().size.split('x')))
    rows = [exercise(case, size) for case in CASES[:2]]
    compare(rows)
    require(rows[0]['temas'] == rows[1]['temas'], 'Divergência entre firmwares')
    report = dict(iso_sha256=digest((OUT / 'seven-genesis.iso').read_bytes()), testes=rows)
    (OUT / 'hardware/painel/resultados.json').write_text(json.dumps(report, indent=2)+'\n')
    print('Painel de hardware OK', size)
