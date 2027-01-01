#!/usr/bin/env python3
"""Compara a grade e a lista nas duas interfaces de firmware e em dois temas."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from seven_disk import CONFIG

from check import CASES, OUT, compare, digest, require, run
from console_checks import expect, send_key
from desktop_checks import settle
from first_clicks import installed
from first_run_checks import source_sha
from install_checks import enter
from setup_gpt_checks import ISO, sha

DEST = OUT / 'pastas-visuais'


def exercise(case, size):
    width, height = size
    output = DEST / f'{width}x{height}' / case[0].lower()
    output.mkdir(parents=True, exist_ok=True)
    frames = {}

    def interact(send, tty, record, path, png, initial):
        enter(send, record, True)
        for theme in ('escuro', 'claro'):
            start = record.stat().st_size
            if theme == 'claro':
                for code in ('f6', 't', 'esc'):
                    send_key(send, code)
                expect(record, start, 'TEMA claro=true')
            for code in ('f2', 'h'):
                send_key(send, code)
            expect(record, start, 'ARQUIVOS local=inicio')
            for view in ('lista', 'grade'):
                if view == 'grade':
                    send_key(send, 'v')
                    expect(record, start, 'ARQUIVOS grade=true')
                name = f'{theme}-{view}'
                shot = settle(send, path, output / f'{name}.png', size)
                require(shot.size == size, 'Resolução divergente')
                frames[name] = digest(shot.tobytes())
            send_key(send, 'esc')
            expect(record, start, 'FECHAR Arquivos')
        require(len(set(frames.values())) == 4, 'A janela não mudou de tema ou visualização')

    with installed() as (disk, _):
        # O modelo GPT fixa 1024×768. Alterar só a resolução na cópia
        # anônima do teste, sem mudar o tamanho do arquivo no FAT.
        fd = disk.fileno()
        header = os.pread(fd, 8 * 1024 * 1024, 0)
        require(header.count(CONFIG) == 1, 'Configuração de vídeo ambígua')
        requested = f'{width}x{height}x32'.encode()
        config = CONFIG.replace(b'1024x768x32', requested)
        config += b'\n' * (len(CONFIG) - len(config))
        require(len(config) == len(CONFIG) and os.pwrite(fd, config, header.index(CONFIG)) == len(CONFIG),
                'Não foi possível ajustar a cópia da VM')
        result = run(None, case, output, [], 'first-run', disk=disk, disk_kind='zfs-setup',
                     resolution=size, script=interact)
    result['telas'] = frames
    return result


if __name__ == '__main__':
    before = source_sha()
    results = []
    for size in ((800, 600), (1280, 720)):
        with ThreadPoolExecutor(2) as pool:
            pair = list(pool.map(exercise, CASES[:2], [size, size]))
        compare(pair)
        require(pair[0]['telas'] == pair[1]['telas'], 'Desenho diferente entre BIOS e UEFI')
        results.extend(pair)
    require(source_sha() == before, 'Modelo alterado')
    report = dict(sistema_sha256=before, iso_sha256=sha(ISO), testes=results, rede=False)
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2) + '\n')
    print('16 telas de Arquivos nos dois temas e firmwares, em 800×600 e 1280×720.')
