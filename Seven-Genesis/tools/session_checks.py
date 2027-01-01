#!/usr/bin/env python3
"""Exercita bloqueio e encerramento em uma segunda inicialização pelo disco.

Use GENESIS_OUT apontando para a compilação GPT do Seven Genesis. Cada
firmware cadastra o perfil de teste no assistente, encerra a VM e anexa
a mesma cópia anônima à próxima VM. Nenhuma VM recebe rede ou CD.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, expect, send_key
from desktop_checks import settle
from first_clicks import installed
from first_run_checks import (boot, journal, public_log, require_locked, source_sha,
                              type_pin, verify_disk, wait_pin, writes)
from setup_gpt_checks import ISO, sha

LOCKED = 'PRIMEIRO etapa=desbloqueio'
OPEN = 'PRIMEIRO desbloqueado'
CONFIRM = 'SESSAO confirmar saida'
LOCK = 'SESSAO bloqueada'
CLOSED = 'SESSAO encerrada'
NOTE = 'aurora'
MODE = (1024, 768)
# O relógio pode mudar enquanto a CPU emulada verifica o PIN.
WORKSPACE = (0, 48, MODE[0], MODE[1])


def session(case, disk, folder):
    folder.mkdir(parents=True, exist_ok=True)
    hashes, areas, counts = {}, {}, {}

    def test(send, tty, record, path, png, initial):
        def shot(label):
            image = settle(send, path, folder / (label + '.png'), MODE)
            hashes[label] = digest(image.tobytes())
            area = image.crop(WORKSPACE)
            areas[label] = digest(area.tobytes())
            return area

        def key(*chord, markers=()):
            offset = record.stat().st_size
            send_key(send, *chord)
            for marker in markers:
                expect(record, offset, marker)
            return offset

        def no_write(phase):
            counts[phase] = writes(send, counts, False)
            require(counts[phase] == counts['inicio'],
                    f'Gravação durante a sessão em {phase}')

        def wait_for_pin(label, offset):
            expect(record, offset, LOCKED)
            # Nem Esc nem atalhos da sessão devem expor a mesa ou Notas.
            key('esc')
            key('f4')
            protected = shot(label)
            require(protected.tobytes() == initial.crop(WORKSPACE).tobytes(),
                    f'A tela de bloqueio mudou ou deixou passar um atalho em {label}')
            type_pin(send)
            filled = shot(label + '-pin')
            require(changed(filled, protected.tobytes()) > 60,
                    'O preenchimento do campo não apareceu')
            before = public_log(record, offset)
            require(not any(marker in before for marker in
                            (OPEN.encode(), b'JANELA ', b'TERMINAL_', b'DUPLO ')),
                    'A sessão ficou acessível antes de confirmar o PIN')
            no_write(label)
            wait_pin(record, key('ret'), OPEN)

        def ask_logout(label, edited):
            key('ctrl', 'alt', 'delete', markers=(CONFIRM,))
            prompt = shot(label)
            require(changed(prompt, edited.tobytes()) > 1000,
                    'Ctrl+Alt+Delete não mostrou a confirmação')
            require(CLOSED.encode() not in public_log(record), 'Saída sem confirmação')
            no_write(label)
            return prompt

        expect(record, 0, 'MIDIA instalador=false')
        expect(record, 0, LOCKED)
        require_locked(record)
        counts['inicio'] = writes(send, counts, False)
        start = record.stat().st_size
        try:
            wait_for_pin('inicio', 0)
            desk = shot('mesa')
            key('f4', markers=('JANELA Notas',))
            empty = shot('nota-vazia')
            require(changed(empty, desk.tobytes()) > 10000, 'Notas não abriu')
            for ch in NOTE:
                key(ch)
            edited = shot('nota-editada')
            require(changed(edited, empty.tobytes()) > 80, 'A nota continuou vazia')
            no_write('edicao')

            # O atalho sozinho deve bloquear. Só a retomada exige PIN.
            offset = key('meta_l', 'l', markers=(LOCK, LOCKED))
            wait_for_pin('bloqueio', offset)
            require(shot('retomar').tobytes() == edited.tobytes(),
                    'A janela ou a nota não voltou ao desbloquear')
            no_write('retomada')

            first = ask_logout('sair', edited)
            key('esc')
            require(shot('cancelar').tobytes() == edited.tobytes(),
                    'Esc não preservou a janela com a nota')
            second = ask_logout('sair-novamente', edited)
            require(first.tobytes() == second.tobytes(), 'A confirmação mudou na segunda abertura')
            offset = key('ret', markers=(CLOSED, LOCKED))
            wait_for_pin('encerrada', offset)
            require(shot('nova-sessao').tobytes() == desk.tobytes(),
                    'A nova sessão herdou janelas da anterior')
            key('f4', markers=('JANELA Notas',))
            require(shot('nova-nota').tobytes() == empty.tobytes(),
                    'A nota sem salvar reapareceu depois de encerrar a sessão')

            send('stop')
            no_write('fim')
            log = public_log(record)
            for marker, expected in ((LOCKED, 3), (OPEN, 3), (LOCK, 1), (CONFIRM, 2),
                                     (CLOSED, 1), ('JANELA Notas', 2), ('GENESIS_READY', 1)):
                require(log.count(marker.encode()) == expected, f'Sequência divergente em {marker}')
            require(not any(marker in log for marker in
                            (b'PANIC', b'ERRO', b'PRIMEIRO salvo', b'PRIMEIRO falha=',
                             b'PERFIL salvo', b'TERMINAL_', b'DUPLO ', NOTE.encode())),
                    'Falha, gravação ou conteúdo privado na serial')
        finally:
            (folder / 'interacao.log').write_bytes(public_log(record, start))

    row = run(None, case, folder, [], 'restored', disk=disk, disk_kind='zfs-setup',
              resolution=MODE, script=test)
    return dict(row, capturas=hashes, area_rgb_sha256=areas, qmp_bytes_gravados=counts,
                desbloqueios=3, retomada_intacta=True, cancelamento_intacto=True,
                nova_sessao_sem_nota=True)


def exercise(case, output):
    with installed() as (disk, blank):
        first = boot(case, disk, output, 'primeiro-acesso')
        before = verify_disk(disk)
        require(before == first['disco'] and before['setores_alterados'] == [1025, 1026],
                'O cadastro precisa produzir uma geração no diário')
        settings = journal(disk, False)
        require(settings == first['ajustes'], 'O cadastro do perfil não persistiu')
        row = session(case, disk, output / case[0].lower() / 'sessao')
        after = verify_disk(disk)
        require(before == after and settings == journal(disk, False),
                'O desbloqueio ou encerramento alterou a GPT ou as preferências')
        return dict(cadastro=first, sessao=row, inicial=blank, antes=before, depois=after)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--firmware', choices=('BIOS', 'UEFI'), help='padrão ambos')
    parser.add_argument('--output', type=Path, default=OUT / 'sessoes')
    args = parser.parse_args()
    output = args.output.resolve()
    cases = [(*case[:4], 64 if case[0] == 'BIOS' else 128) for case in CASES[:2]
             if not args.firmware or case[0] == args.firmware]
    original, image = source_sha(), sha(ISO)
    with ThreadPoolExecutor(len(cases)) as jobs:
        results = list(jobs.map(lambda case: exercise(case, output), cases))
    if len(results) == 2:
        compare([item['sessao'] for item in results])
        require(results[0]['sessao']['area_rgb_sha256'] == results[1]['sessao']['area_rgb_sha256'],
                'A área de trabalho divergiu entre BIOS e UEFI')
        require(results[0]['cadastro']['ajustes']['sal_sha256'] !=
                results[1]['cadastro']['ajustes']['sal_sha256'], 'Sal repetido entre perfis')
    require(original == source_sha() and image == sha(ISO), 'Uma mídia de origem mudou')
    report = dict(sistema_sha256=original, iso_sha256=image, rede=False, iso_anexada=False,
                  area_comparada_xyxy=WORKSPACE, inicializacoes=2*len(results), testes=results)
    (output / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n',
                                            encoding='utf-8')
    print(f'{len(results)} sessões com bloqueio, retomada, cancelamento e saída conferidas.')


if __name__ == '__main__':
    main()
