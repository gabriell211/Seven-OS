#!/usr/bin/env python3
"""Primeiro acesso com mouse PS/2. Usa apenas cópias anônimas da GPT local."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile
import time

from check import (CASES, OUT, QEMU, command, compare, digest, firmware, receive,
                   require, run, setup_fd)
from console_checks import changed, event, expect, move, record_uart, send_key
from desktop_checks import settle
from first_run_checks import (END, MARK, PREFS, START, SYSTEM, compare_profiles, journal,
                              public_log, require_locked, source_sha, type_pin, verify_disk,
                              wait_pin, writes)
from personal_disk import GPT_SIZE, gpt_marker
from setup_gpt_checks import ISO, sha
from seven_disk import MIB, SECTOR

MODE = (1024, 768)
NEXT = (705, 554)
BACK = (300, 554)
ADVANCE = (767, 574)
POWER = (968, 712)
MENU = (800, 598, 994, 684)
ORB = (191, 288, 339, 432)


@contextmanager
def installed():
    """Reproduz o disco entregue pelo instalador após o MBR, sem alterar o modelo."""
    with TemporaryFile() as disk:
        disk.truncate(GPT_SIZE)
        zeros = bytes(MIB)
        with SYSTEM.open('rb') as template:
            for pos in range(0, GPT_SIZE, MIB):
                chunk = template.read(MIB)
                require(len(chunk) == MIB, 'Modelo de disco truncado')
                if chunk != zeros:
                    require(os.pwrite(disk.fileno(), chunk, pos) == MIB, 'Cópia incompleta')
        fd = disk.fileno()
        require(os.pread(fd, END - MARK, MARK) == bytes(END - MARK),
                'A área reservada do modelo já tem dados')
        require(os.pwrite(fd, gpt_marker(1024), MARK) == SECTOR, 'Marcador incompleto')
        setup_fd(disk)
        before = verify_disk(disk)
        require(not before['setores_alterados'], 'O diário não começou vazio')
        yield disk, before


class Pointer:
    def __init__(self, send, record):
        self.send, self.record = send, record
        self.x, self.y = MODE[0] // 2, MODE[1] // 2
        self.clicks = []

    def hit(self, xy, expected=None, *, power=False):
        x, y = xy
        move(self.send, 'x', x - self.x)
        move(self.send, 'y', y - self.y)
        self.x, self.y = xy
        time.sleep(.12)
        start = self.record.stat().st_size
        event(self.send, 'btn', button='left', down=True)
        try:
            # A serial acompanha as etapas. Os menus são conferidos pelos pixels.
            if expected and expected.startswith(('etapa=acessibilidade', 'desbloqueado', 'salvo ')):
                wait_pin(self.record, start, 'PRIMEIRO ' + expected)
            elif expected:
                expect(self.record, start, 'PRIMEIRO ' + expected)
            elif not power:
                time.sleep(.24)
        finally:
            if not power:
                event(self.send, 'btn', button='left', down=False)
                time.sleep(.14)
        self.clicks.append([x, y])
        return start


def difference(a, b, box):
    return changed(a.crop(box), b.crop(box).tobytes())


def unlock(case, folder, disk, before):
    """Entrar pelo botão na mesma GPT sem registrar novas preferências."""
    folder.mkdir(parents=True, exist_ok=True)
    stats, photos, clicks = {}, {}, []

    def test(send, tty, record, path, png, initial):
        start = record.stat().st_size
        pointer = Pointer(send, record)
        expect(record, 0, 'PRIMEIRO restaurado ' + PREFS + ' somente_leitura=false')
        expect(record, 0, 'PRIMEIRO etapa=desbloqueio')
        stats['inicio'] = writes(send, stats, False)
        try:
            pointer.hit((600, 380))
            type_pin(send)
            filled = settle(send, path, folder / 'preenchido.png', MODE)
            photos['preenchido'] = digest(filled.tobytes())
            require(difference(filled, initial, (552, 360, 762, 400)) > 80,
                    'O campo do PIN não reagiu')
            require_locked(record)
            pointer.hit(ADVANCE, 'desbloqueado')
            expect(record, start, 'RELOGIO 10:07')
            desktop = settle(send, path, folder / 'mesa.png', MODE)
            photos['mesa'] = digest(desktop.tobytes())
            require(changed(desktop, initial.tobytes()) > 10000, 'A mesa não abriu')
            send('stop')
            stats['fim'] = writes(send, stats, False)
            require(stats['fim'] == stats['inicio'], 'O desbloqueio gravou dados')
            log = public_log(record)
            require(log.count(b'PRIMEIRO desbloqueado') == 1 and not any(
                s in log for s in (b'PRIMEIRO salvo ', b'PRIMEIRO falha=', b'ERRO', b'PANIC')),
                'Falha no desbloqueio pelo mouse')
        finally:
            clicks.extend(pointer.clicks)
            (folder / 'interacao.log').write_bytes(public_log(record, start))

    row = run(None, case, folder, [], 'restored', disk=disk, disk_kind='zfs-setup', script=test)
    after = verify_disk(disk)
    require(before == after, 'O disco mudou ao desbloquear')
    return dict(row, disco=after, cliques=clicks, capturas=photos, qmp_bytes_gravados=stats)


def profile(case, folder):
    folder.mkdir(parents=True, exist_ok=True)
    stats, photos, clicks = {}, {}, []

    def test(send, tty, record, path, png, initial):
        pointer = Pointer(send, record)
        click = pointer.hit

        def shot(name):
            frame = settle(send, path, folder / (name + '.png'), MODE)
            photos[name] = digest(frame.tobytes())
            return frame

        def unchanged(name):
            stats[name] = writes(send, stats, False)
            require(stats[name] == stats['inicio'], f'Gravação prematura em {name}')
            require(os.pread(disk.fileno(), END - START, START) == bytes(END - START),
                    f'Diário modificado em {name}')

        def enter_pin():
            click((600, 380))
            type_pin(send)
            click((600, 474))
            type_pin(send)
            click(ADVANCE, 'etapa=acessibilidade')

        start = record.stat().st_size
        expect(record, 0, 'PRIMEIRO etapa=boas-vindas')
        stats['inicio'] = writes(send, stats, False)
        try:
            click(NEXT, 'etapa=regiao')
            form = shot('acesso')
            require(changed(form, initial.tobytes()) > 10000, 'Faltou o formulário')
            click(ADVANCE)
            empty = shot('obrigatorio')
            require(difference(empty, form, (452, 500, 872, 540)) > 50,
                    'O campo vazio não exibiu o aviso')
            click((837, 286))
            language = shot('idioma')
            require(difference(language, empty, (460, 320, 870, 354)) > 2000,
                    'O menu de idioma não abriu')
            click((600, 338))
            closed = shot('idioma-selecionado')
            require(difference(closed, language, (460, 320, 870, 354)) > 2000,
                    'Selecionar o idioma não fechou o menu')
            click((837, 380))
            keyboard = shot('teclados')
            require(difference(keyboard, closed, (455, 414, 868, 482)) > 3500,
                    'O menu de teclados não abriu')
            click((644, 470), 'br=false')
            other = shot('teclado-eua')
            require(difference(other, form, (500, 361, 764, 400)) > 200, 'O teclado não mudou')
            click((837, 380))
            click((644, 432), 'br=true')
            click((600, 474))
            # Uma inicial provisória e o nome sem a inicial. Clicar no
            # início do texto, substituir e conferir a mudança no avatar.
            for key in 'xabriel':
                send_key(send, key)
            old = shot('inicial-x')
            click((498, 474))
            send_key(send, 'delete')
            send_key(send, 'shift', 'g')
            current = shot('inicial-g')
            require(difference(current, old, ORB) > 250, 'A inicial não acompanhou a edição')
            click((812, 474))
            send_key(send, 'spc')
            send_key(send, 'shift', 'f')
            for key in ('r', 'a', 'n', 'semicolon', 'a'):
                send_key(send, key)
            named = shot('nome')
            require(difference(named, current, ORB) == 0, 'O sobrenome mudou a inicial')
            click((265, 360))
            send_key(send, 'f4')  # Oculta o ponteiro sem sair do assistente.
            require(shot('avatar').tobytes() == named.tobytes(), 'O avatar abriu outra tela')
            click((265, 574), 'etapa=boas-vindas')
            click(NEXT, 'etapa=regiao')
            send_key(send, 'f4')
            require(shot('voltar').tobytes() == named.tobytes(), 'O nome se perdeu ao voltar')
            click((908, 712), 'contraste=true')
            require(changed(shot('contraste'), named.tobytes()) > 10000, 'Contraste sem efeito')
            click((908, 712), 'contraste=false')
            click(POWER)
            popup = shot('energia')
            require(difference(popup, named, MENU) > 4000, 'Faltou o menu de energia')
            click((741, 646))
            require(difference(shot('fechar-energia'), named, MENU) == 0,
                    'Clicar fora não fechou o menu de energia')
            unchanged('perfil')
            click(ADVANCE, 'etapa=pin')
            empty_pin = shot('pin')
            enter_pin()
            click((512, 446), 'contraste=true')
            shot('alto-contraste')
            click((512, 374), 'contraste=false')
            click(BACK, 'etapa=pin')
            require(difference(shot('pin-ao-voltar'), empty_pin, (452, 352, 878, 496)) == 0,
                    'Voltar não limpou os dois campos do PIN')
            unchanged('pin')
            enter_pin()
            click(NEXT, 'etapa=aparencia')
            for x, theme, label in [(686, 3, 'automatico'), (338, 2, 'escuro'), (512, 1, 'claro')]:
                click((x, 401), f'tema={theme}')
                shot(label)
            require(len({photos[k] for k in ('automatico', 'escuro', 'claro')}) == 3,
                    'As escolhas de tema não mudaram a tela')
            click(NEXT, 'etapa=resumo')
            review = shot('resumo')
            click(BACK, 'etapa=aparencia')
            click(NEXT, 'etapa=resumo')
            require(shot('rever').tobytes() == review.tobytes(), 'O resumo mudou ao voltar')
            unchanged('resumo')
            log = public_log(record)
            require(not any(k in log for k in (b'PRIMEIRO salvo', b'JANELA ', b'DUPLO ',
                                              b'TERMINAL_', b'RELOGIO ')), 'Sessão antecipada')
            click(NEXT, 'salvo ' + PREFS)
            expect(record, start, 'RELOGIO 10:07')
            require(changed(shot('mesa'), review.tobytes()) > 10000, 'A mesa não abriu')
            send('stop')
            stats['fim'] = writes(send, stats, False)
            require(stats['fim'] - stats['inicio'] == 3 * SECTOR, 'Escrita além do registro')
            log = public_log(record)
            require(log.count(b'PRIMEIRO salvo ') == 1 and not any(
                msg in log for msg in (b'PANIC', b'ERRO', b'PRIMEIRO falha=')),
                'Erro de primeiro acesso')
        finally:
            clicks.extend(pointer.clicks)
            (folder / 'interacao.log').write_bytes(public_log(record, start))

    with installed() as (disk, before):
        row = run(None, case, folder, [], 'first-run', disk=disk, disk_kind='zfs-setup', script=test)
        after = verify_disk(disk)
        require(after['setores_alterados'] == [1025, 1026], 'Setores inesperados')
        return dict(row, antes=before, disco=after, ajustes=journal(disk, False), cliques=clicks,
                    capturas=photos, qmp_bytes_gravados=stats,
                    desbloqueio=unlock(case, folder / 'desbloqueio', disk, after))


def power_test(case, folder):
    """Um reset de verdade, seguido de S5. Não pedir reset ou desligamento ao QMP."""
    fw, chipset, gpu, _, ram = case
    folder.mkdir(parents=True, exist_ok=True)
    with installed() as (disk, before), TemporaryDirectory(prefix='sgp-') as tmp:
        root = Path(tmp)
        record, path, monitor = root / 'serial', root / 'frame.ppm', root / 'qmp'
        fd = setup_fd(disk)
        args = [QEMU, '-machine', chipset, '-accel', 'tcg', '-cpu', 'qemu64', '-m', str(ram),
                '-smp', '1', '-display', 'none', '-no-shutdown', '-nic', 'none', '-vga', 'none',
                '-device', gpu, '-boot', 'order=c', '-rtc', 'base=2026-12-30T10:07:00,clock=vm',
                '-qmp', f'unix:{monitor},server=on,wait=off',
                '-drive', f'file=/proc/self/fd/{fd},format=raw,if=none,id=seven',
                '-device', 'virtio-blk-pci,disable-legacy=on,drive=seven']
        if fw == 'UEFI':
            args.extend(firmware(root))
        stats = {}

        def wait_boot(start):
            deadline = time.monotonic() + 50
            while True:
                data = record.read_bytes()[start:]
                require(vm.poll() is None and b'PANIC' not in data and time.monotonic() < deadline,
                        f'Falha ao iniciar ou reiniciar {fw} {data[-480:]!r}')
                if b'GENESIS_READY\r\n' in data:
                    for marker in (f'BOOT x86_64 {fw}', 'VIDEO virtio-gpu 1024x768',
                                   'PRIMEIRO etapa=boas-vindas', 'MIDIA instalador=false'):
                        require(marker.encode() in data, f'Faltou {marker}')
                    return
                time.sleep(.08)

        def interact(send):
            initial = settle(send, path, folder / 'inicio.png', MODE)
            for i, label in enumerate(('reiniciar', 'desligar')):
                p = Pointer(send, record)
                p.hit(POWER)
                popup = settle(send, path, folder / (label + '.png'), MODE)
                require(difference(popup, initial, MENU) > 4000, 'Menu de energia ausente')
                stats[label] = writes(send, stats, False)
                start = p.hit((895, 621 + 38*i), power=True)
                if i == 0:
                    # A CPU do convidado deve executar o firmware e o kernel novamente.
                    wait_boot(start)
                    event(send, 'btn', button='left', down=False)
                    restarted = settle(send, path, folder / 'reinicio.png', MODE)
                    require(initial.tobytes() == restarted.tobytes(), 'A tela não voltou após o reset')
                else:
                    deadline = time.monotonic() + 8
                    while send('query-status')['status'] != 'shutdown':
                        require(time.monotonic() < deadline, 'Não foi observado o desligamento')
                        time.sleep(.08)
                    require(writes(send, stats, False) == stats[label], 'Gravação ao desligar')
            send('quit')

        with record_uart(record) as (_, peer), subprocess.Popen(
            [*args, '-chardev', f'socket,id=tty,fd={peer.fileno()}', '-serial', 'chardev:tty'],
            pass_fds=(fd, peer.fileno()), stdin=subprocess.DEVNULL,
        ) as vm:
            peer.close()
            try:
                wait_boot(0)
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.settimeout(10)
                    sock.connect(str(monitor))
                    with sock.makefile('rb') as conn:
                        require('QMP' in receive(conn), 'QMP ausente')
                        command(sock, conn, 'qmp_capabilities')
                        interact(lambda op, **kw: command(sock, conn, op, **kw))
                require(vm.wait(timeout=5) == 0, 'Erro ao encerrar QEMU')
            finally:
                if vm.poll() is None:
                    vm.terminate()
                    try:
                        vm.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        vm.kill()
        data = record.read_bytes()
        (folder / 'energia.log').write_bytes(data)
        require(data.count(b'GENESIS_READY') == 2 and not any(x in data for x in (
            b'PANIC', b'ERRO', b'PRIMEIRO salvo', b'RELOGIO ', b'JANELA ')), 'Boot inesperado')
        require(before == verify_disk(disk), 'O ensaio de energia mudou o disco')
        return dict(firmware=fw, reinicio_pelo_disco=True, estado_qmp='shutdown',
                    disco_intacto=True, qmp_bytes_gravados=stats, inicializacoes=2)


def exercise(case, output, energy):
    folder = output / case[0].lower()
    row = profile(case, folder)
    if energy:
        row['energia'] = power_test(case, folder / 'energia')
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUT / 'cliques-iniciais')
    parser.add_argument('--firmware', choices=('BIOS', 'UEFI'), help='padrão ambos')
    parser.add_argument('--energia', action='store_true', help='executar reset e desligamento na VM')
    args = parser.parse_args()
    output = args.output.resolve()
    cases = [(*case[:4], 64 if case[0] == 'BIOS' else 128) for case in CASES[:2]
             if not args.firmware or case[0] == args.firmware]
    original, iso_digest = source_sha(), sha(ISO)
    with ThreadPoolExecutor(len(cases)) as jobs:
        results = list(jobs.map(lambda c: exercise(c, output, args.energia), cases))
    if len(results) == 2:
        compare_profiles(results)
        for item in ('antes', 'cliques'):
            require(results[0][item] == results[1][item], f'Divergência entre firmwares em {item}')
        entries = [r['desbloqueio'] for r in results]
        compare(entries)
        for item in ('cliques', 'capturas'):
            require(entries[0][item] == entries[1][item], f'Divergência no desbloqueio em {item}')
    require(original == source_sha() and iso_digest == sha(ISO), 'Artefatos originais alterados')
    report = dict(sistema_sha256=original, iso_sha256=iso_digest, rede=False, iso_anexada=False,
                  origem='Cópia anônima do modelo instalado com marcador no setor 1024',
                  testes=results)
    (output / 'resultados.json').write_text(json.dumps(report, indent=2, ensure_ascii=False)+'\n',
                                            encoding='utf-8')
    actions = sum(len(r['cliques']) + len(r['desbloqueio']['cliques']) for r in results)
    print(f'{len(results)} fluxos por mouse com desbloqueio, {actions} cliques '
          f'e {sum("energia" in r for r in results)} ciclos de energia verificados.')


if __name__ == '__main__':
    main()
