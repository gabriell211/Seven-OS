#!/usr/bin/env python3
"""Voz humana no Orbit, sem microfone físico, rede ou áudio na ISO.

Forneça com --amostras a pasta dos originais de tests/voz-fontes.json, com
os nomes dos arquivos ou seus hashes. O ensaio com BIOS e UEFI usa apenas
«ajuda» e «dois» de Juliano P. Junho. Com --host, executa em separado as
dez gravações contra o reconhecedor Rust e registra também as recusas.
"""
import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import time
from urllib.parse import unquote, urlsplit

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, move, send_key, snapshot
from icon_checks import steady
from network_checks import verify_text
from orbit_voice_check import ISO, RATE, pcm_source
from orbit_voice_teach import expect

SOURCES = ROOT / 'tests/voz-fontes.json'
DEST = OUT / 'orbit-voz-humana'
MIC, SEND = (738, 402), (643, 402)
WINDOW = (62, 83, 962, 649)
SEARCH = (308, 386, 580, 418)
WAVE = (402, 382, 580, 421)
PANEL = (314, 162, 710, 486)


def recording(folder, source):
    """Conferir o original antes de alimentar o decodificador pelo stdin."""
    name = unquote(urlsplit(source['url']).path.rsplit('/', 1)[1])
    require(name == Path(name).name, 'Nome inválido no catálogo de gravações')
    path = folder / name
    if not path.is_file():
        path = folder / source['sha256']
    require(path.is_file() and path.stat().st_size == source['bytes'],
            f'Gravação ausente ou incompleta: {name}')
    original = path.read_bytes()
    require(digest(original) == source['sha256'], f'SHA-256 incorreto em {name}')
    decoded = subprocess.run(
        ['ffmpeg', '-loglevel', 'error', '-protocol_whitelist', 'pipe', '-i', 'pipe:0',
         '-ar', str(RATE), '-ac', '2', '-f', 's16le', 'pipe:1'],
        input=original, stdout=subprocess.PIPE, check=True, timeout=15,
    ).stdout
    length = RATE * 5 // 2
    frames = len(decoded) // 4
    require(len(decoded) % 4 == 0 and 0 < frames < length and any(decoded),
            f'Gravação fora da janela de captura: {name}')
    output = bytearray(length * 4)
    pos = (length - frames) // 2 * 4
    output[pos:pos + len(decoded)] = decoded
    return output, dict(**source, quadros=frames, pcm_sha256=digest(output))


def host(folder, sources, tmp):
    """Média de seis pares de amostras por quadro, como em audio::mono."""
    exe = tmp / 'voice-samples'
    subprocess.run(['rustc', '--edition=2021', '-O', '-C', 'strip=symbols',
                    str(ROOT / 'tools/voice_samples.rs'), '-o', str(exe)], check=True)
    rows, stream = [], bytearray()
    for source in sources:
        pcm, row = recording(folder, source)
        mono = b''.join(struct.pack('<h', int(sum(group) / 12))
                        for group in struct.iter_unpack('<12h', pcm))
        require(len(mono) == 40_000, 'Tamanho incorreto do sinal de entrada')
        stream.extend(mono)
        row['mono_sha256'] = digest(mono)
        rows.append(row)
    lines = subprocess.run([str(exe)], input=stream, stdout=subprocess.PIPE,
                           check=True).stdout.decode().splitlines()
    require(len(lines) == len(rows) == 10, 'Faltou uma tomada de voz')
    for index, (line, row) in enumerate(zip(lines, rows, strict=True)):
        number, value = line.split(' ', 1)
        require(int(number) == index, 'Sequência de respostas inesperada')
        row['resposta'] = value
        print(row['autor'], row['termo'], value)
    files = ('tools/voice_samples.rs', 'src/orbit_voice.rs', 'src/voice_features.rs',
             'assets/orbit/voz.bin')
    return dict(taxa_hz=8000, canais=1, formato='s16le', vm=False, testes=rows,
                sha256={p: digest((ROOT / p).read_bytes()) for p in files})


