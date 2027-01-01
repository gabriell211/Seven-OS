#!/usr/bin/env python3
"""Confere a troca de tema e duas janelas em cada resolução, em BIOS e UEFI."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, expect, send_key, snapshot
from resolutions import DEFAULTS


def verify(mode):
    size=tuple(map(int,mode.split('x')))
    target=OUT/'temas'/mode
    target.mkdir(parents=True,exist_ok=True)

    def boot(case):
        captures={}

        def interact(send,tty,record,path,png,original):
            def shot(label):
                previous=None
                until=time.monotonic()+8
                while time.monotonic()<until:
                    time.sleep(.20)
                    image=snapshot(send,path)
                    pixels=image.tobytes()
                    if image.size==size and previous==pixels:
                        image.save(png.with_stem(png.stem+'-'+label))
                        captures[label]=digest(pixels)
                        return image
                    previous=pixels
                raise RuntimeError('Quadro instável em '+mode+' '+label)

            def keys(*names):
                for name in names:
                    send_key(send,name)

            def theme(active):
                offset=record.stat().st_size
                keys('f6','t','esc')
                expect(record,offset,'TEMA claro='+str(active).lower())
                expect(record,offset,'FECHAR Ajustes')

            start=record.stat().st_size
            def spaces(active):
                offset=record.stat().st_size
                keys('f7')
                expect(record,offset,'ESPACOS aberto=true')
                frame=shot('espacos-'+active)
                require(changed(frame,reference.tobytes())>58000, 'Painel de espaços não apareceu')
                keys('esc')
                expect(record,offset,'ESPACOS aberto=false')
                require(shot('apos-espacos-'+active).tobytes()==reference.tobytes(),'A mesa não voltou')
            reference=original
            spaces('escuro')
            theme(True)
            light=shot('claro')
            require(changed(light,original.tobytes())>light.width*light.height//2,
                    'A troca de tema não atualizou o fundo e as superfícies')
            reference=light
            spaces('claro')
            keys('f4',*'genesis')
            expect(record,start,'JANELA Notas')
            keys('f5','4','2')
            expect(record,start,'JANELA Calculadora')
            windows=shot('janelas')
            require(changed(windows,light.tobytes())>85000,'Área visível insuficiente')
            keys('esc','esc')
            expect(record,start,'FECHAR Notas')
            require(shot('restaurado').tobytes()==light.tobytes(),'Janelas deixaram marcas')
            theme(False)
            require(shot('escuro').tobytes()==original.tobytes(),'Tema original divergente')
            transcript=record.read_bytes()[start:].decode().replace('\r','')
            require('PANIC' not in transcript and 'ERRO' not in transcript,transcript)
            png.with_suffix('.interacao.log').write_text(transcript,encoding='utf-8')

        info=run(iso,case,target,[],'normal',resolution=size,script=interact)
        info['capturas']=captures
        return info

    with tempfile.TemporaryDirectory(prefix='genesis-theme-') as tmp:
        build=OUT
        if mode!='1024x768':
            build=Path(tmp)
            env=dict(os.environ,GENESIS_OUT=str(build),GENESIS_RESOLUTION=mode)
            subprocess.run(['bash','tools/image.sh'],cwd=ROOT,env=env,check=True)
        iso=build/'seven-genesis.iso'
        with ThreadPoolExecutor(max_workers=2) as pool:
            cases=list(pool.map(boot,CASES[:2]))
        compare(cases)
        require(cases[0]['capturas']==cases[1]['capturas'],'Imagens BIOS e UEFI diferentes')
        return dict(resolucao=mode,iso_sha256=digest(iso.read_bytes()),
                    kernel_sha256=digest((build/'genesis.elf').read_bytes()),testes=cases)


if __name__=='__main__':
    report=dict(modos=[verify(mode) for mode in ('1024x768',*DEFAULTS)])
    (OUT/'temas'/'resultados.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',
                                               encoding='utf-8')
    print('Dois temas em quatro resoluções e dois firmwares verificados.')
