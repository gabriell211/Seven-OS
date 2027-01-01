#!/usr/bin/env python3
"""Uma instalação sem cadastro e sem escrita deve permanecer bloqueada."""
from concurrent.futures import ThreadPoolExecutor
import json

from check import CASES, OUT, compare, require, run
from console_checks import send_key
from desktop_checks import settle
from first_clicks import installed
from first_run_checks import require_locked, source_sha, verify_disk, writes
from setup_gpt_checks import ISO, sha

DEST = OUT / 'cadastro-bloqueado'


def exercise(case):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    counts = {}

    def test(send, tty, record, path, png, initial):
        before = writes(send, counts, case[0] == 'BIOS')
        for key in ('esc', 'f4', 'f3', '1', '2', '3', '4', 'ret'):
            send_key(send, key)
        after = settle(send, path, folder / 'apos-atalhos.png', initial.size)
        require_locked(record)
        require(after.tobytes() == initial.tobytes(), 'O formulário bloqueado mudou')
        require(writes(send, counts, case[0] == 'BIOS') == before == 0,
                'Disco somente leitura alterado')

    with installed() as (disk, blank):
        row = run(None, case, folder, [], 'blocked', disk=disk,
                  disk_kind='zfs-setup-ro', script=test)
        require(verify_disk(disk) == blank, 'Disco alterado antes do cadastro')
        return row


if __name__ == '__main__':
    source, iso = source_sha(), sha(ISO)
    with ThreadPoolExecutor(2) as pool:
        rows = list(pool.map(exercise, CASES[:2]))
    compare(rows)
    require(source_sha() == source and sha(ISO) == iso, 'Origem modificada')
    report = dict(sistema_sha256=source, iso_sha256=iso, rede=False, testes=rows)
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2) + '\n')
    print('Cadastro sem escrita bloqueado em BIOS e UEFI.')
