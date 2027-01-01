#!/usr/bin/env python3
"""Valida as dez seções, contraste, brilho, galeria e cancelamento em VMs."""
import json
import time
from check import OUT, CASES, digest, compare, require, run
from console_checks import send_key, click, move, expect, changed
from icon_checks import steady

ISO=OUT/'seven-genesis.iso'
DEST=OUT/'secoes'
SECTIONS=('geral','sistema','rede','dispositivos','aparencia','espacos',
          'aplicativos','acessibilidade','privacidade','atualizacoes')


def exercise(case):
    suite=case[0].lower()
    folder=DEST/suite
    folder.mkdir(parents=True,exist_ok=True)
    captures={}

    def interact(send,tty,record,path,png,desktop):
        x,y=512,384
        start=record.stat().st_size

        def key(code,marker):
            pos=record.stat().st_size
            send_key(send,code)
            expect(record,pos,marker+'\n')

        def press(u,v,marker=None):
            nonlocal x,y
            move(send,'x',u-x)
            move(send,'y',v-y)
            x,y=u,v
            time.sleep(.1)
            pos=record.stat().st_size
            click(send)
            expect(record,pos,f'CLIQUE {u} {v}\n')
            if marker:
                expect(record,pos,marker+'\n')

        def shot(name,predicate):
            image=steady(send,path,predicate,name)
            image.save(folder/(name+'.png'))
            captures[name]=digest(image.tobytes())
            return image

        def restore(name,other):
            return shot(name,lambda im: im.tobytes()==other.tobytes())

        def section(i):
            key(str(i),f'CONFIG pagina={i}')

        try:
            key('f6','JANELA Ajustes')
            last=desktop
            pages=[]
            for idx,name in enumerate(SECTIONS):
                if idx:
                    section(idx)
                old=last.tobytes()
                last=shot(name,lambda im:changed(im,old)>3500)
                pages.append(last)
            require(len(set(captures.values()))==10,'Há seções indistinguíveis')
            section(7)
            key('c','CONTRASTE ativo=true')
            shot('contraste',lambda im:changed(im,pages[7].tobytes())>400000)
            key('c','CONTRASTE ativo=false')
            restore('contraste-restaurado',pages[7])
            section(0)
            restore('retorno',pages[0])

            press(470,534,'BRILHO 50')
            corner=pages[0].getpixel((512,30))
            half=shot('metade',lambda im:im.getpixel((512,30))==tuple(v//2 for v in corner))
            require(changed(half,pages[0].tobytes())>700000,'Brilho não afeta a mesa inteira')
            press(610,534,'BRILHO 100')
            section(0)
            restore('brilho-restaurado',pages[0])
            section(4)
            press(935,382)
            gallery=shot('galeria',lambda im:changed(im,pages[4].tobytes())>170000)
            press(777,492)
            draft=shot('rascunho-dunas',lambda im:changed(im,gallery.tobytes())>170000)
            require(changed(draft,pages[4].tobytes())>30000,'Seleção sem prévia das dunas')
            key('esc','FECHAR Ajustes')
            restore('sem-gravar',desktop)
            key('f6','JANELA Ajustes')
            section(4)
            restore('descarte',pages[4])
            key('esc','FECHAR Ajustes')
            restore('final',desktop)
        finally:
            trace=record.read_bytes()[start:].decode(errors='replace').replace('\r','')
            (folder/'interacao.log').write_text(trace,encoding='utf-8')
        require(not any(bad in trace for bad in ('PANIC','ERRO','DUPLO ','ESTILO ','PERFIL salvo')),trace)

    info=run(ISO,case,folder,[],'normal',script=interact)
    info.update(ensaio=suite,capturas=captures)
    return info


if __name__=='__main__':
    tests=[exercise(case) for case in CASES[:2]]
    compare(tests)
    for name,first in tests[0]['capturas'].items():
        same=first==tests[1]['capturas'][name]
        require(same==(name!='sistema'),f'Diferença inesperada em {name}')
    (DEST/'resultados.json').write_text(json.dumps(dict(iso_sha256=digest(ISO.read_bytes()),
                                             testes=tests),indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    print('Seções, contraste, brilho e prévia sem gravação validados em BIOS e UEFI.')
