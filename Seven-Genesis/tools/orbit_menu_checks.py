#!/usr/bin/env python3
"""Ensaio de teclado, ponteiro e temas no menu de três pontos do Orbit."""
import json
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import click, expect, move, send_key, snapshot
from icon_checks import steady
from network_checks import verify_text
from orbit_top import TOOLS, menu_row, submenu_y

ISO = OUT/'seven-genesis.iso'
DEST = OUT/'orbit-menu'
WINDOW = (62,83,962,649)
PANEL = (536,167,810,556)
STYLE_Y = submenu_y(83,5,6)
TOOLS_Y = submenu_y(83,6,len(TOOLS))
CHILD = (224,STYLE_Y,532,556)


def exercise(case):
    folder = DEST / case[0].lower()
    folder.mkdir(parents=True,exist_ok=True)
    captures = {}
    checks = {}

    def script(send,tty,record,path,png,desktop):
        del tty,png
        pos = (512,384)
        start = record.stat().st_size

        def key(*codes, marker=None):
            when = record.stat().st_size
            send_key(send,*codes)
            if marker:
                expect(record,when,marker)
            time.sleep(.16)

        def hit(x,y):
            nonlocal pos
            move(send,'x',x-pos[0])
            move(send,'y',y-pos[1])
            pos=x,y
            time.sleep(.17)
            step=record.stat().st_size
            click(send)
            expect(record,step,f'CLIQUE {x} {y}\n')

        def label(picture,text,font,x,y):
            return verify_text(picture.crop((x-292,0,1024,768)),text,font,y)

        def shows(text,font,x,y):
            def valid(p):
                try:
                    label(p,text,font,x,y)
                    return True
                except RuntimeError:
                    return False
            return valid

        def shot(name,ready):
            pic=steady(send,path,ready,name)
            pic.save(folder/(name+'.png'))
            captures[name]=digest(pic.crop(WINDOW).tobytes())
            return pic

        def rows(picture):
            for i,text in enumerate(('Nova aba','Início','Histórico','Downloads','Favoritos',
                                     'Personalizar','Mais ferramentas','Instalar página como app',
                                     'Privacidade','Ajuda','Fechar aba')):
                checks[text]=label(picture,text,0,581,menu_row(83,i)-8)

        try:
            key('f9',marker='PARTICULAS fim')
            home=steady(send,path,lambda p:p!=desktop,'início')
            visible=shows('Nova aba',0,581,182)
            normal=lambda p:p.crop(WINDOW)==home.crop(WINDOW)
            hit(792,146)
            rows(shot('mais',visible))
            hit(673,menu_row(83,5))
            style=shot('personalizar',shows('Personalizar',1,240,STYLE_Y+12))
            checks['movimento']=label(style,'Reduzir movimento',0,240,STYLE_Y+147)
            hit(842,276)
            key('ctrl','l')
            key('esc')
            steady(send,path,normal,'clique fora')
            hit(792,146)
            steady(send,path,visible,'Mais')
            # A seta fica à direita dos glifos de “Mais ferramentas”.
            hit(745,menu_row(83,6))
            tools=shot('ferramentas',shows('Mais ferramentas',1,240,TOOLS_Y+12))
            for i,text in enumerate(TOOLS):
                label(tools,text,0,240,TOOLS_Y+51+i*32)
            key('esc')
            key('esc')
            steady(send,path,normal,'fechar ferramentas')
            key('alt','f')
            shot('teclado',visible)
            for _ in range(5):
                key('down')
            key('right')
            shot('submenu-teclado',shows('Personalizar',1,240,STYLE_Y+12))
            key('left')
            key('esc')
            steady(send,path,normal,'volta pelas setas')
            for chord, name, idx in [(('ctrl','h'),'Histórico da aba',2),
                                     (('ctrl','j'),'Downloads da sessão',3),
                                     (('ctrl','shift','o'),'Favoritos',4)]:
                key(*chord)
                steady(send,path,shows(name,1,240,submenu_y(83,idx,1)+12),name)
                key('esc')
                key('esc')
                steady(send,path,normal,'volta ao início')
            key('alt','e')
            key('ret',marker='ORBIT abas=1 ativa=1')
            key('alt','f')
            key('up')
            key('ret',marker='ORBIT abas=0 ativa=0')
            steady(send,path,normal,'fechar apenas a nova aba')
            key('f6',marker='JANELA Ajustes')
            key('t',marker='TEMA claro=true')
            key('esc',marker='FECHAR Ajustes')
            hit(792,146)
            light=shot('claro',visible)
            rows(light)
            require(light.crop(PANEL)!=style.crop(PANEL),'Paleta não mudou')
            hit(673,menu_row(83,5))
            child=shot('personalizar-claro',shows('Personalizar',1,240,STYLE_Y+12))
            require(style.crop(CHILD)!=child.crop(CHILD),'Submenu não mudou de tema')
            key('esc')
            key('esc')
            key('esc',marker='FECHAR Seven Orbit')
        except RuntimeError:
            snapshot(send,path).save(folder/'falha.png')
            raise
        finally:
            trace=record.read_bytes()[start:].decode(errors='replace').replace('\r','')
            (folder/'interacao.log').write_text(trace)
        require(not any(t in trace for t in ('PANIC','ERRO','NAVEGADOR origem=','INTERNET ')),trace)
    row=run(ISO,case,folder,[],'normal',script=script,rtc='2026-12-30T21:48:00')
    row.update(janelas=captures, glifos=checks)
    return row


def main():
    tests=[exercise(c) for c in CASES[:2]]
    compare(tests)
    require(tests[0]['janelas']==tests[1]['janelas'],'Menu diferente entre BIOS e UEFI')
    result=dict(iso_sha256=digest(ISO.read_bytes()),rede=False,testes=tests)
    (DEST/'resultados.json').write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n')
    print('Menu e atalhos em duas paletas, com BIOS e UEFI.')


if __name__=='__main__':
    main()
