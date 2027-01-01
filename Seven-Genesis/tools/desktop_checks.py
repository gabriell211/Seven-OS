#!/usr/bin/env python3
"""Testa preferências e Notas em VMs descartáveis com a ISO já construída."""
import json
import os
from pathlib import Path
import struct
import tempfile
import time
import zlib

from check import OUT, CASES, digest, require, run
from console_checks import changed, expect, send_key, snapshot
from personal_disk import SIZE, create, header

DEST = OUT / 'mesa'
ISO = OUT / 'seven-genesis.iso'
MODE = tuple(map(int, os.environ.get('GENESIS_RESOLUTION', '1024x768').split('x')))
ACAO = ('a', 'semicolon', 'apostrophe', 'a', 'o')
NOTE = 'ação.'.encode('utf-8')
SAVED = 'PERFIL salvo bytes=16'


def read_marker(length, light):
    return f'PERFIL lido bytes={length} claro={str(light).lower()} contraste=false br=true'


def validate_image(path):
    """Reconstitui os setores esperados sem pedir validação ao convidado."""
    expected = bytearray(SIZE)
    expected[:512] = header()
    records = []
    for generation, sector, flags in [(1, 1, 4), (2, 4, 5)]:
        payload = b'GNS-UI01' + bytes([flags]) + NOTE
        body = payload.ljust(1024, b'\0')
        marker = bytearray(512)
        struct.pack_into('<16sQII', marker, 0, b'GENESIS-STATE-V1', generation,
                         len(payload), zlib.crc32(body))
        struct.pack_into('<I', marker, 508, zlib.crc32(marker[:508]))
        begin = sector * 512
        expected[begin:begin+1536] = marker + body
        records.append(dict(geracao=generation, setor=sector, bytes=len(payload),
                            claro=bool(flags & 1), br=bool(flags & 4),
                            texto=NOTE.decode(), crc32=f'{zlib.crc32(body):08x}'))
    require(path.read_bytes() == expected,
            'Divergência no conteúdo, CRC, geração ou setores reservados do disco pessoal')
    return records


def save_keys(send):
    send('send-key', keys=[dict(type='qcode', data=k) for k in ('ctrl','s')],
         **{'hold-time': 45})
    time.sleep(.12)


def settle(send, path, target, mode=MODE):
    """A serial sinaliza mudanças antes da apresentação do quadro."""
    until = time.monotonic() + 6
    previous = None
    while True:
        time.sleep(.19)
        frame = snapshot(send, path)
        pixels = frame.tobytes()
        if frame.size == mode and pixels == previous:
            frame.save(target)
            return frame
        require(time.monotonic() < until, f'Imagem instável em {target}')
        previous = pixels


