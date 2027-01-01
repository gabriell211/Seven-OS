"""Contas, permissões e pastas em reinícios frios de duas VMs sem rede."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os

from check import CASES, OUT, require, run
from console_checks import click, expect, move, send_key
from desktop_checks import settle
from first_clicks import installed
from first_run_checks import PIN, WRONG_PIN, public_log, require_locked, source_sha, wait_pin
from install_checks import enter
from setup_gpt_checks import ISO, sha
from seven_disk import MIB

DEST = OUT / 'usuarios'
OTHER = '5086'


def exercise(case):
    root = DEST / case[0].lower()
    with installed() as (disk, _):
        def session(phase):
            folder = root / phase
            folder.mkdir(parents=True, exist_ok=True)

            def interact(send, tty, record, path, png, initial):
                def keys(*codes, event=None):
                    start = record.stat().st_size
                    for code in codes:
                        send_key(send, code)
                    if event:
                        if event.startswith(('PRIMEIRO', 'USUARIOS')):
                            wait_pin(record, start, event)
                        else:
                            expect(record, start, event)

                if phase == 'convidado':
                    require_locked(record)
                    keys('tab', event='PESSOAS selecao alterada')
                    keys(*OTHER, 'ret', event='PRIMEIRO desbloqueado')
                elif phase in ('outra', 'recuperada'):
                    require_locked(record)
                    keys('tab', event='PESSOAS selecao alterada')
                    keys(*(PIN if phase == 'outra' else OTHER), 'ret', event='PRIMEIRO pin incorreto')
                    require_locked(record)
                    keys(*(OTHER if phase == 'outra' else WRONG_PIN), 'ret', event='PRIMEIRO desbloqueado')
                else:
                    enter(send, record, phase == 'criar')
                start = record.stat().st_size
                keys('f2', 'h', event='ARQUIVOS local=inicio')
                if phase == 'convidado':
                    keys('n', *'visita', 'ret', event='ARQUIVOS pasta criada')
                elif phase in ('criar', 'outra'):
                    keys('n', *'projetos', 'ret', event='PESSOAS confirmado')
                    expect(record, start, 'ARQUIVOS pasta criada')
                elif phase in ('retorno', 'recuperada'):
                    keys('n', *'projetos', 'ret')
                    settle(send, path, folder / 'existente.png')
                    keys('esc', 'n', *'pessoal', 'ret', event='PESSOAS confirmado')
                    require(public_log(record, start).count(b'ARQUIVOS pasta criada') == 1,
                            'A pasta original não voltou')
                settle(send, path, folder / 'pastas.png')
                keys('f6', 'u', 'g', event='CONFIG pagina=12')
                if phase == 'criar':
                    move(send, 'x', 894 - 512)
                    move(send, 'y', 585 - 384)
                    click(send)
                    expect(record, start, 'CLIQUE 894 585')
                    keys(*'bia', 'ret', *OTHER, 'ret', *OTHER, 'ret')
                    keys(*WRONG_PIN, 'ret', event='USUARIOS PIN recusado')
                    keys(*PIN, 'ret', event='USUARIOS salvo')
                elif phase == 'outra':
                    keys('n', event='USUARIOS acesso recusado')
                elif phase == 'retorno':
                    keys('s', 'a', 'd', *PIN, 'ret', event='USUARIOS salvo')
                    settle(send, path, folder / 'desativada.png')
                    keys('a', 'x', 'v', *PIN, 'ret', event='USUARIOS salvo')
                elif phase == 'restaurar':
                    keys('s', 'p', *WRONG_PIN, 'ret', *WRONG_PIN, 'ret',
                         *PIN, 'ret', event='USUARIOS salvo')
                elif phase == 'recuperada':
                    keys('a', event='USUARIOS acesso recusado')
                elif phase == 'excluir':
                    keys('s', 'a', 'x', 'x')
                    settle(send, path, folder / 'confirmacao.png')
                    keys(*PIN, 'ret', event='USUARIOS salvo')
                    keys('n', *'bia', 'ret', *OTHER, 'ret', *OTHER, 'ret', *PIN, 'ret',
                         event='USUARIOS salvo')
                    keys('a', 'a', *PIN, 'ret', event='USUARIOS salvo')
                    settle(send, path, folder / 'admin.png')
                    keys('a', 'v', *PIN, 'ret', event='USUARIOS salvo')
                elif phase == 'convidado':
                    keys('n', event='USUARIOS acesso recusado')
                    require(b'PESSOAS confirmado' not in public_log(record, start),
                            'Publicação de dados de convidado')
                settle(send, path, folder / 'usuarios.png')
                log = public_log(record, start)
                require(not any(x in log for x in (b'PANIC', b'gravacao recusada', b'projetos',
                                                    b'bia', OTHER.encode())), 'Falha ou dados na serial')

            return run(None, case, folder, [], 'first-run' if phase == 'criar' else 'restored',
                       disk=disk, disk_kind='zfs-setup', script=interact)

        results = [session(stage) for stage in ('criar', 'outra', 'retorno')]
        if os.environ.get('GENESIS_ZDB_TEST') == '1':
            oracle = root / 'oracle'
            oracle.mkdir()
            with (oracle / 'pessoas.raw').open('xb') as out:
                for offset in range(371, 499):
                    chunk = os.pread(disk.fileno(), MIB, offset * MIB)
                    require(len(chunk) == MIB, 'Partição truncada')
                    out.write(chunk)
        results.extend(session(stage) for stage in ('restaurar', 'recuperada', 'excluir'))
        def pool_sha():
            digest = hashlib.sha256()
            for offset in range(371, 499):
                digest.update(os.pread(disk.fileno(), MIB, offset * MIB))
            return digest.digest()

        before = pool_sha()
        results.append(session('convidado'))
        require(before == pool_sha(), 'Sessão convidada alterou Seven Dados')
        return results


if __name__ == '__main__':
    original = source_sha()
    with ThreadPoolExecutor(2) as pool:
        results = list(pool.map(exercise, CASES[:2]))
    require(source_sha() == original, 'Modelo alterado')
    (DEST / 'resultados.json').write_text(json.dumps(dict(
        sistema_sha256=original, iso_sha256=sha(ISO), rede=False, testes=results), indent=2) + '\n')
    print('Contas, autorização e pastas verificadas em BIOS e UEFI.')
