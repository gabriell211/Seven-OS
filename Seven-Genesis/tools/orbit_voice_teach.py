#!/usr/bin/env python3
"""Ensina, repete e apaga um comando no Orbit, em duas VMs sem rede.

A entrada AC97 vem de gravações de teste sintetizadas localmente. A primeira
e a segunda têm velocidade e altura diferentes. O terceiro trecho repete o
segundo depois de apagar o cadastro, e o último contém somente silêncio.
"""
import json
from pathlib import Path
import tempfile
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, move, send_key, snapshot
from icon_checks import steady
from network_checks import verify_text
from orbit_voice_check import ISO, MIC, RATE, SEARCH, SEND, WAVE, fixture
import voice_pack

DEST = OUT / 'orbit-ensino'
PHRASE = 'biblioteca azul'
TARGET = 'seven://atalhos'
CUSTOMIZE = (876, 611)
TEACH = (512, 357)
CLEAR = (512, 389)
PANEL = (314, 162, 710, 486)
WINDOW = (62, 83, 962, 649)


def expect(record, offset, marker):
    # O TCG divide a CPU com as outras VMs. O tempo de parede de uma tomada
    # pode exceder os 2,5 s de amostras do controlador virtual.
    limit = time.monotonic() + 18
    while True:
        part = record.read_bytes()[offset:].decode(errors='replace').replace('\r', '')
        if marker in part:
            return
        require(time.monotonic() < limit and 'PANIC' not in part, f'Sem {marker!r}. Último trecho {part[-350:]!r}')
        time.sleep(.05)


