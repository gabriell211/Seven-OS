#!/usr/bin/env python3
"""Ensaia a voz do Orbit com PCM sintético em duas VMs sem rede.

PYTHONPATH=.local/voz python3 -B tools/orbit_voice_check.py
O QEMU recebe uma configuração ALSA privativa. Nenhum dispositivo físico
nem daemon de áudio do computador participa do ensaio.
"""
import json
from pathlib import Path
import tempfile
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from icon_checks import steady
from network_checks import verify_text
import voice_pack

ISO = OUT / 'seven-genesis.iso'
DEST = OUT / 'orbit-voz'
MIC = (738, 402)
CANCEL = (381, 402)
STOP = (600, 402)
SEND = (643, 402)
RATE = 48_000
TERM = 'documentação'
WAVE = (399, 382, 582, 422)
SEARCH = (331, 387, 619, 414)


def fixture(tmp):
    """Sinal mono de ensaio convertido para pares estéreo s16le idênticos."""
    voice_pack.start()
    mono = voice_pack.sound(TERM, 151, 55, RATE)
    size = len(mono) // 2
    frames = RATE * 5 // 2
    require(len(mono) % 2 == 0 and 0 < size < frames - RATE // 4 and any(mono),
            'A fala sintetizada não cabe na janela de captura')
    # Uma palavra por intervalo de 2,5 s. A margem de silêncio absorve os
    # pequenos adiantamentos do leitor de arquivo em relação ao primeiro DMA.
    stereo = bytearray(frames * 4)
    offset = (frames - size) // 2 * 4
    for i in range(0, len(mono), 2):
        stereo[offset + 2*i:offset + 2*i + 4] = mono[i:i+2] * 2
    pcm = bytes(stereo) * 4  # 10 segundos, sem realimentação ou produtor externo
    config = pcm_source(tmp,pcm)
    return config, dict(termo=TERM, velocidade=151, altura=55, taxa_hz=RATE,
                        canais=2, formato='s16le', quadros_fala=size, bytes=len(pcm),
                        sha256=digest(pcm))


def pcm_source(tmp, pcm):
    path = tmp / 'entrada.raw'
    path.write_bytes(pcm)
    config = tmp / 'ensaio.conf'
    # Não incluir a configuração ALSA do computador. A entrada só lê o
    # arquivo acima e as duas saídas descartam tudo sem criar logs de áudio.
    config.write_text('pcm.descarte { type null }\n'
                      'pcm.!default { type null }\n'
                      'pcm.ensaio {\n'
                      '  type file\n'
                      '  slave.pcm "descarte"\n'
                      '  file "/dev/null"\n'
                      '  format "raw"\n'
                      f'  infile {json.dumps(str(path.resolve()), ensure_ascii=False)}\n'
                      '}\n', encoding='utf-8')
    return config


