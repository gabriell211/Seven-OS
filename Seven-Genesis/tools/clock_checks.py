#!/usr/bin/env python3
"""Confere a passagem de 28 para 29 de fevereiro no RTC e na barra do Genesis."""
import json
import os
import time

from check import CASES, OUT, digest, require, run
from console_checks import changed, snapshot

RTC = '2028-02-28T23:59:42'
BEFORE = 'RELOGIO 23:59 Segunda-feira, 28 de fevereiro'
AFTER = 'RELOGIO 00:00 Terça-feira, 29 de fevereiro'


def wait_for_midnight(send, serial, path, original, area):
    # A CPU pode publicar o novo minuto antes de terminar de desenhar a barra.
    initial = original.crop(area).tobytes()
    previous = None
    deadline = time.monotonic() + 55
    while time.monotonic() < deadline:
        trace = serial.read_bytes()
        require(b'PANIC' not in trace and b'ERRO' not in trace, repr(trace[-500:]))
        if b'RELOGIO 00:00' in trace:
            image = snapshot(send, path)
            require(image.size == original.size, 'A resolução mudou durante o teste')
            bar = image.crop(area)
            diff = changed(bar, initial)
            if diff >= 20 and previous == bar.tobytes():
                return image, diff
            previous = bar.tobytes()
        time.sleep(.15)
    raise RuntimeError(f'Sem virada estável no relógio. Serial final {trace[-400:]!r}')


def main():
    iso = OUT / 'seven-genesis.iso'
    dest = OUT / 'relogio'
    dest.mkdir(parents=True, exist_ok=True)
    size = tuple(map(int, os.environ.get('GENESIS_RESOLUTION', '1024x768').split('x')))
    evidence = {}

    def observe(send, tty, serial, path, png, original):
        start = serial.read_bytes().splitlines()
        require(BEFORE.encode() in start and AFTER.encode() not in start,
                f'Horário inicial inesperado. Serial {start[-5:]!r}')
        region = (original.width - 260, 9, original.width - 14, 40)
        original.crop(region).save(dest / 'barra-2359.png')
        final, diff = wait_for_midnight(send, serial, path, original, region)
        final.save(dest / 'mesa-0000.png')
        final.crop(region).save(dest / 'barra-0000.png')
        serial_log = serial.read_bytes().splitlines()
        (dest / 'virada.log').write_bytes(b'\n'.join(serial_log) + b'\n')
        times = [s.decode('utf-8') for s in serial_log if s.startswith(b'RELOGIO ')]
        require(times == [BEFORE, AFTER], f'Data ou horário divergente {times!r}')
        evidence.update(rtc_inicial=RTC, marcadores=times, recorte_xyxy=region,
                        pixels_alterados_na_barra=diff, pixels_finais_sha256=digest(final.tobytes()))

    case = run(iso, CASES[0], dest, [], 'normal', resolution=size, rtc=RTC, script=observe)
    case.update(evidence)
    result = dict(iso_sha256=digest(iso.read_bytes()), testes=[case])
    (dest / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n',
                                          encoding='utf-8')
    print('RTC e barra conferidos na virada para terça-feira, 29 de fevereiro de 2028.')


if __name__ == '__main__':
    main()
