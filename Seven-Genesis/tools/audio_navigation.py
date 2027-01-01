#!/usr/bin/env python3
"""Exercita atalhos e arraste de volume. Um gesto deve gerar só um som."""
import json
import time
from audio_profile_checks import signal_peak, slider
from check import CASES, OUT, compare, digest, require, run
from console_checks import click, event, expect, move, send_key
from icon_checks import steady

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'audio_controles'


def exercise(case):
    name = case[0].lower()
    folder = DEST / name
    folder.mkdir(parents=True, exist_ok=True)
    sound = folder / 'volume.wav'
    captures = {}

    def interact(send, tty, record, path, png, desktop):
        x, y = 512, 384
        start = record.stat().st_size

        def aim(u, v):
            nonlocal x, y
            move(send, 'x', u - x)
            move(send, 'y', v - y)
            x, y = u, v
            time.sleep(.08)

        def capture(label, predicate):
            image = steady(send, path, predicate, label)
            captures[label] = digest(image.tobytes())
            image.save(folder / (label + '.png'))

        def sound_at(pos, level):
            expect(record, pos, f'VOLUME {level}\n')
            expect(record, pos, 'AUDIO fim\n')

        def key(code, marker):
            pos = record.stat().st_size
            send_key(send, code)
            expect(record, pos, marker + '\n')

        try:
            aim(810, 24)
            click(send)
            expect(record, start, 'JANELA Ajustes\n')
            expect(record, start, 'CONFIG pagina=0\n')
            capture('barra', lambda im: slider(im, 40))
            aim(775, 534)
            pos = record.stat().st_size
            event(send, 'btn', button='left', down=True)
            expect(record, pos, 'CLIQUE 775 534\n')
            aim(844, 534)
            capture('arraste', lambda im: im.getpixel((825, 534)) == (8, 122, 255)
                    and im.getpixel((870, 534)) == (71, 82, 112))
            require(b'VOLUME ' not in record.read_bytes()[pos:], 'Som antes da soltura')
            event(send, 'btn', button='left', down=False)
            sound_at(pos, 65)
            for code, level in [('equal', 70), ('minus', 65)]:
                pos = record.stat().st_size
                send_key(send, code)
                sound_at(pos, level)
                capture(f'tecla-{level}', lambda im: slider(im, level))
            aim(668, 510)
            for level in (0, 65):
                pos = record.stat().st_size
                click(send)
                sound_at(pos, level)
                key('0', 'CONFIG pagina=0')
                capture(f'falante-{level}', lambda im:
                        slider(im, level) if level else
                        im.getpixel((664, 534)) == (255, 255, 255)
                        and im.getpixel((678, 534)) == (71, 82, 112))
            key('3', 'CONFIG pagina=3')
            aim(414, 474)
            pos = record.stat().st_size
            click(send)
            sound_at(pos, 65)
            key('esc', 'FECHAR Ajustes')
            capture('final', lambda im: im.tobytes() == desktop.tobytes())
        finally:
            log = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(log, encoding='utf-8')
        require([s for s in log.splitlines() if s.startswith('VOLUME ')] ==
                [f'VOLUME {n}' for n in (65, 70, 65, 0, 65, 65)], log)
        require(log.count('AUDIO fim\n') == 6 and
                not any(t in log for t in ('PANIC', 'ERRO', 'AUDIO indisponivel')), log)

    info = run(ISO, case, folder, [], 'normal', script=interact, audio=sound)
    info.update(ensaio=name, capturas=captures, audio_sha256=digest(sound.read_bytes()),
                pico_pcm=signal_peak(sound))
    return info


if __name__ == '__main__':
    tests = [exercise(case) for case in CASES[:2]]
    compare(tests)
    require(tests[0]['capturas'] == tests[1]['capturas'], 'Pixels divergentes nos controles')
    report = dict(iso_sha256=digest(ISO.read_bytes()), testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2, ensure_ascii=False)
                                           + '\n', encoding='utf-8')
    print('Alto-falante, arraste, teclas e saída de Dispositivos validados em BIOS e UEFI.')