def exercise(case, config):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, windows, glyphs, clicks = {}, {}, {}, []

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

        def text(pic, label, font, x, y):
            # verify_text começa a comparar a máscara na coluna 292. Apenas
            # deslocar a origem da leitura. Os PNGs ficam na resolução original.
            return verify_text(pic.crop((x - 292, 0, pic.width, pic.height)), label, font, y)

        def key(code):
            pos = record.stat().st_size
            send_key(send, code)
            return pos

        def hit(target):
            nonlocal pointer
            move(send, 'x', target[0] - pointer[0])
            move(send, 'y', target[1] - pointer[1])
            pointer = target
            time.sleep(.14)
            pos = record.stat().st_size
            click(send)
            expect(record, pos, f'CLIQUE {target[0]} {target[1]}\n')
            clicks.append(target)
            return pos

        def submit(name):
            pos = hit(MIC)
            expect(record, pos, 'VOZ ouvindo')
            expect(record, pos, 'VOZ parada')
            shot(name, lambda p: sum(p.crop(WAVE).convert('L').histogram()[235:]) > 5000)
            arrow = hit(SEND)
            before = record.read_bytes()[pos:arrow]
            require(not any(s in before for s in
                            (b'NAVEGADOR origem=', b'VOZ revisar', b'VOZ preenchida',
                             b'VOZ sem resultado')), 'O Orbit não aguardou a seta')
            return arrow

        try:
            expect(record, key('f9'), 'PARTICULAS fim\n')
            home = shot('inicio', lambda p: changed(p, desktop.tobytes()) > 130_000)
            search, panel = home.crop(SEARCH), home.crop(PANEL).tobytes()
            pos = submit('fala-ajuda')
            expect(record, pos, 'VOZ revisar')
            review = shot('sugestao', lambda p: p.crop(SEARCH) != search)
            glyphs['sugestao'] = text(review, 'seven://ajuda', 2, 313, 391)
            enter = key('ret')
            require(b'NAVEGADOR origem=' not in record.read_bytes()[pos:enter],
                    'Navegação antes de confirmar a sugestão')
            expect(record, enter, 'NAVEGADOR origem=interno linhas=8 ')
            page = shot('ajuda', lambda p: changed(p.crop(PANEL), panel) > 80_000)
            glyphs['titulo'] = text(page, 'Ajuda', 0, 192, 180)
            glyphs['cabecalho'] = text(page, 'Abra um arquivo HTML', 3, 192, 216)
            expect(record, key('backspace'), 'NAVEGADOR origem=interno linhas=5 ')
            steady(send, path, lambda p: p.crop(SEARCH) == search, 'volta ao início')
            pos = submit('fala-dois')
            expect(record, pos, 'VOZ sem resultado')
            error = shot('recusa', lambda p: changed(p.crop(PANEL), panel) > 80_000)
            glyphs['recusa'] = text(error, 'Não reconheci. Tente ajuda ou notícias.', 0, 333, 224)
            key('esc')
            steady(send, path, lambda p: p.crop(SEARCH) == search, 'fechar aviso')
            expect(record, key('esc'), 'FECHAR Seven Orbit')
            require(b'NAVEGADOR origem=' not in record.read_bytes()[pos:],
                    'O termo desconhecido disparou navegação')
        except RuntimeError:
            snapshot(send, path).save(folder / 'falha-humana.png')
            raise
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r', '')
            (folder / 'interacao.log').write_text(trace, encoding='utf-8')
        events = [line for line in trace.splitlines() if line.startswith('VOZ ')]
        require(events == ['VOZ ouvindo', 'VOZ parada', 'VOZ revisar', 'VOZ ouvindo',
                           'VOZ parada', 'VOZ sem resultado'], trace)
        require(clicks == [MIC, SEND, MIC, SEND] and trace.count('CLIQUE ') == 4 and
                not any(w in trace for w in
                        ('PANIC', 'ERRO', 'INTERNET ', 'NAVEGADOR origem=externo', 'REDE ipv4=')),
                trace)

    row = run(ISO, case, folder, [], 'normal', script=script, synthetic_alsa=config,
              rtc='2026-12-30T21:48:00')
    row.update(ensaio=stage, capturas=shots, janelas=windows, glifos=glyphs, cliques_xy=clicks)
    return row


def vms(folder, sources, tmp):
    iso_sha = digest(ISO.read_bytes())
    selected = [s for s in sources if s['autor'] == 'Juliano P. Junho']
    require([s['termo'] for s in selected] == ['ajuda', 'dois'], 'Par de gravações incorreto')
    (a, first), (b, second) = [recording(folder, s) for s in selected]
    pcm = a + b
    config = pcm_source(tmp, pcm)
    tests = [exercise(case, config) for case in CASES[:2]]
    compare(tests)
    require(digest(ISO.read_bytes()) == iso_sha, 'A ISO mudou durante o ensaio')
    for key in ('inicio', 'sugestao', 'ajuda', 'recusa'):
        require(tests[0]['janelas'][key] == tests[1]['janelas'][key],
                f'Janela divergente entre BIOS e UEFI em {key}')
    source = dict(gravacoes=[first, second], taxa_hz=RATE, canais=2, formato='s16le',
                  bytes=len(pcm), sha256=digest(pcm))
    print('Ajuda após confirmação e recusa de dois em BIOS e UEFI.')
    return dict(iso_sha256=iso_sha, rede=False, dispositivo_fisico=False, entrada=source,
                testes=tests)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--amostras', required=True, type=Path)
    parser.add_argument('--host', action='store_true', help='Somente as dez gravações no host')
    args = parser.parse_args()
    sources = json.loads(SOURCES.read_text(encoding='utf-8'))
    with tempfile.TemporaryDirectory(prefix='genesis-voz-humana-') as directory:
        test = host if args.host else vms
        report = test(args.amostras, sources, Path(directory))
    DEST.mkdir(exist_ok=True, parents=True)
    target = DEST / ('host.json' if args.host else 'resultados.json')
    target.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
