#!/usr/bin/env python3
"""Verifica o controle de volume e o PCM da AC97 sem abrir o áudio do host."""
from array import array
import json
import sys
import time
import wave

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'audio'
RATE = 48000
LEVELS = (40, 80, 0, 80, 0)


def inspect_pcm(path, cuts):
    """Lê o WAV apenas depois do encerramento do QEMU, com o cabeçalho final."""
    with wave.open(str(path), 'rb') as stream:
        require((stream.getframerate(), stream.getnchannels(), stream.getsampwidth()) ==
                (RATE, 2, 2), f'Formato de áudio inesperado: {stream.getparams()}')
        samples = array('h', stream.readframes(stream.getnframes()))
        require(len(samples) == 2 * stream.getnframes(), 'PCM truncado')
    if sys.byteorder != 'little':
        samples.byteswap()
    left, right = samples[::2], samples[1::2]
    require(left == right, 'O sinal de teste deveria ser igual nos dois canais')
    peak = max(map(abs, left), default=0)
    require(128 < peak < 32767, f'Sinal ausente ou saturado: {peak}')

    # O gravador pode omitir intervalos com DMA parado. Mesmo entre tons
    # contíguos, as rampas de 10 ms deixam um vale maior que um ciclo.
    spans = []
    for i, value in enumerate(left):
        if abs(value) < peak // 8:
            continue
        if not spans or i - spans[-1][1] > RATE // 750:
            spans.append([i, i])
        else:
            spans[-1][1] = i
    require(len(spans) == 3, f'Esperados três tons, encontrados {len(spans)}: {spans[:8]}')

    # O tamanho observado antes do clique exclui o buffer ainda no stdio
    # do QEMU. Tolerar até 8 KiB de PCM pendente (2048 quadros estéreo).
    bounds = [max(0, (size - 44) // 4) for size in cuts] + [len(left)]
    tones = []
    silent = []
    for i, level in enumerate(LEVELS):
        start, end = bounds[i], bounds[i + 1]
        if not level:
            tail = left[start + 2048:end]
            # O driver envia 200 ms de zeros ao silenciar. Exigir PCM real
            # evita confundir uma gravação interrompida com silêncio.
            require(len(tail) >= RATE // 10, 'Menos de 100 ms de PCM no modo mudo')
            require(max(map(abs, tail)) <= 1, 'Sinal presente no modo mudo')
            silent.append(len(tail))
            continue
        a, b = spans[len(tones)]
        require(start <= a < b < end + 2048, f'Tom fora da janela de volume {level}')
        ms = (b - a + 1) * 1000 / RATE
        require(175 <= ms <= 225, f'Duração inesperada: {ms:.2f} ms')
        middle = left[a + RATE // 100:b - RATE // 100]
        crossings = [j for j in range(1, len(middle)) if middle[j-1] <= 0 < middle[j]]
        require(len(crossings) > 1, 'Sinal sem oscilações')
        hz = RATE * (len(crossings) - 1) / (crossings[-1] - crossings[0])
        require(abs(hz - 750) <= 5, f'Frequência inesperada: {hz:.2f} Hz')
        tones.append(dict(volume=level, inicio=a, duracao_ativa_ms=round(ms, 2),
                          frequencia_hz=round(hz, 2), pico=max(map(abs, middle))))
    ratio = tones[1]['pico'] / tones[0]['pico']
    require(1.9 <= ratio <= 2.1, f'Razão de amplitudes 80/40 inesperada: {ratio}')
    require(abs(tones[2]['pico'] / tones[1]['pico'] - 1) <= .05, 'Volume restaurado incorreto')
    return dict(taxa_hz=RATE, canais=2, bits=16, quadros=len(left), tons=tones,
                razao_80_40=round(ratio, 4), quadros_mudos=silent, limites_quadros=bounds)


def exercise(case):
    suite = case[0].lower()
    folder = DEST / suite
    folder.mkdir(parents=True, exist_ok=True)
    wav = folder / 'volume.wav'
    captures = {}
    cuts = []

    def interact(send, tty, record, path, png, desktop):
        start = record.stat().st_size

        def key(code, marker):
            pos = record.stat().st_size
            send_key(send, code)
            expect(record, pos, marker + '\n')

        def shot(name, ready):
            frame = steady(send, path, ready, name)
            frame.save(folder / (name + '.png'))
            captures[name] = digest(frame.tobytes())
            return frame

        try:
            key('f6', 'JANELA Ajustes')
            page = shot('geral', lambda im: changed(im, desktop.tobytes()) > 3500)
            x, y = 512, 384
            region = (646, 486, 964, 552)
            for idx, level in enumerate(LEVELS):
                if idx < 3:
                    target = (775, 886, 664)[idx]
                    move(send, 'x', target - x)
                    move(send, 'y', 534 - y)
                    x, y = target, 534
                    time.sleep(.1)
                cuts.append(wav.stat().st_size)
                pos = record.stat().st_size
                if idx < 3:
                    click(send)
                    expect(record, pos, f'CLIQUE {x} {y}\n')
                else:
                    send_key(send, 'm')
                expect(record, pos, f'VOLUME {level}\n')
                expect(record, pos, 'AUDIO fim\n')
                time.sleep(.6)
                old = page.crop(region).tobytes()
                name = ('volume-' if idx < 3 else 'tecla-m-') + str(level)
                page = shot(name, lambda im: idx == 0 or changed(im.crop(region), old) > 250)
            key('esc', 'FECHAR Ajustes')
            shot('final', lambda im: changed(im, desktop.tobytes()) < 3500)
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(trace.count('AUDIO fim\n') == len(LEVELS) and
                not any(bad in trace for bad in ('PANIC', 'ERRO', 'DUPLO ', 'AUDIO indisponivel')), trace)

    info = run(ISO, case, folder, [], 'normal', script=interact, audio=wav)
    info.update(ensaio=suite, capturas=captures, audio_sha256=digest(wav.read_bytes()),
                pcm=inspect_pcm(wav, cuts))
    print(suite, info['pcm'], flush=True)
    return info


if __name__ == '__main__':
    tests = [exercise(case) for case in CASES[:2]]
    compare(tests)
    require(tests[0]['capturas'] == tests[1]['capturas'], 'Capturas de áudio divergentes')
    data = dict(iso_sha256=digest(ISO.read_bytes()), testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n',
                                          encoding='utf-8')
    print('AC97, volume, mudo e restauração validados em BIOS e UEFI.')