def exercise(case, config):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, metrics = {}, {}

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        pointer = (512, 384)
        clicks = []

        def save(name, frame):
            frame.save(folder / (name + '.png'))
            shots[name] = digest(frame.tobytes())
            return frame

        def point(target):
            nonlocal pointer
            move(send, 'x', target[0] - pointer[0])
            move(send, 'y', target[1] - pointer[1])
            pointer = target

        def hit(target):
            point(target)
            time.sleep(.14)
            pos = record.stat().st_size
            when = time.monotonic()
            click(send)
            expect(record, pos, f'CLIQUE {target[0]} {target[1]}\n')
            clicks.append(target)
            return pos, when

        def press_mic():
            pos, when = hit(MIC)
            expect(record, pos, 'VOZ ouvindo')
            return pos, when

        def white(frame):
            # Limitar o recorte ao miolo da barra, longe das pontas e do mouse.
            return sum(frame.crop(WAVE).convert('L').histogram()[235:]) > 5400

        def frozen(name):
            frame = save(name, steady(send, path, white, name))
            time.sleep(.25)
            require(snapshot(send, path).crop(WAVE) == frame.crop(WAVE),
                    'A onda continuou mudando depois da parada')
            return frame

        try:
            send_key(send, 'f9')
            expect(record, start, 'JANELA Seven Orbit\n')
            expect(record, start, 'PARTICULAS fim\n')
            base = desktop.tobytes()
            home = save('inicio', steady(send, path, lambda p: changed(p, base) > 130_000, 'início'))
            pos, began = press_mic()
            point((790, 402))  # deixar a seta de envio desobstruída
            # Coletar a onda em movimento, sem exigir dois quadros idênticos.
            # Gravar os PNGs depois para não perder o trecho de fala.
            frames = []
            while time.monotonic() - began < 1.5:
                frame = snapshot(send, path)
                if white(frame):
                    frames.append(frame)
                time.sleep(.09)
            frame = snapshot(send, path)
            require(white(frame) and frames and b'VOZ parada' not in record.read_bytes()[pos:],
                    'Não foi possível observar a barra branca durante a gravação')
            metrics['escuta_ms'] = round(1000 * (time.monotonic() - began))
            save('escuta', frame)
            onset = save('entrada', frames[0]).crop(WAVE).tobytes()
            metrics['variacao_px'] = max(changed(f.crop(WAVE), onset) for f in [*frames, frame])
            require(metrics['variacao_px'] > 20, 'As barras da onda ficaram imóveis')
            rgb = frame.crop(WAVE).convert('RGB').tobytes()
            colors = zip(rgb[0::3], rgb[1::3], rgb[2::3], strict=True)
            metrics['cinzas_px'] = sum(1 for p in colors if 50 < max(p) < 235 and max(p)-min(p) < 28)
            require(metrics['cinzas_px'] > 20, 'Não há barras cinzas sobre a faixa branca')
            del frames
            expect(record, pos, 'VOZ parada')
            paused = frozen('parada')
            first = record.read_bytes()[pos:]
            require(b'NAVEGADOR origem=' not in first and b'VOZ preenchida' not in first,
                    'O Orbit enviou a gravação sem aguardar a seta')
            pos, _ = hit(SEND)
            expect(record, pos, 'VOZ preenchida')
            expect(record, pos, 'NAVEGADOR origem=interno linhas=8 ')
            last = paused.tobytes()
            page = save('ajuda', steady(send, path, lambda p: changed(p, last) > 10_000, 'ajuda'))
            metrics['titulo'] = verify_text(page, 'Ajuda', 0, 180, 192)
            metrics['cabecalho'] = verify_text(page, 'Abra um arquivo HTML', 3, 216, 192)

            pos = record.stat().st_size
            send_key(send, 'backspace')
            expect(record, pos, 'NAVEGADOR origem=interno linhas=5 ')
            save('retorno', steady(send, path, lambda p: p.crop(SEARCH) == home.crop(SEARCH),
                                   'retorno ao início'))
            pos, _ = press_mic()
            hit(CANCEL)
            expect(record, pos, 'VOZ cancelada')
            point((790, 402))
            save('cancelada', steady(send, path, lambda p: p.crop(SEARCH) == home.crop(SEARCH),
                                     'cancelamento pelo X'))
            # Um terceiro trecho é interrompido pelo quadrado preto antes de
            # completar um segundo. A gravação congelada pode ser descartada.
            pos, began = press_mic()
            time.sleep(max(0, began + .4 - time.monotonic()))
            stop_pos, when = hit(STOP)
            metrics['parada_manual_ms'] = round(1000 * (when - began))
            require(when - began < 1 and b'VOZ parada' not in record.read_bytes()[pos:stop_pos],
                    'A gravação já havia terminado antes do clique no quadrado')
            expect(record, stop_pos, 'VOZ parada')
            frozen('parada-manual')
            send_key(send, 'esc')
            expect(record, stop_pos, 'VOZ cancelada')
            time.sleep(2.7)
            save('descartada', steady(send, path, lambda p: p.crop(SEARCH) == home.crop(SEARCH),
                                      'cancelamento pelo teclado'))
            require(b'VOZ preenchida' not in record.read_bytes()[pos:] and
                    b'NAVEGADOR origem=' not in record.read_bytes()[pos:],
                    'Uma gravação descartada foi enviada')
            # O segundo clique ainda cai no antigo microfone, oculto.
            # Deve cancelar uma vez, sem propagar o evento para a busca.
            pos, _ = press_mic()
            hit(MIC)
            expect(record, pos, 'VOZ cancelada')
            time.sleep(.25)
            require(record.read_bytes()[pos:].count(b'VOZ ouvindo') == 1,
                    'O segundo clique reiniciou o microfone oculto')
            send_key(send, 'esc')
            expect(record, pos, 'FECHAR Seven Orbit\n')
            save('fim', steady(send, path, lambda p: p == desktop, 'restauração da mesa'))
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha-voz.png')
            raise
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        events = [line.split()[:2] for line in trace.splitlines() if line.startswith('VOZ ')]
        actions = ('ouvindo', 'parada', 'preenchida', 'ouvindo', 'cancelada',
                   'ouvindo', 'parada', 'cancelada', 'ouvindo', 'cancelada')
        require(events == [['VOZ', action] for action in actions], trace)
        require(clicks == [MIC, SEND, MIC, CANCEL, MIC, STOP, MIC, MIC] and
                trace.count('CLIQUE ') == 8 and not any(word in trace for word in
                ('PANIC', 'ERRO', 'INTERNET ', 'NAVEGADOR origem=externo', 'REDE ipv4=')), trace)
        metrics['cliques_xy'] = clicks

    row = run(ISO, case, folder, [], 'normal', script=script, synthetic_alsa=config,
              rtc='2026-12-30T21:48:00')
    row.update(ensaio=stage, capturas=shots, microfone_px=list(MIC), cancelamento=True, **metrics)
    return row


def main():
    with tempfile.TemporaryDirectory(prefix='genesis-voz-') as directory:
        config, signal = fixture(Path(directory))
        tests = [exercise(case, config) for case in CASES[:2]]
    compare(tests)
    # O instante de amostragem da onda varia em cada VM.
    for key in ('inicio', 'ajuda', 'retorno', 'cancelada', 'descartada', 'fim'):
        require(tests[0]['capturas'][key] == tests[1]['capturas'][key],
                f'Telas de voz divergentes em {key}')
    report = dict(iso_sha256=digest(ISO.read_bytes()), rede=False, dispositivo_fisico=False,
                  entrada=signal, testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2, ensure_ascii=False)
                                          + '\n', encoding='utf-8')
    print('Onda ao vivo, parada, envio pela seta e descarte pelo X e por Esc em BIOS e UEFI.')


if __name__ == '__main__':
    main()
