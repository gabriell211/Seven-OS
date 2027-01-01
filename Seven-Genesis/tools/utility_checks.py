#!/usr/bin/env python3
"""Seven Orbit, teclado brasileiro de fábrica e Lixeira na mesma sessão."""
import json
import time
from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import steady
from network_checks import AREA, verify_page

DEST=OUT/'utilitarios'
ISO=OUT/'seven-genesis.iso'

def shortcuts(home):
    # Um símbolo de cor sólida pode ter poucas cores mesmo com antialias.
    # Compare todos os pixels opacos de cada desenho com seu bloco RGBA.
    targets={1:('YouTube',338),2:('GitHub',425),3:('Drive',512),4:('Gmail',599)}
    atlas=(ROOT/'assets/orbit.bin').read_bytes()
    require(atlas[:4]==b'SGO1','Atlas do Seven Orbit inválido')
    offset=4
    while offset<len(atlas):
        icon,size,left,top,w,h=atlas[offset:offset+6]
        offset+=6
        data=atlas[offset:offset+w*h*4]
        offset+=w*h*4
        if size!=32 or icon not in targets:
            continue
        name,cx=targets.pop(icon)
        opaque=0
        for j in range(w*h):
            r,g,b,a=data[j*4:j*4+4]
            if a==255:
                pos=(cx-16+left+j%w,478-16+top+j//w)
                require(home.getpixel(pos)==(r,g,b),f'Atalho {name} divergente em {pos}')
                opaque+=1
        require(opaque>250,f'Área opaca insuficiente em {name}')
    require(not targets,'Atalho ausente no atlas do Seven Orbit')

def exercise(case):
    stage=case[0].lower()
    dest=DEST/stage
    dest.mkdir(parents=True,exist_ok=True)
    shots={}

    def script(send,tty,record,path,png,desktop):
        begin=record.stat().st_size
        x,y=512,384
        last=desktop
        def shot(name, minimum=50):
            nonlocal last
            base=last.tobytes()
            pic=steady(send,path,lambda p: changed(p,base)>minimum,name)
            pic.save(dest/(name+'.png'))
            shots[name]=digest(pic.tobytes())
            last=pic
            return pic
        def key(code,marker=None,*chord):
            start=record.stat().st_size
            send_key(send,code,*chord)
            if marker:
                expect(record,start,marker)
            # Em TCG concorrente a liberação de Shift e AltGr pode atrasar.
            if chord or code=='down':
                time.sleep(.14)
        def hit(px,py,marker=None):
            nonlocal x,y
            move(send,'x',px-x)
            move(send,'y',py-y)
            x,y=px,py
            time.sleep(.12)  # aguardar o último movimento PS/2
            start=record.stat().st_size
            click(send)
            expect(record,start,f'CLIQUE {x} {y}\n')
            if marker:
                expect(record,start,marker)
        def cmd(text,expected=None):
            start=record.stat().st_size
            tty.sendall((text+'\n').encode())
            result=expect(record,start,'TERMINAL_DONE\n')
            require('seven > '+text+'\n' in result and (expected is None or expected in result),result)
        def address(url,marker):
            key('ctrl',None,'l')
            for ch in url:
                if ch==':':
                    key('shift',None,'slash')
                elif ch=='/':
                    key('alt_r',None,'q')
                elif ch=='.':
                    key('dot')
                else:
                    key(ch)
            key('ret',marker)
        try:
            key('f3','JANELA Terminal')
            cmd('set-content ola.html <h1>Biblioteca</h1>')
            cmd('add-content ola.html <p>Arquivo da mesa</p>')
            key('esc','FECHAR Terminal')
            hit(402,724,'PARTICULAS fim')
            home=shot('inicio',130000)
            shortcuts(home)
            key('alt',None,'f')
            for _ in range(9):
                key('down')
            key('ret','NAVEGADOR origem=interno linhas=8 voltar=true avancar=false')
            verify_page(shot('ajuda',13000),'Ajuda',0,180)
            hit(91,146,'NAVEGADOR origem=interno linhas=5 voltar=false avancar=true')
            shot('voltar',13000)
            hit(124,146,'NAVEGADOR origem=interno linhas=8 voltar=true avancar=false')
            shot('avancar',13000)
            # Só PS/2 de fábrica. Shift + slash e AltGr + Q precisam gerar : e /.
            address('arquivo:///ola.html','NAVEGADOR origem=arquivo linhas=2')
            opened=shot('pagina-local',6900)
            address('https://example.invalid','NAVEGADOR origem=externo linhas=5')
            shot('sem-rede',2800)
            key('backspace','NAVEGADOR origem=arquivo linhas=2')
            same=shot('local-recuperada')
            page=AREA
            verify_page(opened,'Biblioteca',3,216)
            verify_page(same,'Arquivo da mesa',2,250)
            require(opened.crop(page).tobytes()==same.crop(page).tobytes(),'Conteúdo mudou ao voltar')
            key('esc','FECHAR Seven Orbit')
            key('f3','JANELA Terminal')
            cmd('rm ola.html')
            key('esc','FECHAR Terminal')
            full=shot('com-papel')
            region=(751,705,789,743)
            empty=desktop.crop(region).tobytes()
            require(changed(full.crop(region),empty)>100,'A Lixeira não mudou ao remover o arquivo')
            hit(770,724,'JANELA Lixeira')
            shot('lixeira',45000)
            hit(732,549)
            shot('confirmacao',1700)
            hit(590,549)
            shot('cancelada',1700)
            hit(590,549,'LIXEIRA restaurar=true sucesso=true itens=0')
            shot('restaurada',3200)
            key('esc','FECHAR Lixeira')
            restored=shot('sem-papel',45000)
            require(restored.tobytes()==desktop.tobytes(),'A mesa não voltou ao estado inicial')
            key('f3','JANELA Terminal')
            cmd('cat ola.html','<h1>Biblioteca</h1>\n<p>Arquivo da mesa</p>')
            cmd('rm ola.html')
            cmd('set-content ola.html existente')
            key('esc','FECHAR Terminal')
            key('f10','JANELA Lixeira')
            key('ret','LIXEIRA restaurar=true sucesso=false itens=1')
            shot('conflito',45000)
            hit(732,549)
            hit(732,549,'LIXEIRA restaurar=false sucesso=true itens=0')
            shot('excluida',3100)
            key('esc','FECHAR Lixeira')
            key('f3','JANELA Terminal')
            cmd('cat ola.html','\nexistente\n')
            key('esc','FECHAR Terminal')
            key('f9','PARTICULAS fim')
            address('arquivo:///ola.html','NAVEGADOR origem=arquivo linhas=1')
            single=shot('substituto',120000)
            require(opened.crop(page).tobytes()!=single.crop(page).tobytes(),'Reutilizou o conteúdo anterior')
            key('esc','FECHAR Seven Orbit')
            shot('fim',120000)
            require(shots['fim']==digest(desktop.tobytes()),'A mesa final diverge')
        finally:
            log=record.read_bytes()[begin:].decode(errors='replace').replace('\r','')
            (dest/'interacao.log').write_text(log,encoding='utf-8')
        require(not any(x in log for x in ('PANIC','ERRO','TECLADO br=','DUPLO ')),log)
        require(log.count('LIXEIRA restaurar=')==3 and log.count('NAVEGADOR origem=')==7,log)

    row=run(ISO,case,dest,[],'normal',script=script)
    row.update(ensaio=stage,capturas=shots)
    return row


def main():
    tests=[exercise(c) for c in CASES[:2]]
    compare(tests)
    require(tests[0]['capturas']==tests[1]['capturas'],'Pixels divergentes entre os firmwares')
    data=dict(iso_sha256=digest(ISO.read_bytes()),testes=tests)
    (DEST/'resultados.json').write_text(json.dumps(data,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    print('Navegação local, ABNT2 e recuperação pela Lixeira confirmados em BIOS e UEFI.')

if __name__=='__main__':
    main()