def exercise(case, label, folder, disk=None, attached=False):
    dest = folder / label
    dest.mkdir(parents=True, exist_ok=True)
    photos = {}

    def test(send, tty, serial, path, png, frame):
        def key(name):
            send_key(send, name)

        def shot(name):
            pic = settle(send, path, dest / (name+'.png'))
            photos[name] = digest(pic.tobytes())
            return pic

        def marker(offset, pattern):
            return expect(serial, offset, pattern)

        def notes():
            key('f4')
            shown = shot('notas')
            require(changed(shown, frame.tobytes()) > frame.width*frame.height//100,
                    'F4 não abriu Notas')
            return shown

        start = serial.stat().st_size
        if label == 'gravar':
            marker(0, read_marker(0,False))
            empty = notes()
            # O PS/2 deve produzir os sete bytes UTF-8 de “ação.” sem trocar o teclado.
            for name in (*ACAO, 'dot'):
                key(name)
            mark = serial.stat().st_size
            save_keys(send)
            marker(mark,SAVED)
            dark = shot('notas-gravadas')
            require(changed(dark, empty.tobytes()) > 8, 'A nota continuou vazia')
            key('esc')
            key('f6')
            mark = serial.stat().st_size
            key('t')
            marker(mark,'TEMA claro=true')
            marker(mark,SAVED)
            shot('ajustes-claros')
            key('esc')
            light = shot('mesa-clara')
            require(changed(light,frame.tobytes()) > frame.width*frame.height//10,
                    'Não houve troca visual do tema')
            key('f4')
            shot('notas-claras')
        elif label in ('reabrir','recuperar'):
            marker(0,read_marker(16,label=='reabrir'))
            notes()
        elif label == 'recusar':
            marker(0,'PROBE virtio-blk ERRO Disco pessoal nao reconhecido')
            marker(0,'PERFIL temporario')
            notes()
            key('x')
            save_keys(send)
            shot('tentativa')
        elif label == 'abnt2':
            marker(0,'PERFIL temporario')
            key('f6')
            shot('ajustes-abnt2')
            key('esc')
            empty = notes()
            for code in ACAO:
                key(code)
            filled = shot('acao')
            require(changed(filled,empty.tobytes()) > 8, 'Não apareceu texto em Notas')
            for _ in range(4):
                key('backspace')
            erased = shot('apagada')
            require(erased.tobytes()==empty.tobytes(), 'Quatro exclusões não apagaram ação')
        else:
            raise RuntimeError(label)
        log = serial.read_bytes()[start:].decode().replace('\r','')
        (dest/'interacao.log').write_text(log,encoding='utf-8')
        require(not any(word in log for word in ('PANIC','ERRO','falha ao salvar','TECLADO br=')),log)
        writes = [line for line in log.splitlines() if line.startswith('PERFIL salvo')]
        require(writes == ([SAVED,SAVED] if label=='gravar' else []),
                f'Gravações inesperadas em {label}: {writes}')

    before = digest(disk.read_bytes()) if disk else None
    report = run(ISO,case,dest,[],'personal',resolution=MODE,script=test,
                 personal=disk,attached=attached)
    after = digest(disk.read_bytes()) if disk else None
    require((before != after) == (label == 'gravar'),f'Mudança inesperada em {label}')
    report.update(ensaio=label,antes_sha256=before,depois_sha256=after,capturas=photos)
    return report


def main():
    info = dict(iso_sha256=digest(ISO.read_bytes()), testes=[])
    with tempfile.TemporaryDirectory(prefix='genesis-mesa-') as tmp:
        folder = Path(tmp)
        original = folder/'teste.raw'
        create(original)
        first = exercise(CASES[0],'gravar',DEST,original,True)
        info['geracoes'] = validate_image(original)
        reopen = exercise(CASES[1],'reabrir',DEST,original,True)
        require(reopen['pixels_rgb_sha256']==first['capturas']['mesa-clara'],
                'O tema claro não reapareceu após iniciar em UEFI')
        require(reopen['capturas']['notas']==first['capturas']['notas-claras'],
                'A nota não reapareceu após iniciar em UEFI')

        # Danifica um byte no texto da geração 2, apenas em uma cópia privada.
        damaged = folder/'copia.raw'
        copy = bytearray(original.read_bytes())
        copy[5*512 + 9] ^= 1
        damaged.write_bytes(copy)
        recover = exercise(CASES[0],'recuperar',DEST,damaged,True)
        require(recover['pixels_rgb_sha256']==first['pixels_rgb_sha256'],
                'O tema inicial não foi recuperado')
        require(recover['capturas']['notas']==first['capturas']['notas-gravadas'],
                'A geração anterior da nota não foi recuperada')

        outsider = folder/'sem-marcador.raw'
        outsider.write_bytes(bytes(SIZE))
        reject = exercise(CASES[0],'recusar',DEST,outsider)
        br = exercise(CASES[0],'abnt2',DEST)
        info['testes'] = [first,reopen,recover,reject,br]
    (DEST/'resultados.json').write_text(json.dumps(info,ensure_ascii=False,indent=2)+'\n',
                                        encoding='utf-8')
    print('Cinco inicializações verificadas. Notas, temas, recuperação, recusa e ABNT2.')


if __name__ == '__main__':
    main()
