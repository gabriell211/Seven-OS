#!/usr/bin/env python3
"""Testa processos de usuário e a continuidade da mesa após três falhas locais."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from check import CASES, OUT, QEMU, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady

DEST = OUT / 'processos'
SOURCE = ROOT / 'tests/processos'
KERNEL = OUT / 'genesis.elf'
FAULTS = {
    'nativo': None,
    'invalida': 'PROCESSO falha vetor=6',
    'nulo': 'PROCESSO falha vetor=14',
    'limite': 'PROCESSO tempo esgotado',
}
APK = 'DUPLO apk retorno=42 texto=Ola do APK'


def verify_launch(trace, mode, ext):
    """O PID devolvido pela ABI precisa coincidir com a identificação do kernel."""
    lines = trace.splitlines()
    entries = [s for s in lines if s.startswith('USUARIO ')]
    results = [s for s in lines if s.startswith('DUPLO ')]
    require(len(results) == 1, trace)
    result = results[0]
    if ext == 'apk':
        require(result == APK and not entries, trace)
        return dict(formato=ext, retorno=42, texto='Ola do APK')
    require(len(entries) == 1, trace)
    marker = re.fullmatch(rf'USUARIO {ext} cpl=3 pid=([1-9][0-9]*)(?: .*)?', entries[0])
    require(marker, trace)
    pid = int(marker[1])
    fault = FAULTS[mode] if ext == 'elf' else None
    status = 55 if ext == 'elf' else 78
    process = fault or f'PROCESSO saida={status}'
    events = [s for s in lines if s.startswith(('PROCESSO saida=', 'PROCESSO falha ',
                                               'PROCESSO tempo esgotado'))]
    require(len(events) == 1 and (events[0] == process or events[0].startswith(process + ' ')), trace)
    require(lines.index(entries[0]) < lines.index(events[0]) < lines.index(result), trace)
    if fault:
        require(result.split()[:3] == ['DUPLO', 'elf', 'REJEITADO'], trace)
        return dict(formato=ext, pid=pid, cpl=3, falha=fault)
    text = f'{ext.upper()} soma={status} pid={pid}'
    require(result == f'DUPLO {ext} retorno={status} texto={text}', trace)
    return dict(formato=ext, pid=pid, cpl=3, retorno=status, texto=text)


def exercise(iso, mode, case, modules):
    label = mode + '/' + case[0].lower()
    folder = DEST / label
    folder.mkdir(parents=True, exist_ok=True)
    captures = {}
    launches = []

    def interact(send, tty, record, path, png, desktop):
        start = record.stat().st_size
        boot = record.read_bytes()[:start].decode(errors='replace')
        for ext, platform in [('elf', 'Linux'), ('exe', 'Windows'), ('apk', 'SevenDroid')]:
            size = modules[ext].stat().st_size
            require(f'MODULO {platform} bytes={size} arquivo=teste.{ext}' in boot, boot)
        require('USUARIO ' not in boot and 'DUPLO ' not in boot, 'Execução antes do clique')
        pixels = desktop.tobytes()
        try:
            # Centros dos três arquivos na mesa de 1024 x 768.
            move(send, 'x', 940 - 512)
            y = 384
            for ext, target in [('elf', 233), ('exe', 361), ('apk', 489)]:
                move(send, 'y', target - y)
                y = target
                time.sleep(.15)
                coordinate = f'CLIQUE 940 {y}\n'
                first = record.stat().st_size
                click(send)
                line = expect(record, first, coordinate)
                require('USUARIO ' not in line and 'DUPLO ' not in line, line)
                second = record.stat().st_size
                click(send)
                expect(record, second, coordinate)
                expect(record, second, f'DUPLO {ext} ')
                panel = steady(send, path, lambda im: changed(im, pixels) > 11000, ext)
                panel.save(folder / f'{ext}.png')
                captures[ext] = digest(panel.tobytes())
                close = record.stat().st_size
                send_key(send, 'esc')
                expect(record, close, 'PAINEL_FECHADO\n')
                restored = steady(send, path, lambda im: im.tobytes() == pixels, 'mesa')
                trace = record.read_bytes()[second:].decode().replace('\r', '')
                launches.append(verify_launch(trace, mode, ext))
            restored.save(folder / 'restaurada.png')
            captures['restaurada'] = digest(restored.tobytes())
        finally:
            log = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / (png.stem + '-mouse.log')).write_text(log, encoding='utf-8')
        require(not any(s in log for s in ('PANIC', 'ERRO', 'DIALOGO ')), log)
        require(log.count('CLIQUE ') == 6 and log.count('DUPLO ') == 3 and
                log.count('PAINEL_FECHADO') == 3 and log.count('USUARIO ') == 2, log)

    row = run(iso, case, folder, [], 'normal', script=interact)
    row.update(ensaio=label, duplos_cliques=3, capturas=captures, execucoes=launches)
    return row


def verify(mode, temp, kernel_hash):
    modules = {'elf': temp / (mode + '.elf'), 'exe': temp / 'nativo.exe',
               'apk': ROOT / 'tests/android/saida.apk'}
    build = temp / 'imagem'
    env = dict(os.environ, GENESIS_OUT=str(build), GENESIS_KERNEL=str(KERNEL),
               GENESIS_INSTALLER='0', GENESIS_RESOLUTION='1024x768',
               GENESIS_ELF=str(modules['elf']), GENESIS_PE=str(modules['exe']),
               GENESIS_APK=str(modules['apk']))
    subprocess.run(['bash', 'tools/image.sh'], cwd=ROOT, env=env, check=True)
    iso = build / 'seven-genesis.iso'
    require(digest((build / 'genesis.elf').read_bytes()) == kernel_hash, 'Kernel divergente')
    samples = {ext: digest(path.read_bytes()) for ext, path in modules.items()}
    tests = [exercise(iso, mode, case, modules) for case in CASES[:2]]
    compare(tests)
    return dict(modo=mode, kernel_sha256=kernel_hash, iso_sha256=digest(iso.read_bytes()),
                amostras_sha256=samples, testes=tests)


def main():
    kernel_hash = digest(KERNEL.read_bytes())
    with tempfile.TemporaryDirectory(prefix='genesis-processos-') as tmp:
        temp = Path(tmp).resolve()
        subprocess.run([sys.executable, '-B', SOURCE / 'build.py', temp], cwd=ROOT, check=True)
        modes = [verify(mode, temp, kernel_hash) for mode in FAULTS]
    report = dict(qemu=subprocess.check_output([QEMU, '--version'], text=True).splitlines()[0],
                  cpu='qemu64', vcpus=1, acelerador='TCG', rede=False, modos=modes)
    (DEST / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n',
                                          encoding='utf-8')
    print('Processos validados em oito inicializações com 24 duplos cliques.')


if __name__ == '__main__':
    main()
