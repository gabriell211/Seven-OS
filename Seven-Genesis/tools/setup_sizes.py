#!/usr/bin/env python3
"""Menu da mídia em outras resoluções, com reinício a partir do teclado."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

from check import CASES, ROOT, OUT, compare, digest, require, run
from console_checks import expect, send_key
from desktop_checks import settle
from setup_gpt_checks import no_writes, sha as disk_sha
from dual_disks import counters
from personal_disk import create_gpt


def main():
    results = []
    kernel = OUT.resolve() / 'genesis.elf'
    for width, height in [(800,600), (1280,720)]:
        mode = f'{width}x{height}'
        dest = OUT / 'telas' / mode
        dest.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='seven-menu-') as folder:
            env = dict(os.environ, GENESIS_OUT=folder, GENESIS_RESOLUTION=mode,
                       GENESIS_KERNEL=str(kernel), GENESIS_INSTALLER='1', GENESIS_LAB='0')
            subprocess.run(['bash', 'tools/image.sh'], cwd=ROOT, env=env, check=True)
            iso = Path(folder) / 'seven-genesis.iso'
            sha = digest(iso.read_bytes())

            def keyboard(send, tty, record, path, png, initial):
                start = record.stat().st_size
                for code in ('tab', 'tab', 'ret'):
                    send_key(send, code)
                expect(record, start, 'RECUPERACAO midia=true destino=false sistema=false')
                page = settle(send, path, png.with_stem(png.stem + '-recuperacao'), (width,height))
                require(page.tobytes() != initial.tobytes(), 'Diagnóstico ausente')
                send_key(send, 'esc')
                expect(record, start, 'INSTALADOR Menu')
                for _ in range(3):
                    send_key(send, 'tab')
                send_key(send, 'ret')
                expect(record, start, 'INSTALADOR painel=Power')
                settle(send, path, png.with_stem(png.stem+'-energia'), (width,height))
                send_key(send, 'tab')
                tty.sendall(b'\r')
                expect(record, start, 'INSTALADOR reiniciar')
                # O executor usa -no-reboot -no-shutdown. O reset precisa
                # parar a CPU em vez de processar mais uma entrada.
                deadline = time.monotonic()+5
                while send('query-status')['status'] != 'shutdown':
                    require(time.monotonic()<deadline, 'Reinício não observado')
                    time.sleep(.08)
                trace = record.read_bytes().decode(errors='replace').replace('\r','')
                require('laboratorio=false' in trace and 'RELOGIO ' not in trace, trace[-900:])
                (png.with_suffix('.log')).write_text(trace[trace.index('Seven Genesis\n'):])

            def cancel_installation(case):
                disks = [Path(folder)/f'{case[0]}-{n}.raw' for n in (0, 1)]
                for disk in disks:
                    create_gpt(disk)
                before = list(map(disk_sha, disks))
                frames, shared = {}, {}
                def confirm_and_cancel(send, tty, record, path, png, initial):
                    baseline = counters(send)
                    steps = [('Destination', ('tab','ret')), ('Selected', ('tab','ret')),
                             ('Choose', ('tab','tab','tab','ret')), ('Confirm', ('tab','spc')),
                             ('Menu', ('tab','tab','ret'))]
                    for phase, strokes in steps:
                        off = record.stat().st_size
                        for key in strokes:
                            send_key(send, key)
                        expect(record, off, 'INSTALADOR ' + phase)
                        frame = settle(send, path, png.with_stem(png.stem+'-'+phase), (width,height))
                        frames[phase] = digest(frame.tobytes())
                        # Os endereços PCI reais dependem do chipset. Preservar
                        # as capturas completas e comparar o restante da tela.
                        if phase in ('Destination', 'Selected'):
                            cx, cy = width//2, height//2
                            spans = [(cy-57, cy-31), (cy+65, cy+91)]
                            boxes = [(0, 0, width, spans[0][0]), (0, spans[0][1], width, spans[1][0]),
                                     (0, spans[1][1], width, height)]
                            for a, b in spans:
                                boxes.extend([(0,a,cx-54,b), (cx+30,a,width,b)])
                            shared[phase] = digest(b''.join(frame.crop(box).tobytes() for box in boxes))
                        else:
                            shared[phase] = frames[phase]
                        for start, end in zip(baseline, counters(send)):
                            no_writes(start, end)
                    require(frames['Menu'] == digest(initial.tobytes())
                            and len(set(frames.values())) == len(steps),
                            'Etapas repetidas ou cancelamento incompleto')
                    require(b'INSTALADOR verificando' not in record.read_bytes(),
                            'A gravação começou sem autorização')

                path = dest/'gpt'
                path.mkdir(exist_ok=True)
                row = run(iso, case, path, [], 'setup', personal=disks[0], second_target=disks[1], attached=True,
                          resolution=(width,height), script=confirm_and_cancel)
                require(list(map(disk_sha, disks)) == before, 'O cancelamento alterou um disco')
                return dict(row, iso_sha256=sha, telas=frames, comum=shared,
                            destinos_verificados=2, destino_intacto=True)

            with ThreadPoolExecutor(2) as pool:
                batch = [pool.submit(run, iso, case, dest, [], 'setup',
                                     resolution=(width,height), script=keyboard,
                                     sample_opening=True) for case in CASES[:2]]
                rows = [job.result() for job in batch]
                compare(rows)
                for row in rows:
                    frames = [dest/f'{row["caso"]}-abertura-{i}.png' for i in (1, 2, 3)]
                    hashes = {p.name: digest(p.read_bytes()) for p in frames}
                    require(len(set(hashes.values())) == 3, 'Quadros repetidos na abertura')
                    results.append(dict(row, iso_sha256=sha, reinicio=True,
                                        abertura_sha256=hashes))
                canceled = list(pool.map(cancel_installation, CASES[:2]))
                compare(canceled)
                require(canceled[0]['comum'] == canceled[1]['comum'], 'Telas de instalação divergentes')
                results.extend(canceled)
    (OUT / 'telas' / 'resultados.json').write_text(json.dumps(
        dict(nucleo_sha256=digest(kernel.read_bytes()), testes=results),
        indent=2, ensure_ascii=False)+'\n', encoding='utf-8')


if __name__ == '__main__':
    main()