def recording(speed, pitch):
    mono = voice_pack.sound(PHRASE, speed, pitch, RATE)
    n = len(mono) // 2
    length = RATE * 5 // 2
    require(0 < n < length - RATE // 2 and any(mono), 'Fala fora da janela de captura')
    frames = bytearray(length * 4)
    offset = (length - n) // 2 * 4
    for i in range(0, len(mono), 2):
        frames[offset + i*2:offset + i*2 + 4] = mono[i:i+2] * 2
    return frames, dict(velocidade=speed, altura=pitch, quadros=n, sha256=digest(frames))


def signal(folder):
    # Reutilizar a configuração ALSA privada e trocar o PCM antes de abrir
    # qualquer VM. A saída é descartada e a entrada só pode ser este arquivo.
    config, _ = fixture(folder)
    require(PHRASE not in voice_pack.terms, 'A frase já faz parte das referências')
    a, training = recording(151, 55)
    b, test = recording(158, 51)
    require(a != b, 'O segundo trecho repetiu a gravação de ensino')
    data = a + b + b + bytes(len(a))
    (folder / 'entrada.raw').write_bytes(data)
    return config, dict(termo=PHRASE, ensino=training, repeticao=test, taxa_hz=RATE,
                        canais=2, formato='s16le', bytes=len(data), sha256=digest(data))


def exercise(case, config):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, windows, labels, clicks = {}, {}, {}, []

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        pointer = (512, 384)

        def shot(name, ready):
            pic = steady(send, path, ready, name)
            pic.save(folder / (name + '.png'))
            shots[name] = digest(pic.tobytes())
            windows[name] = digest(pic.crop(WINDOW).tobytes())
            return pic

        def key(*keys):
            index = record.stat().st_size
            send_key(send, *keys)
            time.sleep(.065)
            return index

        def hit(target):
            nonlocal pointer
            move(send, 'x', target[0] - pointer[0])
            move(send, 'y', target[1] - pointer[1])
            pointer = target
            time.sleep(.15)
            index = record.stat().st_size
            click(send)
            expect(record, index, f'CLIQUE {target[0]} {target[1]}\n')
            clicks.append(target)
            return index

        def message(name, text):
            pic = shot(name, lambda p: changed(p.crop(PANEL), panel) > 80_000)
            labels[name] = verify_text(pic, text, 0, 224, 333)
            key('esc')
            steady(send, path, lambda p: p.crop(SEARCH) == search, 'volta ao início')

        def submit(index, name):
            expect(record, index, 'VOZ ouvindo')
            expect(record, index, 'VOZ parada')
            part = record.read_bytes()[index:]
            require(b'NAVEGADOR origem=' not in part and b'VOZ preenchida' not in part,
                    'O navegador enviou uma gravação sem a seta')
            frame = shot(name, lambda p: sum(p.crop(WAVE).convert('L').histogram()[235:]) > 5400)
            return hit(SEND), frame.crop(WAVE)

        try:
            expect(record, key('f9'), 'PARTICULAS fim\n')
            home = steady(send, path, lambda p: changed(p, desktop.tobytes()) > 130_000, 'início')
            panel, search = home.crop(PANEL).tobytes(), home.crop(SEARCH)
            hit(CUSTOMIZE)
            hit(TEACH)
            for ch in TARGET:
                key(*{':': ('shift', 'slash'), '/': ('alt_r', 'q')}.get(ch, (ch,)))
            def typed(p):
                try:
                    glyph = verify_text(p, TARGET, 2, 391, 313)
                except RuntimeError:
                    return False
                return glyph['divergencias'] < 10
            shot('destino', typed)
            _, first = submit(key('ret'), 'ensino')
            message('salva', 'Pesquisa por voz salva neste espaço.')
            pos, second = submit(hit(MIC), 'repeticao')
            require(first != second, 'A segunda captura é idêntica à primeira')
            expect(record, pos, 'VOZ preenchida')
            expect(record, pos, 'NAVEGADOR origem=interno linhas=9 ')
            page = shot('atalhos', lambda p: changed(p.crop(PANEL), panel) > 80_000)
            labels['titulo'] = verify_text(page, 'Atalhos', 0, 180, 192)
            labels['cabecalho'] = verify_text(page, 'Atalhos do Seven OS Genesis', 3, 216, 192)
            expect(record, key('backspace'), 'NAVEGADOR origem=interno linhas=5 ')
            steady(send, path, lambda p: p.crop(SEARCH) == search, 'volta de Atalhos')
            hit(CUSTOMIZE)
            erased = hit(CLEAR)
            message('apagada', 'Pesquisas de voz pessoais apagadas.')
            pos, _ = submit(hit(MIC), 'apos-excluir')
            expect(record, pos, 'VOZ sem resultado')
            message('desconhecida', 'Não reconheci. Tente ajuda ou notícias.')
            pos, _ = submit(hit(MIC), 'silencio')
            expect(record, pos, 'VOZ sem resultado')
            message('sem-sinal', 'Fale uma frase curta perto do microfone.')
            expect(record, key('esc'), 'FECHAR Seven Orbit')
            require(b'NAVEGADOR origem=' not in record.read_bytes()[erased:],
                    'Houve navegação após excluir a frase ou diante de silêncio')
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha-ensino.png')
            raise
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        require(trace.count('VOZ ouvindo') == 4 and trace.count('VOZ parada') == 4
                and trace.count('VOZ preenchida') == 1 and trace.count('VOZ sem resultado') == 2
                and not any(word in trace for word in
                            ('PANIC', 'ERRO', 'INTERNET ', 'NAVEGADOR origem=externo', 'REDE ipv4=')), trace)

    row = run(ISO, case, folder, [], 'normal', script=script, synthetic_alsa=config,
              rtc='2026-12-30T21:48:00')
    row.update(ensaio=stage, capturas=shots, janelas=windows, glifos=labels, cliques_xy=clicks)
    return row


def main():
    with tempfile.TemporaryDirectory(prefix='genesis-ensino-') as tmp:
        config, source = signal(Path(tmp))
        tests = [exercise(case, config) for case in CASES[:2]]
    compare(tests)
    for key in ('destino', 'salva', 'atalhos', 'apagada', 'desconhecida', 'sem-sinal'):
        require(tests[0]['janelas'][key] == tests[1]['janelas'][key],
                f'Janela divergente entre BIOS e UEFI em {key}')
    report = dict(iso_sha256=digest(ISO.read_bytes()), rede=False, dispositivo_fisico=False,
                  entrada=source, destino=TARGET, testes=tests)
    (DEST / 'resultados.json').write_text(json.dumps(report, indent=2, ensure_ascii=False)
                                          + '\n', encoding='utf-8')
    print('Ensino, segunda pronúncia, exclusão e silêncio testados em BIOS e UEFI.')


if __name__ == '__main__':
    main()
