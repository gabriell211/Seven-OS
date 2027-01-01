#!/usr/bin/env python3
"""Cria perfil GPT, edita o nome, cria pasta e comprova o retorno pelo PIN."""
from concurrent.futures import ThreadPoolExecutor
import json
import os

from check import CASES, OUT, compare, require, run
from console_checks import click, expect, move, send_key
from desktop_checks import settle
from first_clicks import installed
from first_run_checks import public_log, source_sha
from install_checks import enter
from setup_gpt_checks import ISO, sha

DEST = OUT / 'contas'


def exercise(case):
    with installed() as (disk, _):
        def session(create):
            folder = DEST / case[0].lower() / ('criar' if create else 'voltar')
            folder.mkdir(parents=True, exist_ok=True)

            def interact(send, tty, record, path, png, initial):
                enter(send, record, create)
                offset = record.stat().st_size
                send_key(send, 'f6')
                expect(record, offset, 'JANELA Ajustes')
                send_key(send, 'u')
                expect(record, offset, 'CONFIG pagina=10')
                if create:
                    send_key(send, 'n')
                    for key in ['backspace'] * 5 + list('aurora'):
                        send_key(send, key)
                    settle(send, path, folder / 'editar.png')
                    send_key(send, 'ret')
                    expect(record, offset, 'CONTA nome salvo')
                settle(send, path, folder / 'conta.png')
                send_key(send, 'p')
                expect(record, offset, 'CONFIG pagina=11')
                if create:
                    send_key(send, 'n')
                    for key in 'projetos':
                        send_key(send, key)
                    send_key(send, 'ret')
                    expect(record, offset, 'PASTA criada')
                settle(send, path, folder / 'pastas.png')
                send_key(send, 'esc')
                expect(record, offset, 'FECHAR Ajustes')
                send_key(send, 'f2')
                expect(record, offset, 'JANELA Arquivos')
                send_key(send, 'h')
                expect(record, offset, 'ARQUIVOS local=inicio')
                settle(send, path, folder / 'inicio.png')
                move(send, 'x', 630 - 512)
                move(send, 'y', 176 - 384)
                click(send)
                expect(record, offset, 'ARQUIVOS grade=true')
                settle(send, path, folder / 'grade.png')
                send_key(send, 'v')
                expect(record, offset, 'ARQUIVOS grade=false')
                # Documento pessoal pela barra lateral e subpasta por duplo clique.
                move(send, 'x', 177 - 630)
                move(send, 'y', 351 - 176)
                click(send)
                expect(record, offset, 'ARQUIVOS local=pasta')
                if create:
                    move(send, 'x', 541 - 177)
                    move(send, 'y', 176 - 351)
                    click(send)
                    expect(record, offset, 'CLIQUE 541 176')
                    for code in [*'estudos', 'ret']:
                        send_key(send, code)
                    expect(record, offset, 'ARQUIVOS pasta criada')
                    settle(send, path, folder / 'documentos.png')
                    move(send, 'x', 350 - 541)
                    move(send, 'y', 275 - 176)
                    start = record.stat().st_size
                    click(send)
                    require('ARQUIVOS local=pasta' not in expect(record, start, 'CLIQUE 350 275'),
                            'Um clique abriu a pasta')
                    click(send)
                    expect(record, start, 'ARQUIVOS local=pasta')
                    settle(send, path, folder / 'subpasta.png')
                    send_key(send, 'backspace')
                settle(send, path, folder / 'conteudo.png')
                log = public_log(record, offset)
                require(not any(x in log for x in (b'PANIC', b'ERRO', b'aurora', b'projetos', b'estudos')),
                        'Falha ou dados do perfil na serial')

            return run(None, case, folder, [], 'first-run' if create else 'restored',
                       disk=disk, disk_kind='zfs-setup', script=interact)

        first = session(True)
        body = os.pread(disk.fileno(), 1024, 1029 * 512)
        require(body[:8] == b'S7PREF03' and body[40:88] == b'aurora'.ljust(48, b'\0')
                and b'projetos' not in body and b'estudos' not in body, 'Dados fora da área prevista')
        before = os.pread(disk.fileno(), 3072, 1025 * 512)
        second = session(False)
        require(os.pread(disk.fileno(), 3072, 1025 * 512) == before,
                'O login alterou o diário de preferências')
        return first, second


if __name__ == '__main__':
    original = source_sha()
    with ThreadPoolExecutor(2) as pool:
        rows = list(pool.map(exercise, CASES[:2]))
    for phase in zip(*rows, strict=True):
        compare(phase)
    require(original == source_sha(), 'Imagem original alterada')
    report = dict(sistema_sha256=original, iso_sha256=sha(ISO), rede=False,
                  testes=[item for pair in rows for item in pair])
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2) + '\n')
    print('Edição do nome, pasta de sessão e retorno com o PIN verificados em BIOS e UEFI.')
