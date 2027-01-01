#!/usr/bin/env python3
"""Interage pelo mouse e teclado PS/2, sem invocar a lógica interna do desktop."""
import json
import time
from check import OUT, CASES, digest, require, run
from console_checks import click, event, expect, move, send_key, changed
from desktop_checks import settle

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'janelas'


def exercise(case):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    evidence = {}

    def script(send, tty, record, path, png, frame):
        x, y = 512, 384
        start = record.stat().st_size

        def shoot(label):
            pic = settle(send, path, folder / f'{label}.png')
            evidence[label] = digest(pic.tobytes())
            return pic

        def keys(*codes):
            for code in codes:
                send_key(send, code)

        def go(u, v):
            nonlocal x, y
            move(send, 'x', u-x)
            move(send, 'y', v-y)
            x, y = u, v
            time.sleep(.09)

        def hit(u, v, marker=None):
            go(u, v)
            begin = record.stat().st_size
            click(send)
            expect(record, begin, f'CLIQUE {u} {v}')
            if marker:
                expect(record, begin, marker)

        def double(u, v, ext):
            go(u, v)
            begin = record.stat().st_size
            click(send)
            log = expect(record, begin, f'CLIQUE {u} {v}')
            require('DUPLO ' not in log, log)
            click(send)
            expect(record, begin, f'DUPLO {ext} retorno=42 texto=Ola do {ext.upper()}')
            shoot('resultado-'+ext)
            keys('esc')
            expect(record, begin, 'PAINEL_FECHADO')

        # Procura Notas pelo nome e abre com Enter.
        hit(460, 718, 'JANELA Busca')
        keys('n', 'o', 't')
        shoot('busca')
        marker = record.stat().st_size
        keys('ret')
        expect(record, marker, 'JANELA Notas')
        keys(*'genesis')
        initial = shoot('nota')
        # Move Notas pelo título. O ponteiro percorre 112 × 59 px.
        go(304, 213)
        event(send, 'btn', button='left', down=True)
        time.sleep(.15)
        go(192, 154)
        event(send, 'btn', button='left', down=False)
        shifted = shoot('movida')
        require(changed(shifted, initial.tobytes()) > 40000, 'Notas não foi movida')
        require(shifted.crop((99, 191, 283, 219)).tobytes() ==
                initial.crop((211, 250, 395, 278)).tobytes(), 'Texto mudou ao arrastar')

        # 6 × 7 por cliques. Compara o visor com a digitação direta de 42.
        hit(634, 718, 'JANELA Calculadora')
        for u, v in ((723, 400), (790, 348), (589, 348), (745, 504)):
            hit(u, v)
        result = shoot('duas-janelas')
        keys('c', '4', '2')
        direct = shoot('direto')
        region = (565, 222, 835, 269)
        require(direct.crop(region).tobytes() == result.crop(region).tobytes(),
                'O visor de 6 vezes 7 difere de 42')
        keys('backspace')
        changed_value = shoot('digito')
        require(changed_value.crop(region).tobytes() != result.crop(region).tobytes(),
                'Visor estático')
        keys('2')
        hit(752, 180, 'JANELA Calculadora Minimize')
        reduced = shoot('minimizada')
        require(changed(reduced, direct.tobytes()) > 50000, 'Janela não minimizou')
        hit(634, 718, 'JANELA Calculadora')
        reopened = shoot('reaberta')
        require(reopened.crop(region).tobytes() == result.crop(region).tobytes(),
                'Calculadora perdeu o resultado')
        hit(786, 180, 'JANELA Calculadora Maximize')
        enlarged = shoot('maximizada')
        require(changed(enlarged, reopened.tobytes()) > 200000, 'Janela não maximizou')
        hit(957, 60, 'JANELA Calculadora Maximize')
        hit(820, 180, 'FECHAR Calculadora')
        keys('esc')
        require(shoot('fechadas').tobytes() == frame.tobytes(), 'Mesa não foi restaurada')
        # Abre o EXE a partir de Arquivos e localiza o APK pela extensão.
        hit(344, 718, 'JANELA Arquivos')
        shoot('arquivos')
        double(370, 344, 'exe')
        keys('esc')
        keys('a', 'p', 'k')
        shoot('busca-apk')
        double(476, 252, 'apk')
        keys('f6', 'c')
        expect(record, start, 'CONTRASTE ativo=true')
        shoot('alto-contraste')
        keys('c', 'esc')
        require(shoot('fim').tobytes() == frame.tobytes(), 'Desktop diferente ao final')
        log = record.read_bytes()[start:].decode().replace('\r','')
        require('PANIC' not in log and 'ERRO' not in log and log.count('DUPLO ')==2, log)
        (folder/'interacao.log').write_text(log, encoding='utf-8')

    report = run(ISO,case,folder,[],'normal',script=script)
    report.update(capturas=evidence,duplos_cliques=2)
    return report


def main():
    results = [exercise(case) for case in CASES[:2]]
    for label in results[0]['capturas']:
        if label != 'alto-contraste':  # Ajustes identifica o firmware em uso.
            require(results[0]['capturas'][label] == results[1]['capturas'][label],
                    'Imagens BIOS e UEFI divergentes em '+label)
    (DEST/'resultados.json').write_text(json.dumps(
        dict(iso_sha256=digest(ISO.read_bytes()),testes=results),
        ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    print('Foco, arraste, Dock, busca, visor, controles e alto contraste em BIOS e UEFI.')


if __name__ == '__main__':
    main()
