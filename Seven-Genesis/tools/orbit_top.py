#!/usr/bin/env python3
"""Abas superiores padrão, sem conexão externa. Confere teclas, cliques e pixels."""
import argparse
import json
import time

from check import CASES, OUT, ROOT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from network_checks import verify_text
from orbit_checks import MODES, SHORTCUTS, check_icon, empty_cycle, new_tab_ready, tiles


LIBRARY = ((4, 'favoritos', 'Favoritos'), (2, 'historico', 'Histórico da aba'),
           (3, 'downloads', 'Downloads da sessão'))
TOOLS = ('Instalar página como app', 'Abas abertas', 'Recarregar página', 'Privacidade', 'Ajuda')


def menu_row(top, index):
    separators = sum(index >= n for n in (2, 5, 8, 10))
    return top + 84 + 23 + index * 31 + separators * 8


def submenu_y(top, index, rows):
    """O submenu é alinhado ao comando, sem ultrapassar a base do menu."""
    return min(menu_row(top, index) - 21, top + 84 + 389 - 52 - 32 * max(1, rows))


def exercise(iso, mode, case, atlas):
    _, x, y, w, _ = MODES[mode]
    size = tuple(map(int, mode.split('x')))
    folder = OUT / ('orbit-topo-' + mode) / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)
    win = (x, y, x+w, y+566)
    tabrow = (x+40, y+5, x+w-136, y+45)
    body = (x+20, y+94, x+w-20, y+544)
    shots, screens, marks = {}, {}, []
    step = min((w - 279)//len(SHORTCUTS), 184)
    sixth = min((w - 279)//6, 184)
    right = x + w

    def script(send, tty, record, path, png, desktop):
        del tty, png
        pos = (size[0]//2, size[1]//2)
        start = record.stat().st_size

        def hit(px, py, marker=None):
            nonlocal pos
            move(send, 'x', px-pos[0])
            move(send, 'y', py-pos[1])
            pos = (px,py)
            time.sleep(.16)
            index = record.stat().st_size
            click(send)
            expect(record,index,f'CLIQUE {px} {py}\n')
            if marker:
                expect(record,index,marker)

        def key(*codes, marker=None):
            index = record.stat().st_size
            send_key(send,*codes)
            if marker:
                expect(record,index,marker)
            time.sleep(.10)

        def steady(send, path, ready, name):
            deadline = time.monotonic() + 10
            before = None
            while time.monotonic() < deadline:
                time.sleep(.14)
                current = snapshot(send,path)
                require(current.size == size, 'Resolução inesperada')
                if current == before and ready(current):
                    return current
                before = current
            raise RuntimeError(f'Quadro ausente em {name}')

        def title(expected, font, px, py):
            # O menu pode levar dois quadros para substituir o realce da opção.
            origin = px - 292
            def match(frame):
                try:
                    verify_text(frame.crop((origin,0,size[0],size[1])),expected,font,py)
                    return True
                except RuntimeError:
                    return False
            return match

        def save(name, ready):
            pic = steady(send,path,ready,name)
            pic.save(folder/(name+'.png'))
            shots[name] = digest(pic.crop(win).tobytes())
            screens[name] = digest(pic.tobytes())
            return pic

        try:
            key('f9', marker='PARTICULAS fim')
            home = save('inicio', lambda p: changed(p,desktop.tobytes())>135000)
            for i,(label,icon) in enumerate(SHORTCUTS):
                marks.append(check_icon(home,atlas,label,icon,20,x+101+i*step,y+16))
            marks.append(check_icon(home,atlas,'Seven Orbit',0,140,x+w//2-70,y+105))
            marks.append(check_icon(home,atlas,'Marca superior',0,24,x+52,y+14))
            before = home.crop(tabrow).tobytes()
            empty_cycle(send,record)
            save('sem-abas',lambda p: p.crop(win)==home.crop(win))
            hit(x+110+4*step,y+26,'ORBIT abas=1 ativa=1')
            blank = save('nova',lambda p: new_tab_ready(p,atlas,x+101,y+16))
            marks.append(check_icon(blank,atlas,'Nova aba',0,20,x+101,y+16))
            # Fechar a única aba pelo X devolve os quatro atalhos.
            hit(x+92+184-18,y+26,'ORBIT abas=0 ativa=0')
            key('ctrl','l')
            key('esc')
            save('fechada',lambda p: p.crop(win)==home.crop(win))
            hit(x+125+step,y+26,'NAVEGADOR origem=interno linhas=8 ')
            doc = save('ajuda',title('Ajuda',0,x+w//2-320,y+97))
            marks.append(check_icon(doc,atlas,'Ajuda',6,20,x+101,y+16))
            hit(x+133,y+63,'ORBIT abas=1 ativa=0')
            saved = save('inicio-com-aba',lambda p: p.crop(body)!=doc.crop(body))
            check_icon(saved,atlas,'Seven Orbit',0,140,x+w//2-70,y+105)
            check_icon(saved,atlas,'Ajuda',6,20,x+101,y+16)
            hit(x+125,y+26,'ORBIT abas=1 ativa=1')
            save('reativada',lambda p: p.crop(body)==doc.crop(body))

            # Verificar a largura mínima e o ciclo nos dois sentidos no limite.
            for n in range(2,7):
                key('ctrl','t',marker=f'ORBIT abas={n} ativa={n}')
            six = save('seis-abas',lambda p: p.crop(body)==blank.crop(body)
                       and new_tab_ready(p,atlas,x+101+5*sixth,y+16))
            for i in range(6):
                check_icon(six,atlas,'Ajuda' if i==0 else 'Nova aba',6 if i==0 else 0,
                           20,x+101+i*sixth,y+16)
            key('ctrl','tab',marker='ORBIT abas=6 ativa=1')
            save('proxima',lambda p: p.crop(body)==doc.crop(body))
            key('ctrl','shift','tab',marker='ORBIT abas=6 ativa=6')
            save('anterior',lambda p: p.crop(tabrow)==six.crop(tabrow) and p.crop(body)==six.crop(body))
            for n in range(5,0,-1):
                key('ctrl','w',marker=f'ORBIT abas={n} ativa={n}')
            save('apos-fechar',lambda p: p.crop(body)==doc.crop(body))
            key('ctrl','w',marker='ORBIT abas=0 ativa=0')
            save('sem-documento',lambda p: p.crop(win)==home.crop(win))

            # O botão à esquerda abre diretamente o submenu de ferramentas.
            main = title('Nova aba',0,right-426+45,y+84+8+7)
            hit(x+27,y+29)
            tool_y = submenu_y(y,6,len(TOOLS))
            tool_title = title('Mais ferramentas',1,right-722,tool_y+12)
            tools = save('ferramentas',lambda p: main(p) and tool_title(p))
            for i,label in enumerate(TOOLS):
                require(title(label,0,right-722,tool_y+51+i*32)(tools),
                        f'Comando ausente em Mais ferramentas: {label}')
            key('esc')
            key('esc')
            save('retorno',lambda p: p.crop(win)==home.crop(win))
            for i,name,label in LIBRARY:
                hit(right-170,y+63)
                if 'mais' not in shots:
                    save('mais',main)
                else:
                    steady(send,path,main,'Mais')
                hit(right-289,menu_row(y,i))
                sub = title(label,1,right-722,submenu_y(y,i,1)+12)
                save(name,lambda p: main(p) and sub(p))
                # O primeiro Esc fecha o submenu e o segundo fecha Mais.
                key('esc')
                key('esc')
                steady(send,path,lambda p: p.crop(win)==home.crop(win),'volta de '+name)
            key('f6',marker='JANELA Ajustes')
            key('t',marker='TEMA claro=true')
            key('esc',marker='FECHAR Ajustes')
            save('claro',lambda p:changed(p.crop(tabrow),before)>9000)
            key('f6',marker='JANELA Ajustes')
            key('t',marker='TEMA claro=false')
            key('esc',marker='FECHAR Ajustes')
            save('escuro',lambda p: p.crop(win)==home.crop(win))
            key('esc',marker='FECHAR Seven Orbit')
            save('fim',lambda p: p==desktop)
        except RuntimeError:
            snapshot(send,path).save(folder/'falha.png')
            raise
        finally:
            trace = record.read_bytes()[start:].decode(errors='replace').replace('\r','')
            (folder/'interacao.log').write_text(trace,encoding='utf-8')
        require(not any(w in trace for w in ('PANIC','ERRO','INTERNET ','NAVEGADOR origem=externo')),
                'Navegação inesperada ou falha')
        require(len({shots[k] for k in ('mais','favoritos','historico','downloads')})==4,
                'Destinos de biblioteca não se distinguiram')

    row = run(iso,case,folder,[],'normal',resolution=size,script=script,rtc='2026-12-30T21:48:00')
    require(screens['fim']==row['pixels_rgb_sha256'], 'A mesa inicial não foi restaurada')
    row.update(ensaio=case[0].lower(), capturas=screens, icones=marks,
               abas_iniciais=0, atalhos_iniciais=len(SHORTCUTS), janelas=shots)
    return row


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--resolution',choices=MODES,default='1024x768')
    mode = ap.parse_args().resolution
    iso = MODES[mode][0]
    raw = (ROOT/'assets/orbit.bin').read_bytes()
    atlas = tiles(raw)
    rows = [exercise(iso,mode,case,atlas) for case in CASES[:2]]
    compare(rows)
    require(rows[0]['janelas']==rows[1]['janelas'],'Telas diferentes entre BIOS e UEFI')
    report = dict(iso_sha256=digest(iso.read_bytes()), atlas_sha256=digest(raw),
                  resolucao=mode,rede=False,testes=rows)
    (OUT/('orbit-topo-'+mode)/'resultados.json').write_text(
        json.dumps(report,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    print('Abas superiores, ferramentas, temas e biblioteca em BIOS e UEFI',mode)


if __name__ == '__main__':
    main()
