#!/usr/bin/env python3
"""Confere a procedência dos resultados antes de consolidar a matriz local."""
from collections import Counter
import json
import re
import struct
import zlib
from PIL import Image
from check import OUT, ROOT, digest, require
from settings_layout import verify_layout
from audio_checks import inspect_pcm
from audio_profile_checks import signal_peak
from process_checks import FAULTS, verify_launch
from console_checks import changed
import network_checks as web
import orbit_checks as orbit
import orbit_address_checks as address
import orbit_install_checks as sites
import orbit_motion
import orbit_reading as reading
from orbit_top import TOOLS, menu_row, submenu_y


def sha(path):
    return digest(path.read_bytes())


def read(group):
    return json.loads((OUT/group/'resultados.json').read_text(encoding='utf-8'))


def orbit_origin(mode, result):
    iso=orbit.MODES[mode][0]
    atlas=(ROOT/'assets/orbit.bin').read_bytes()
    rows=result['testes']
    require(result['resolucao']==mode and result['rede'] is False
            and result['iso_sha256']==sha(iso) and result['atlas_sha256']==digest(atlas)
            and sorted(r['firmware'] for r in rows)==['BIOS','UEFI'], f'Origem divergente no Orbit em {mode}')
    return orbit.tiles(atlas),rows


def tab_cycle_events(count):
    """A primeira aba contém a Ajuda. As outras foram criadas pelo teclado."""
    return [*(f'ORBIT abas={n} ativa={n}' for n in range(2,count+1)),
            f'ORBIT abas={count} ativa=1',f'ORBIT abas={count} ativa={count}',
            *(f'ORBIT abas={n} ativa={n}' for n in range(count-1,-1,-1))]


def check_tab_cycle(pics,atlas,doc,body,strip,multiple,positions):
    """Compara apenas o documento ao trocar de aba. A barra mostra a seleção."""
    first=positions[0]
    icons=[orbit.check_icon(pics['nova-aba' if doc=='documentacao' else 'nova'],
                            atlas,'Nova aba',0,20,*first),
           orbit.check_icon(pics[doc],atlas,'Ajuda',6,20,*first)]
    orbit.check_icon(pics['inicio-com-aba'],atlas,'Ajuda',6,20,*first)
    for i,pos in enumerate(positions):
        orbit.check_icon(pics[multiple],atlas,'Nova aba' if i else 'Ajuda',0 if i else 6,20,*pos)
    document=pics[doc].crop(body)
    blank=pics['nova-aba' if doc=='documentacao' else 'nova'].crop(body)
    require(blank!=document and pics['inicio-com-aba'].crop(body)!=document
            and all(pics[k].crop(body)==blank for k in (multiple,'anterior')) and
            all(pics[k].crop(body)==document for k in ('reativada','proxima','apos-fechar'))
            and pics[doc].crop(strip)!=pics['inicio-com-aba'].crop(strip)
            and pics['proxima'].crop(strip)!=pics[multiple].crop(strip)==pics['anterior'].crop(strip),
            'A seleção ou o documento não foi restaurado no ciclo de abas')
    return icons


def cursor_tile():
    """Recupera a seta do atlas GSI1 para conferir sua presença na repetição."""
    data=(ROOT/'assets/icones.bin').read_bytes()
    magic,count=struct.unpack_from('<4sI',data)
    require(magic==b'GSI1','Atlas inválido para o ponteiro')
    for i in range(count):
        icon,w,h,_,start=struct.unpack_from('<4BI',data,8+i*8)
        if (icon,w,h)==(9,18,21):
            rgba=data[start:start+4*w*h]
            require(len(rgba)==4*w*h,'Ponteiro truncado')
            return {(icon,w):(0,0,w,rgba)}
    raise RuntimeError('Ponteiro ausente')


def check_motion(mode, result):
    """Amostras móveis variam por VM. Só as telas em repouso precisam ser idênticas."""
    items,rows=orbit_origin(mode,result)
    _,left,top,width,sidebar=orbit.MODES[mode]
    cx,cy=left+width//2,top+175
    size=tuple(map(int,mode.split('x')))
    cursor=cursor_tile()
    reference=rows[0]['capturas']
    coords=[[cx,cy],[left+width-86,top+528],[cx,top+242],[cx,cy]]
    clicks=[f'CLIQUE {x} {y}' for x,y in coords]
    cycle=['PARTICULAS inicio','PARTICULAS fim']
    expected=['JANELA Seven Orbit',*cycle,clicks[0],*cycle,clicks[1],clicks[2],
              'PARTICULAS reduzidas',clicks[3],'FECHAR Seven Orbit']
    for row in rows:
        fw=row['firmware'].lower()
        folder=OUT/('orbit-movimento-'+mode)/fw
        log=(folder/'interacao.log').read_text(encoding='utf-8')
        events=[s for s in log.splitlines() if s.startswith(('JANELA ','PARTICULAS ','CLIQUE ','FECHAR '))]
        require(events==expected and not any(s in log for s in
                ('INTERNET ','NAVEGADOR origem=externo','PANIC','ERRO','DUPLO ')),
                f'Sequência de partículas inconsistente em {folder}')
        shots=row['capturas']
        require(row['ensaio']==fw and row['caso']==fw+'-virtio-gpu' and row['resolucao']==mode
                and row['centro_px']==[cx,cy] and row['cliques_xy']==coords and not row['duplos_cliques']
                and set(row['ciclos'])=={'abertura','clique'} and row['movimento_reduzido'] is True
                and shots['inicio']==shots['retorno']==shots['reduzido']==reference['inicio']
                and shots['fim']==row['pixels_rgb_sha256']==reference['fim']
                and shots['personalizar'] not in (shots['inicio'],shots['fim']),
                f'Repetição ou redução incompleta em {folder}')

        def frame(key):
            with Image.open(folder/(key+'.png')) as screen:
                require(screen.size==size, f'Dimensões inválidas em {folder}/{key}')
                return screen.convert('RGB')

        home=frame('inicio')
        require(row['icone']==orbit.check_icon(home,items,'Seven Orbit',0,140,cx-70,cy-70),
                f'Ícone da animação divergente em {folder}')
        for action,metrics in row['ciclos'].items():
            # A seta fica dentro da área permitida, longe das extremidades
            # medidas. Conferir os pixels da seta nos três quadros do clique.
            frames=[frame(action+'-'+part) for part in ('ida','trama','volta')]
            if action=='clique':
                for pic in frames:
                    orbit.check_icon(pic,cursor,'Ponteiro',9,18,cx,cy)

            def verify(key,pic):
                actual=digest(pic.tobytes())
                require(actual==shots[key], f'Quadro divergente em {folder}/{key}')
                return actual

            measured=orbit_motion.inspect(frames,home,home,cx,cy,action,verify)
            require(0<metrics['pico']<metrics['quadros_observados']-1 and
                    tuple(metrics['limite_px'])==measured['limite_px'] and
                    all(metrics[k]==measured[k] for k in ('pixels_esquerda','pixels_direita')),
                    f'Medição inconsistente em {folder}/{action}')


OPEN=['JANELA Seven Orbit','PARTICULAS inicio','PARTICULAS fim']
CLOSE='FECHAR Seven Orbit'


def nav(lines,back='true',forward='false',source='interno'):
    return f'NAVEGADOR origem={source} linhas={lines} voltar={back} avancar={forward}'


def orbit_runs(group,result,mode,keys,events):
    """Vincula a serial de cada firmware à ISO, ao ensaio e aos PNGs esperados."""
    rows=result['testes']
    size=tuple(map(int,mode.split('x')))
    network=group=='orbit-downloads'
    audio=group in ('orbit-voz','orbit-ensino','orbit-voz-humana')
    _,x,y,w,_=orbit.MODES[mode]
    window=(x,y,x+w,y+566)
    require(result['iso_sha256']==sha(orbit.MODES[mode][0])
            and sorted(r['firmware'] for r in rows)==['BIOS','UEFI']
            and rows[0]['pixels_rgb_sha256']==rows[1]['pixels_rgb_sha256']
            and (network or result['rede'] is False), f'Origem divergente em {group}')
    for row in rows:
        fw=row['firmware'].lower()
        folder=OUT/group/fw
        require(row['ensaio']==fw and row['caso']==fw+'-virtio-gpu'
                and row['resolucao']==mode and not row['duplos_cliques']
                and set(row['capturas'])==set(keys.split()),
                f'Ensaio incompleto em {folder}')
        boot=(folder/(row['caso']+'.log')).read_text(encoding='utf-8')
        log=(folder/'interacao.log').read_text(encoding='utf-8')
        actions=[s for s in log.splitlines() if s.startswith(('JANELA ','PARTICULAS ','CLIQUE ',
                 'FECHAR ','ORBIT ','TEMA ','VOZ ','INTERNET ','NAVEGADOR '))]
        require(actions==events, f'Ações divergentes em {folder}: {actions}')
        require(not any(s in log for s in ('PANIC','ERRO','DUPLO '))
                and ('PROBE rtl8139 OK' in boot)==network and ('PROBE ac97 OK' in boot)==audio
                and f'VIDEO virtio-gpu {mode}' in boot and f'BOOT x86_64 {row["firmware"]}' in boot,
                f'Dispositivos divergentes ou falha em {folder}')
        pics={}
        for key in (*keys.split(),row['caso']):
            with Image.open(folder/(key+'.png')) as screen:
                require(screen.size==size, f'Dimensões incorretas em {folder}/{key}')
                pics[key]=screen.convert('RGB')
        if 'janelas' in row and not group.startswith('orbit-controles-'):
            require(row['janelas']=={k:digest(pics[k].crop(window).tobytes()) for k in keys.split()},
                    f'Recortes de janela divergentes em {folder}')
        yield row,pics


def glyph(pic,text,font,x,y):
    """A primeira coluna do comparador de máscaras de texto é 292."""
    return web.verify_text(pic.crop((x-292,0,pic.width,pic.height)),text,font,y)


def check_menu(result):
    """O menu guarda só o recorte da janela. Ler cada PNG no diretório do firmware."""
    style=('personalizar','submenu-teclado','personalizar-claro')
    keys=('mais','teclado','claro','ferramentas',*style)
    labels=('Nova aba','Início','Histórico','Downloads','Favoritos','Personalizar',
            'Mais ferramentas','Instalar página como app','Privacidade','Ajuda','Fechar aba')
    style_y=submenu_y(83,5,6)
    tools_y=submenu_y(83,6,len(TOOLS))
    click=['CLIQUE 792 146','CLIQUE 673 361']
    events=[*OPEN,*click,'CLIQUE 842 276','CLIQUE 792 146','CLIQUE 745 392',
            'ORBIT abas=1 ativa=1','ORBIT abas=0 ativa=0',
            'JANELA Ajustes','TEMA claro=true','FECHAR Ajustes',*click,CLOSE]
    rows=result['testes']
    require(result['iso_sha256']==sha(OUT/'seven-genesis.iso') and result['rede'] is False
            and sorted(row['firmware'] for row in rows)==['BIOS','UEFI']
            and rows[0]['pixels_rgb_sha256']==rows[1]['pixels_rgb_sha256']
            and rows[0]['janelas']==rows[1]['janelas'], 'Origem ou telas divergentes no menu')
    for row in rows:
        fw=row['firmware'].lower()
        folder=OUT/'orbit-menu'/fw
        boot=(folder/(row['caso']+'.log')).read_text(encoding='utf-8')
        log=(folder/'interacao.log').read_text(encoding='utf-8')
        require(row['caso']==fw+'-virtio-gpu' and row['resolucao']=='1024x768'
                and not row['duplos_cliques'] and f'BOOT x86_64 {row["firmware"]}' in boot
                and 'VIDEO virtio-gpu 1024x768' in boot and 'MOUSE ps2=true' in boot
                and 'PROBE rtl8139 OK' not in boot and 'PROBE ac97 OK' not in boot
                and log.splitlines()==events, f'Dispositivos ou ações divergentes em {folder}')
        pics={}
        for key in keys:
            with Image.open(folder/(key+'.png')) as pic:
                require(pic.size==(1024,768), f'Dimensões incorretas em {folder}/{key}')
                pics[key]=pic.convert('RGB')
        require(row['janelas']=={k:digest(p.crop((62,83,962,649)).tobytes()) for k,p in pics.items()},
                f'Recortes divergentes no menu em {folder}')
        for key,pic in pics.items():
            checks={text:glyph(pic,text,0,581,menu_row(83,i)-8) for i,text in enumerate(labels)}
            if key=='claro':
                checks['movimento']=glyph(pics['personalizar'],'Reduzir movimento',0,240,style_y+147)
                require(checks==row['glifos'], f'Glifos divergentes no menu em {folder}')
            if key in style:
                glyph(pic,'Personalizar',1,240,style_y+12)
                glyph(pic,'Reduzir movimento',0,240,style_y+147)
        glyph(pics['ferramentas'],'Mais ferramentas',1,240,tools_y+12)
        for i,text in enumerate(TOOLS):
            glyph(pics['ferramentas'],text,0,240,tools_y+51+i*32)
        panel=(536,167,810,556)
        child=(224,style_y,532,556)
        require(pics['claro'].crop(panel)!=pics['mais'].crop(panel)
                and pics['personalizar-claro'].crop(child)!=pics['personalizar'].crop(child),
                f'Menu ou submenu sem mudança de tema em {folder}')


def check_address(result):
    labels=address.hints('aju','Ajuda','seven://ajuda')
    text={'inicio':(address.HOME,), 'digitacao':labels, 'sugestao':labels,
          'ajuda':address.HELP, 'casinha':(address.HOME,), 'edicao':(address.HELP[0],),
          'privacidade':address.PRIVACY}
    events=[*OPEN,'CLIQUE 512 401',nav(8),'ORBIT abas=1 ativa=0',nav(8),'CLIQUE 430 235',nav(9),CLOSE]
    atlas=orbit.tiles((ROOT/'assets/orbit.bin').read_bytes())
    ref=result['testes'][0]['janelas']
    for row,pics in orbit_runs('orbit-endereco',result,'1024x768',' '.join(text),events):
        folder=OUT/'orbit-endereco'/row['ensaio']
        require(row['janelas']==ref and len(set(ref.values()))==len(text)
                and (folder/'interacao.log').read_text(encoding='utf-8').splitlines()==events
                and 'MOUSE ps2=true' in (folder/(row['caso']+'.log')).read_text(encoding='utf-8'),
                f'Barra de endereço ou ações divergentes em {folder}')
        checks={k:[dict(texto=s,fonte=f,origem_px=[x,y],**glyph(pics[k],s,f,x,y))
                   for s,f,x,y in entries] for k,entries in text.items()}
        require(row['glifos']==checks, f'Glifos divergentes na barra em {folder}')
        for key in ('inicio','casinha'):
            orbit.check_icon(pics[key],atlas,'Seven Orbit',0,140,442,188)
        for i,(label,icon) in enumerate(orbit.SHORTCUTS):
            orbit.check_icon(pics['inicio'],atlas,label,icon,20,163+155*i,99)
        orbit.check_icon(pics['casinha'],atlas,'Ajuda',6,20,163,99)
        diff=changed(pics['sugestao'].crop(address.CHOICE),pics['digitacao'].crop(address.CHOICE).tobytes())
        require(all(address.two_rows(pics[k]) for k in ('digitacao','sugestao'))
                and diff==row['pixels_alterados']['realce_ajuda'] and diff>1000
                and row['pixels_alterados']['insercao_j']>25, f'Edição ou realce ausente em {folder}')


def check_top(mode,result):
    """O teste de abas superiores guarda os hashes da janela, sem o relógio."""
    _,x,y,w,_=orbit.MODES[mode]
    step=min((w-279)//4,184)
    narrow=min((w-279)//6,184)
    cx=x+w//2
    keys=('inicio sem-abas nova fechada ajuda inicio-com-aba reativada seis-abas proxima '
          'anterior apos-fechar sem-documento ferramentas retorno mais favoritos historico downloads '
          'claro escuro fim')
    menus=[(4,'favoritos','Favoritos'),(2,'historico','Histórico da aba'),
           (3,'downloads','Downloads da sessão')]
    events=[*OPEN,f'CLIQUE {x+110+4*step} {y+26}','ORBIT abas=1 ativa=1',
            f'CLIQUE {x+258} {y+26}','ORBIT abas=0 ativa=0',f'CLIQUE {x+125+step} {y+26}',
            nav(8),f'CLIQUE {x+133} {y+63}','ORBIT abas=1 ativa=0',
            f'CLIQUE {x+125} {y+26}','ORBIT abas=1 ativa=1',
            *tab_cycle_events(6),f'CLIQUE {x+27} {y+29}']
    for i,_,_ in menus:
        events.extend([f'CLIQUE {x+w-170} {y+63}',f'CLIQUE {x+w-289} {y+115+i*31}'])
    events.extend(['JANELA Ajustes','TEMA claro=true','FECHAR Ajustes',
                   'JANELA Ajustes','TEMA claro=false','FECHAR Ajustes',CLOSE])
    atlas,rows=orbit_origin(mode,result)
    require(rows[0]['janelas']==rows[1]['janelas'],
            f'Abas superiores diferentes entre firmwares em {mode}')
    tabs=(x+40,y+5,x+w-136,y+45)
    body=(x+20,y+94,x+w-20,y+544)
    positions=[(x+101+i*narrow,y+16) for i in range(6)]
    for row,pics in orbit_runs('orbit-topo-'+mode,result,mode,keys,events):
        home=pics['inicio']
        icons=[orbit.check_icon(home,atlas,label,icon,20,x+101+i*step,y+16)
               for i,(label,icon) in enumerate(orbit.SHORTCUTS)]
        icons.append(orbit.check_icon(home,atlas,'Seven Orbit',0,140,cx-70,y+105))
        icons.append(orbit.check_icon(home,atlas,'Marca superior',0,24,x+52,y+14))
        orbit.check_icon(pics['inicio-com-aba'],atlas,'Seven Orbit',0,140,cx-70,y+105)
        icons.extend(check_tab_cycle(pics,atlas,'ajuda',body,tabs,'seis-abas',positions))
        before=home.crop(tabs).tobytes()
        require(row['icones']==icons and row['capturas']['fim']==row['pixels_rgb_sha256']
                and row['abas_iniciais']==0 and row['atalhos_iniciais']==len(orbit.SHORTCUTS)==4
                and all(row['janelas'][k]==row['janelas']['inicio']
                        for k in ('sem-abas','fechada','sem-documento','retorno','escuro'))
                and changed(pics['claro'].crop(tabs),before)>9000
                and pics['ajuda'].crop(tabs)!=pics['nova'].crop(tabs),
                f'Abas, tema ou retorno incorreto em {mode}')
        glyph(pics['ajuda'],'Ajuda',0,cx-320,y+97)
        glyph(pics['ajuda'],'Abra um arquivo HTML',3,cx-320,y+133)
        glyph(pics['mais'],'Nova aba',0,x+w-381,y+99)
        tools_y=submenu_y(y,6,len(TOOLS))
        glyph(pics['ferramentas'],'Nova aba',0,x+w-381,y+99)
        glyph(pics['ferramentas'],'Mais ferramentas',1,x+w-722,tools_y+12)
        for i,text in enumerate(TOOLS):
            glyph(pics['ferramentas'],text,0,x+w-722,tools_y+51+i*32)
        require(len({row['janelas'][k] for k in ('mais','favoritos','historico','downloads','ferramentas')})==5,
                'Menu ou submenu indistinguível')
        for i,key,title in menus:
            glyph(pics[key],'Nova aba',0,x+w-381,y+99)
            glyph(pics[key],title,1,x+w-722,y+106+i*31)


def check_reading(result):
    keys='primeira antes outra-aba menu selecionada retorno restaurada'
    coords=[['Endereço',530,146],['Próxima',901,623],['Abas abertas',704,146],
            ['Rotas',512,229],['Fechar Ajuda',504,109],['Anterior',792,623]]
    clicks=[f'CLIQUE {x} {y}' for _,x,y in coords]
    routes=reading.ROUTES
    events=['JANELA Terminal','FECHAR Terminal',*OPEN,clicks[0],nav(len(routes),source='arquivo'),
            clicks[1],'ORBIT abas=2 ativa=2',nav(8),clicks[2],clicks[3],'ORBIT abas=2 ativa=1',
            clicks[4],'ORBIT abas=1 ativa=1',clicks[5],CLOSE]
    require(result['linhas']==routes and tuple(result['documento_px'])==web.AREA
            and result['testes'][0]['janelas']==result['testes'][1]['janelas'],
            'Origem ou posição da leitura divergente')
    commands=['seven > set-content r.html <title>Rotas</title>']
    commands.extend('seven > add-content r.html '+''.join('<p>'+s for s in routes[i:i+3])
                    for i in range(0,len(routes),3))
    for row,pics in orbit_runs('orbit-leitura',result,'1024x768',keys,events):
        log=(OUT/'orbit-leitura'/row['ensaio']/'interacao.log').read_text(encoding='utf-8')
        require([s for s in log.splitlines() if s.startswith('seven > ')]==commands
                and log.count('TERMINAL_DONE')==len(commands), 'HTML de teste divergente')
        content={k:digest(pics[k].crop(web.AREA).tobytes())
                 for k in ('primeira','antes','selecionada','retorno','restaurada')}
        windows=row['janelas']
        require(row['cliques_xy']==coords and content==row['conteudo']
                and content['selecionada']==content['antes']==content['retorno']
                and windows['primeira']==windows['restaurada'] and windows['antes']==windows['retorno']
                and changed(pics['primeira'].crop(web.AREA),pics['antes'].crop(web.AREA).tobytes())>400,
                'Rolagem ou posição do texto divergente')
        labels={'inicio':web.verify_page(pics['primeira'],routes[0],2,216),
                'titulo':web.verify_page(pics['antes'],'Rotas',0,180),
                'menu':glyph(pics['menu'],'Abas abertas',3,334,176),
                'primeira':glyph(pics['menu'],'Rotas',0,336,221),
                'segunda':glyph(pics['menu'],'Ajuda',0,336,253),
                'outra-aba':web.verify_page(pics['outra-aba'],'Ajuda',0,180)}
        for i,route in enumerate(routes[-reading.VISIBLE:]):
            labels[route]=web.verify_page(pics['antes'],route,2,216+34*i)
        require(row['glifos']==labels,'Glifos da leitura divergentes')


def check_controls(mode,result):
    _,left,top,width,_=orbit.MODES[mode]
    right,cx=left+width,left+width//2
    step=min((width-279)//4,184)
    window=(left,top,right,top+566)
    content=(left+20,top+94,right-20,top+491)
    star=(right-325,top+53,right-305,top+73)
    keys=('inicio ferramentas seguranca discreto-escuro claro discreto-claro atalho lista-abas '
          'documentacao marcada privacidade historico favoritos pelo-favorito sem-favoritos')
    # As duas execuções podem atravessar a virada do minuto em etapas diferentes.
    # Comparar a janela inteira sem incluir o relógio da mesa.
    ref=result['testes'][0]['janelas']
    extra=('endereco nova-aba fechou-aba fechou-ferramentas fechou-painel planeta-escuro planeta-claro '
           'escuro removeu-atalho inicio-com-aba ajuda pelo-historico voltou avancou pagina-inicial '
           'desmarcada fim')
    require(result['resolucao']==mode and result['testes'][1]['janelas']==ref
            and set(ref)==set(keys.split()+extra.split())
            and all(re.fullmatch('[0-9a-f]{64}',s) for s in ref.values()),
            f'Janelas do Orbit diferentes entre firmwares em {mode}')
    clicks=[]
    events=[*OPEN,'ORBIT abas=1 ativa=1','ORBIT abas=0 ativa=0']

    def hit(label,x,y=63,*effects):
        clicks.append([label,x,top+y])
        events.extend([f'CLIQUE {x} {top+y}',*effects])

    def item(label,index,*effects):
        hit(label,cx,146+index*32,*effects)

    hit('Mais ferramentas',left+27,29)
    hit('Abas abertas',right-584,353)
    hit('Segurança',left+177)
    for flag in ('true','false'):
        hit('Personalizar',right-86,528)
        item('Fundo discreto',1)
        hit('Mais',right-170)
        # Centros do menu dos três pontos e do submenu à esquerda.
        hit('Personalizar',right-289,278)
        hit('Planeta e anéis',right-584,289)
        events.extend(['JANELA Ajustes','TEMA claro='+flag,'FECHAR Ajustes'])
    hit('Adicionar',cx+174,395)
    hit('Personalizar',right-86,528)
    item('Remover atalho',2)
    hit('Lista de abas',right-258)
    hit('Documentação',left+125+step,26,nav(8))
    hit('Início',left+133,63,'ORBIT abas=1 ativa=0')
    hit('Mais',right-170)
    hit('Ajuda',right-289,410,nav(8))
    hit('Recarregar',left+98,63,nav(8))
    hit('Favoritar',right-315)
    hit('Perfil',right-213)
    item('Privacidade',1,nav(9))
    hit('Página anterior',right-584,248,nav(8))
    hit('Voltar',left+29,63,nav(9,forward='true'))
    hit('Avançar',left+62,63,nav(8))
    hit('Mais',right-170)
    hit('Início',right-289,138,'ORBIT abas=2 ativa=0')
    hit('Abrir favorito',right-584,278,nav(8))
    hit('Remover favorito',right-315)
    events.append(CLOSE)
    for row,pics in orbit_runs('orbit-controles-'+mode,result,mode,keys,events):
        require(row['cliques']==clicks and all(digest(pic.crop(window).tobytes())==
                ref['fim' if key==row['caso'] else key] for key,pic in pics.items()),
                f'Cliques ou recortes do Orbit inconsistentes em {mode}')
        glyph(pics['ferramentas'],'Abas abertas',0,right-722,top+344)
        glyph(pics['lista-abas'],'Nenhuma aba aberta',0,cx-179,top+141)
        glyph(pics['historico'],'seven://ajuda',0,right-722,top+239)
        glyph(pics['favoritos'],'seven://ajuda',0,right-722,top+269)
        glyph(pics['sem-favoritos'],'Use a estrela para salvar',0,right-722,top+269)
        # Abrir o favorito pelo Início cria uma terceira aba com a mesma página.
        unique=[k for k in keys.split() if k!='pelo-favorito']
        require(len({ref[k] for k in unique})==len(unique)
                and all(ref[k]==ref['inicio'] for k in ('fechou-aba','fechou-ferramentas','fechou-painel',
                        'planeta-escuro','escuro','removeu-atalho'))
                and ref['claro']==ref['planeta-claro']
                and pics['claro'].crop(content)==pics['inicio'].crop(content)
                and pics['pelo-favorito'].crop(content)==pics['marcada'].crop(content)
                and pics['pelo-favorito'].crop(star)==pics['marcada'].crop(star)
                and ref['inicio']!=ref['endereco']!=ref['nova-aba']!=ref['inicio']
                and pics['documentacao'].crop(content)==pics['marcada'].crop(content)
                and pics['documentacao'].crop(star)==pics['privacidade'].crop(star)
                and pics['marcada'].crop(star)!=pics['documentacao'].crop(star),
                f'Restauração dos controles ou favoritos inconsistente em {mode}')
        sky=(left+12,top+458,right-18,top+498)
        for key in ('discreto-escuro','discreto-claro'):
            require(len(pics[key].crop(sky).getcolors(2) or [])==1, f'Fundo não uniforme em {mode}/{key}')


def site_profile_hashes():
    """Reproduz em memória os estados do disco descartável, inclusive a cópia anterior."""
    disk=bytearray(sites.SIZE)
    disk[:512]=sites.header()
    hashes=[digest(disk)]
    url=web.LOCAL.encode('ascii')
    styles=bytes((0,0,0,60,0,100))*5
    records=(b'GNS-UI04\x04'+styles+bytes((255,1,len(url)))+url,b'GNS-UI01\x04')
    for generation,payload in enumerate(records,1):
        offset=512 if generation==1 else 2048
        data=payload.ljust(1024,b'\0')
        meta=bytearray(512)
        meta[:16]=b'GENESIS-STATE-V1'
        struct.pack_into('<QII',meta,16,generation,len(payload),zlib.crc32(data))
        struct.pack_into('<I',meta,508,zlib.crc32(meta[:508]))
        disk[offset:offset+1536]=meta+data
        hashes.append(digest(disk))
    return hashes


def check_site_install(result):
    """Liga o atalho ao perfil, aos pixels e à sequência de cliques nos três boots."""
    rows=result['testes']
    require([r['ensaio'] for r in rows]==['bios','uefi','final'] and result['publica'] is False
            and result['iso_sha256']==sha(OUT/'seven-genesis.iso')
            and result['site_icon_sha256']==sha(ROOT/'src/site_icon.rs')
            and result['html_sha256']==digest(web.HTML) and result['url']==web.LOCAL
            and result['placa']=='rtl8139' and result['rtc']==sites.RTC
            and tuple(result['recorte_atalho'])==sites.SHORTCUT, 'Origem do app do Orbit divergente')
    menu=(('Nova aba',0,581,182),(sites.INSTALL,0,581,415))
    dialog=((sites.INSTALL+'?',3,370,259),('Adicionar à área de trabalho e à busca.',0,370,290),
            (web.LOCAL,0,318,330),
            ('HTTP sem proteção · Salvar no perfil local',0,312,408),
            ('Cancelar',1,504,445),('Instalar',1,630,445))
    labels=[
        {'mesa':(), 'inicio':(), 'pagina':sites.PAGE, 'menu':menu, 'confirmacao':dialog,
         'cancelada':sites.PAGE, 'menu-apos-cancelar':menu,
         'ferramentas':(('Mais ferramentas',1,240,356),(sites.INSTALL,0,240,395)),
         'instalar':dialog, 'instalado':sites.PAGE, 'atalho':sites.LABEL},
        {'mesa':sites.LABEL, 'inicio':(), 'documentacao':sites.DOC, 'oculta':sites.LABEL,
         'app':sites.APP, 'minimizado':sites.DOC, 'restaurado':sites.APP, 'fechado':sites.DOC,
         'inicio-com-aba':sites.TAB, 'menu':(menu[0],(sites.MANAGE,0,581,415)),
         'apps':sites.APPS,
         'desinstalar':((sites.REMOVE+'?',3,370,259),('O atalho sairá da área de trabalho.',0,370,290),
                        dialog[2],('A página atual continuará aberta.',0,312,408),
                        dialog[4],('Remover',1,626,445)),
         'removido':sites.TAB, 'sem-atalho':()},
        {'mesa':()}]
    response=f'INTERNET pagina tls=false bytes={len(web.HTML)} linhas=3'
    # O registro de navegação precede o envio à fila compartilhada.
    # As cinco linhas são a página de espera local. A resposta é verificada à parte.
    nav_site=nav(5,source='externo')
    confirm='ORBIT confirmar app'
    select=['CLIQUE 792 146','CLIQUE 763 423',confirm]
    events=[
        [*OPEN,nav_site,response,*select,'CLIQUE 792 146','CLIQUE 745 392','CLIQUE 450 403',
         confirm,'PERFIL salvo bytes=64','ORBIT app instalado',CLOSE],
        [*OPEN,'CLIQUE 342 109',nav(8),'MESA oculta=true','CLIQUE 85 94','CLIQUE 85 94',
         'JANELA Aplicativo da web','ORBIT app aberto',response,
         'CLIQUE 865 104','JANELA Aplicativo da web Minimize',
         'CLIQUE 832 725','JANELA Aplicativo da web','CLIQUE 934 104','FECHAR Aplicativo da web',
         'CLIQUE 195 146','ORBIT abas=1 ativa=0','CLIQUE 792 146','CLIQUE 763 423',
         'CLIQUE 444 230',confirm,'PERFIL salvo bytes=9','ORBIT app removido',CLOSE],
        []]
    headers={'Host':web.HOST,'Accept-Language':'pt-BR','Accept-Encoding':'identity','Connection':'close'}
    request=dict(metodo='GET',caminho='/',cabecalhos=headers)
    profiles=site_profile_hashes()
    for i,row in enumerate(rows):
        stage=row['ensaio']
        folder=OUT/'orbit-instalacao'/stage
        fw='UEFI' if i==1 else 'BIOS'
        case=fw.lower()+'-virtio-gpu'
        coords=[list(map(int,s.split()[1:])) for s in events[i] if s.startswith('CLIQUE ')]
        require(row['firmware']==fw and row['caso']==case and row['resolucao']=='1024x768'
                and row['atalhos_iniciais']==row['duplos_cliques_atalho']==int(i==1)
                and row['duplos_cliques']==0 and row['cliques_xy']==coords
                and row['requisicoes']==([request] if i<2 else [])
                and row['perfil_antes_sha256']==profiles[i]
                and row['perfil_depois_sha256']==profiles[min(i+1,2)], f'Perfil ou cliques em {folder}')
        boot=(folder/(case+'.log')).read_text(encoding='utf-8')
        log=(folder/'interacao.log').read_text(encoding='utf-8')
        actions=log.partition('GENESIS_READY\n')[2].splitlines()
        require(log.startswith(boot) and log.count('REDE ipv4=ativo\n')==1
                and all(t in boot for t in (f'BOOT x86_64 {fw}', 'VIDEO virtio-gpu 1024x768',
                    'MOUSE ps2=true','PROBE rtl8139 OK','PROBE virtio-blk OK','GENESIS_READY\n',
                    f'ORBIT atalhos={int(i==1)}\n',
                    f'PERFIL lido bytes={(0,64,9)[i]} claro=false contraste=false br=true\n'))
                and not any(t in log for t in ('PANIC','ERRO','falha ao salvar','PERFIL protegido'))
                and [s for s in actions if s!='REDE ipv4=ativo']==events[i],
                f'Serial inesperada na instalação em {folder}: {actions}')
        shots=row['capturas']
        require(shots.keys()==labels[i].keys() and shots['mesa']==row['pixels_rgb_sha256'],
                f'Capturas incompletas em {folder}')
        pics={}
        checks={}
        for key,fields in labels[i].items():
            with Image.open(folder/(key+'.png')) as screen:
                require(screen.size==(1024,768), f'Resolução divergente em {folder}/{key}')
                pic=pics[key]=screen.convert('RGB')
            require(digest(pic.tobytes())==shots[key], f'Pixels divergentes em {folder}/{key}')
            if fields:
                checks[key]=[dict(texto=t,fonte=f,origem_px=[x,y],**glyph(pic,t,f,x,y))
                             for t,f,x,y in fields]
        require(checks==row['glifos'], f'Textos do app divergentes em {folder}')
        if i==0:
            area=pics['pagina'].crop(web.AREA)
            body=pics['pagina'].crop(sites.BODY)
            shortcut=pics['atalho'].crop(sites.SHORTCUT)
            pixels=changed(shortcut,pics['mesa'].crop(sites.SHORTCUT).tobytes())
            icon=sites.site_icon(pics['atalho'],pics['mesa'],pics['instalar'])
            require(pics['cancelada'].crop(sites.WINDOW)==pics['pagina'].crop(sites.WINDOW)
                    and pics['instalado'].crop(web.AREA)==area and row['icone']==icon
                    and row['pixels_atalho']==pixels and pixels>600
                    and row['atalho_rgb_sha256']==digest(shortcut.tobytes())
                    and row['conteudo_rgb_sha256']==digest(body.tobytes()),
                    'Cancelamento, documento ou ícone do app divergente')
        elif i==1:
            doc=pics['documentacao'].crop(sites.WINDOW)
            dock=pics['documentacao'].crop(sites.SITE_DOCK)
            app=pics['app']
            require(sites.standalone(app)
                    and app.crop(sites.APP_BODY)==body
                    and row['conteudo_rgb_sha256']==digest(body.tobytes())
                    and pics['oculta'].crop(sites.WINDOW)==pics['mesa'].crop(sites.WINDOW)
                    and all(pics[k].crop(sites.WINDOW)==doc for k in ('minimizado','fechado'))
                    and pics['restaurado'].crop(sites.WINDOW)==app.crop(sites.WINDOW)
                    and all(changed(pics[k].crop(sites.SITE_DOCK),dock.tobytes())>650
                            for k in ('app','minimizado','restaurado'))
                    and pics['fechado'].crop(sites.SITE_DOCK)==dock,
                    'O aplicativo não preservou a janela independente, o Dock ou a aba original')
            require(pics['removido'].crop(web.AREA)==pics['inicio-com-aba'].crop(web.AREA)
                    ==pics['inicio'].crop(web.AREA)
                    and shots['mesa']==rows[0]['capturas']['atalho']
                    and shots['sem-atalho']==rows[0]['capturas']['mesa'],
                    'A abertura ou remoção do atalho não preservou o conteúdo')
        else:
            require(shots['mesa']==rows[0]['capturas']['mesa'], 'O atalho reapareceu após o reinício')


def check_downloads(result):
    keys='inicio origem painel salvo reaberto lista copia recarregada removida fim'
    coords=[[378,329],[378,361],[160,146],[378,393]]
    clicks=[f'CLIQUE {x} {y}' for x,y in coords]
    events=[*OPEN,nav(5,source='externo'),f'INTERNET pagina tls=false bytes={len(web.HTML)} linhas=3',
            clicks[0],'ORBIT download salvo',CLOSE,*OPEN,clicks[1],nav(3),clicks[2],nav(3),
            clicks[3],'ORBIT downloads limpos',nav(1),nav(1),CLOSE]
    headers={'Host':web.HOST,'Accept-Language':'pt-BR','Accept-Encoding':'identity','Connection':'close'}
    require(result['html_sha256']==digest(web.HTML) and result['publica'] is False
            and result['url']==web.LOCAL and result['placa']=='rtl8139' and result['copia']=='orbit://salvas/1'
            and result['testes'][0]['capturas']==result['testes'][1]['capturas'],
            'Origem ou telas de download diferentes')
    for row,pics in orbit_runs('orbit-downloads',result,'1024x768',keys,events):
        shots=row['capturas']
        require(row['cliques_xy']==coords and row['servidor_encerrado_antes_da_leitura'] is True
                and row['requisicoes']==[dict(metodo='GET',caminho='/',cabecalhos=headers)]
                and row['bytes_html']==len(web.HTML) and shots['inicio']==shots['reaberto']
                and shots['copia']==shots['recarregada'] and shots['fim']==row['pixels_rgb_sha256'],
                'Download ou leitura sem rede divergente')
        rows=(240,353,511,404)
        address=(256,131,635,162)
        glyph(pics['painel'],'Downloads da sessão',1,240,282)
        glyph(pics['salvo'],web.LOCAL,0,240,353)
        glyph(pics['lista'],'Limpar downloads',0,240,385)
        origin,copy=pics['origem'],pics['copia']
        require(pics['painel'].crop(rows)!=pics['salvo'].crop(rows)==pics['lista'].crop(rows)
                and changed(copy.crop(address),origin.crop(address).tobytes())>120
                and origin.crop(web.AREA)==copy.crop(web.AREA)
                and digest(copy.crop(web.AREA).tobytes())==row['conteudo_rgb_sha256']
                and web.verify_page(pics['removida'],'Cópia indisponível neste espaço',3,216)==row['aviso'],
                'Conteúdo, lista ou aviso de remoção divergente')
        for key in ('origem','copia'):
            pic=pics[key]
            require(row['texto_'+key]==dict(titulo=web.verify_page(pic,web.HEADING,3,216),
                    paragrafo=web.verify_page(pic,web.PARAGRAPH,2,250),link=web.verify_page(pic,web.LINK,1,284)),
                    f'Glifos do download divergentes em {key}')


def check_voice(result):
    keys='inicio escuta entrada parada ajuda retorno cancelada parada-manual descartada fim'
    mic=[738,402]
    coords=[mic,[643,402],mic,[381,402],mic,[600,402],mic,mic]
    clicks=[f'CLIQUE {x} {y}' for x,y in coords]
    events=[*OPEN,clicks[0],'VOZ ouvindo','VOZ parada',clicks[1],'VOZ preenchida',nav(8),
            nav(5,back='false',forward='true'),clicks[2],'VOZ ouvindo',clicks[3],'VOZ cancelada',
            clicks[4],'VOZ ouvindo',clicks[5],'VOZ parada','VOZ cancelada',
            clicks[6],'VOZ ouvindo',clicks[7],'VOZ cancelada',CLOSE]
    signal=result['entrada']
    require(result['dispositivo_fisico'] is False and signal['termo']=='documentação'
            and signal['velocidade']==151 and signal['altura']==55
            and signal['taxa_hz']==48000 and signal['canais']==2 and signal['formato']=='s16le'
            and signal['bytes']==48000*4*10 and 0<signal['quadros_fala']<108000
            and re.fullmatch('[0-9a-f]{64}',signal['sha256']), 'Entrada sintética de voz divergente')
    wave=(399,382,582,422)
    search=(331,387,619,414)
    reference=result['testes'][0]['capturas']
    for row,pics in orbit_runs('orbit-voz',result,'1024x768',keys,events):
        shots=row['capturas']
        require(row['microfone_px']==mic and row['cliques_xy']==coords and row['cancelamento'] is True
                and row['escuta_ms']>=1500 and 400<=row['parada_manual_ms']<=1000
                and shots['fim']==row['pixels_rgb_sha256'] and all(shots[k]==reference[k]
                    for k in ('inicio','ajuda','retorno','cancelada','descartada','fim')),
                'Escuta, envio ou cancelamento divergente')
        active=pics['escuta'].crop(wave)
        grey=sum(1 for p in active.getdata() if 50<max(p)<235 and max(p)-min(p)<28)
        # Conferir as bordas da cápsula de 310 × 46 e a mudança no botão de
        # parada. A seta cobre o centro do quadrado durante a parada manual.
        for key in ('escuta','parada','parada-manual'):
            pixel=pics[key].getpixel
            require(all(min(pixel(p))>200 for p in ((357,402),(666,402),(403,379),(403,424)))
                    and all(max(pixel(p))<80 for p in ((356,402),(667,402),(403,378),(403,425)))
                    and pixel((603,402))==((16,16,16) if key=='escuta' else (160,160,162))
                    and pixel((381,402))==(17,17,17) and pixel((653,402))==(0,167,243),
                    f'Controles do gravador divergentes em {key}')
        # O relatório guarda o máximo entre várias amostras, duas delas salvas.
        require(all(sum(pics[k].crop(wave).convert('L').histogram()[235:])>5400
                    for k in ('entrada','escuta','parada','parada-manual'))
                and grey==row['cinzas_px']>20 and 20<row['variacao_px']<=active.width*active.height
                and changed(active,pics['entrada'].crop(wave).tobytes())<=row['variacao_px']
                and all(pics[k].crop(search)==pics['inicio'].crop(search)
                        for k in ('retorno','cancelada','descartada'))
                and glyph(pics['ajuda'],'Ajuda',0,192,180)==row['titulo']
                and glyph(pics['ajuda'],'Abra um arquivo HTML',3,192,216)==row['cabecalho'],
                'Onda, restauração da busca ou página reconhecida divergente')


def check_voice_sources(result):
    """Os PCM de entrada são temporários. Conferir os metadados registrados."""
    source=result['entrada']
    require(result['dispositivo_fisico'] is False and source['taxa_hz']==48000
            and source['canais']==2 and source['formato']=='s16le'
            and re.fullmatch('[0-9a-f]{64}',source['sha256']), 'Entrada AC97 divergente')
    return source


def check_teaching(result):
    keys='destino ensino salva repeticao atalhos apagada apos-excluir desconhecida silencio sem-sinal'
    setup=[876,611]
    mic,send=[738,402],[643,402]
    coords=[setup,[512,357],send,mic,send,setup,[512,389],mic,send,mic,send]
    clicks=[f'CLIQUE {x} {y}' for x,y in coords]
    capture=['VOZ ouvindo','VOZ parada']
    events=[*OPEN,*clicks[:2],*capture,clicks[2],clicks[3],*capture,clicks[4],
            'VOZ preenchida',nav(9),nav(5,back='false',forward='true'),*clicks[5:8],
            *capture,clicks[8],'VOZ sem resultado',clicks[9],*capture,clicks[10],'VOZ sem resultado',CLOSE]
    source=check_voice_sources(result)
    require(source['termo']=='biblioteca azul' and source['bytes']==1920000
            and result['destino']=='seven://atalhos'
            and source['ensino']['sha256']!=source['repeticao']['sha256'],
            'Origem ou destino do ensino incorreto')
    for key,speed,pitch in [('ensino',151,55),('repeticao',158,51)]:
        s=source[key]
        require(0<s['quadros']<96000 and s['velocidade']==speed and s['altura']==pitch
                and re.fullmatch('[0-9a-f]{64}',s['sha256']), f'Fala sintética divergente em {key}')
    messages={'salva':'Pesquisa por voz salva neste espaço.',
              'apagada':'Pesquisas de voz pessoais apagadas.',
              'desconhecida':'Não reconheci. Tente ajuda ou notícias.',
              'sem-sinal':'Fale uma frase curta perto do microfone.'}
    wave=(399,382,582,422)
    ref=result['testes'][0]['janelas']
    for row,pics in orbit_runs('orbit-ensino',result,'1024x768',keys,events):
        labels={k:glyph(pics[k],text,0,333,224) for k,text in messages.items()}
        labels['titulo']=glyph(pics['atalhos'],'Atalhos',0,192,180)
        labels['cabecalho']=glyph(pics['atalhos'],'Atalhos do Seven OS Genesis',3,192,216)
        require(row['cliques_xy']==coords and labels==row['glifos']
                and glyph(pics['destino'],result['destino'],2,313,391)['divergencias']<10
                and all(row['janelas'][k]==ref[k] for k in ('destino','atalhos',*messages))
                and pics['ensino'].crop(wave)!=pics['repeticao'].crop(wave)
                and all(sum(pics[k].crop(wave).convert('L').histogram()[235:])>5400
                        for k in ('ensino','repeticao','apos-excluir','silencio')),
                'Telas divergentes no ensino ou na exclusão da frase')


def human_host():
    """Distinguir o ensaio do reconhecedor no host dos dois sinais nas VMs."""
    host=json.loads((OUT/'orbit-voz-humana'/'host.json').read_text(encoding='utf-8'))
    files=['tools/voice_samples.rs','src/orbit_voice.rs','src/voice_features.rs','assets/orbit/voz.bin']
    sources=json.loads((ROOT/'tests/voz-fontes.json').read_text(encoding='utf-8'))
    require(host['vm'] is False and host['taxa_hz']==8000 and host['canais']==1 and host['formato']=='s16le'
            and host['sha256']=={p:sha(ROOT/p) for p in files} and len(host['testes'])==len(sources)==10,
            'Ensaio de fala humana do host divergente')
    for rec,source in zip(host['testes'],sources,strict=True):
        require(all(rec[k]==v for k,v in source.items()) and 0<rec['quadros']<120000
                and all(re.fullmatch('[0-9a-f]{64}',rec[k]) for k in ('pcm_sha256','mono_sha256'))
                and re.fullmatch(r'(Ok|Err)\(.+\)',rec['resposta']), 'Registro de fala divergente do catálogo')
    return host['testes']


def check_human(result,host):
    source=check_voice_sources(result)
    expected=[{k:v for k,v in rec.items() if k not in ('resposta','mono_sha256')}
              for rec in host if rec['autor']=='Juliano P. Junho']
    require([r['termo'] for r in expected]==['ajuda','dois'] and source['gravacoes']==expected
            and source['bytes']==960000, 'Gravações da VM divergentes do catálogo e do host')
    keys='inicio fala-ajuda sugestao ajuda fala-dois recusa'
    coords=[[738,402],[643,402]]*2
    capture=['CLIQUE 738 402','VOZ ouvindo','VOZ parada','CLIQUE 643 402']
    events=[*OPEN,*capture,'VOZ revisar',nav(8),nav(5,back='false',forward='true'),
            *capture,'VOZ sem resultado',CLOSE]
    wave=(402,382,580,421)
    ref=result['testes'][0]['janelas']
    for row,pics in orbit_runs('orbit-voz-humana',result,'1024x768',keys,events):
        labels={'sugestao':glyph(pics['sugestao'],'seven://ajuda',2,313,391),
                'titulo':glyph(pics['ajuda'],'Ajuda',0,192,180),
                'cabecalho':glyph(pics['ajuda'],'Abra um arquivo HTML',3,192,216),
                'recusa':glyph(pics['recusa'],'Não reconheci. Tente ajuda ou notícias.',0,333,224)}
        require(row['cliques_xy']==coords and row['glifos']==labels
                and all(row['janelas'][k]==ref[k] for k in ('inicio','sugestao','ajuda','recusa'))
                and all(sum(pics[k].crop(wave).convert('L').histogram()[235:])>5000
                        for k in ('fala-ajuda','fala-dois')), 'Capturas da fala humana divergentes')


def process_samples(modes):
    """Quatro ISOs, cada uma em BIOS e UEFI, com o mesmo EXE e o APK padrão."""
    require(Counter(m['modo'] for m in modes)==Counter(FAULTS.keys()), 'Modos de processo incompletos')
    require(len({m['iso_sha256'] for m in modes})==len(modes), 'ISO de processo repetida')
    samples={ext:set() for ext in ('elf','exe','apk')}
    for batch in modes:
        mode=batch['modo']
        hashes=batch['amostras_sha256']
        require(hashes.keys()==samples.keys() and
                all(re.fullmatch('[0-9a-f]{64}',s) for s in [batch['iso_sha256'],*hashes.values()]),
                f'Hashes inválidos em {mode}')
        for ext,key in hashes.items():
            samples[ext].add(key)
        require(sorted(row['firmware'] for row in batch['testes'])==['BIOS','UEFI'],
                f'Firmwares incompletos em {mode}')
        for row in batch['testes']:
            fw=row['firmware'].lower()
            shots=row['capturas']
            require(row['ensaio']==f'{mode}/{fw}' and row['caso']==f'{fw}-virtio-gpu'
                    and row['resolucao']=='1024x768' and row['duplos_cliques']==3
                    and set(shots)=={'elf','exe','apk','restaurada'}
                    and shots['restaurada']==row['pixels_rgb_sha256']
                    and len(set(shots.values()))==4, f'Ensaio incompleto em {mode}/{fw}')
    require(len(samples['elf'])==4 and len(samples['exe'])==1 and
            samples['apk']=={sha(ROOT/'tests/android/saida.apk')}, 'Módulos de processo divergentes')
    return samples['elf'] | samples['exe']


def check_clicks(path, row, mode):
    """Relaciona cada retorno ao processo iniciado após o segundo clique."""
    trace=(OUT/path).read_text(encoding='utf-8')
    formats=('exe','apk') if path.parts[0]=='janelas' else ('elf','exe','apk')
    chunks=trace.split('PAINEL_FECHADO\n')
    require(len(chunks)-1==row['duplos_cliques']==len(formats)
            and not re.search(r'^(USUARIO|DUPLO) ',chunks[-1],re.M), f'Painéis incompletos em {path}')
    truncated=path.parts[:2]==('disco','truncado')
    launches=[]
    opened=[]
    for ext,chunk in zip(formats,chunks):
        lines=chunk.splitlines()
        clicks=[i for i,s in enumerate(lines) if s.startswith('CLIQUE ')]
        results=[s for s in lines if s.startswith('DUPLO ')]
        users=[s for s in lines if s.startswith('USUARIO ')]
        require(len(results)==1 and len(clicks)>=2 and lines[clicks[-2]]==lines[clicks[-1]]
                and clicks[-1]<lines.index(results[0]),
                f'Duplo clique inválido em {path}')
        result=results[0]
        status=FAULTS[mode] if mode and ext=='elf' else None
        outcome='recusado' if truncated or status else 'retorno'
        if outcome=='recusado':
            require(result.split()[:3]==['DUPLO',ext,'REJEITADO'], f'Rejeição ausente em {path}')
        else:
            match=re.fullmatch(rf'DUPLO {ext} retorno=(-?[0-9]+) texto=.*',result)
            require(match, f'Retorno incorreto em {path}: {result}')
            status=f'PROCESSO saida={match[1]}'
        if ext in ('elf','exe') and not truncated:
            user=re.fullmatch(rf'USUARIO {ext} cpl=3 pid=([1-9][0-9]*)',users[0]) if len(users)==1 else None
            require(user, f'Sem confirmação de CPL 3 para {ext} em {path}')
            events=[s for s in lines if s.startswith(('PROCESSO saida=', 'PROCESSO falha ',
                                                     'PROCESSO tempo esgotado'))]
            require(len(events)==1 and re.fullmatch(rf'{status} pid={user[1]}(?: .*)?',events[0])
                    and clicks[-1]<lines.index(users[0])<lines.index(events[0])<lines.index(result),
                    f'Saída do processo divergente em {path}: {result}')
        else:
            require(not users, f'Processo inesperado para {ext} em {path}')
        if mode:
            launches.append(verify_launch(chunk,mode,ext))
        opened.append((ext,outcome))
    if mode:
        require(launches==row['execucoes'], f'Execuções divergentes em {path}')
    return opened


def main():
    kernel=sha(OUT/'genesis.elf')
    iso=sha(OUT/'seven-genesis.iso')
    raw=sha(OUT/'sistema.raw')
    groups={'':4,'disco':3,'perfis':2,'mesa':5,'janelas':2,'instalacao':8,
            'resolucoes':12,'temas':8,'icones':2,'espacos':2,'relogio':1,'barra':2,'configuracoes':4,
            'repouso':2,'estilo':2,'secoes':2,'audio':2,'audio_perfil':2,'audio_controles':2,
            'processos':8,'utilitarios':2,'rede-local':2,'rede-defesa':2,
            'orbit-movimento-1024x768':2,'orbit-movimento-1280x720':2,
            'orbit-controles-1024x768':2,'orbit-controles-1280x720':2,
            'orbit-downloads':2,'orbit-voz':2,'orbit-ensino':2,'orbit-leitura':2,
            'orbit-menu':2,'orbit-endereco':2,'orbit-instalacao':3,
            'orbit-topo-1024x768':2,'orbit-topo-1280x720':2}
    runs=[]
    hashes=set()
    if (OUT/'orbit-voz-humana'/'resultados.json').is_file():
        groups['orbit-voz-humana']=2
        host=human_host()
        hashes.add((OUT/'orbit-voz-humana'/'host.json').relative_to(OUT))
    for name,count in groups.items():
        result=read(name)
        series=result.get('modos',[result])
        rows=[]
        for case in series:
            if name=='orbit-downloads':
                check_downloads(case)
            elif name=='orbit-voz':
                check_voice(case)
            elif name=='orbit-voz-humana':
                check_human(case,host)
            elif name=='orbit-ensino':
                check_teaching(case)
            elif name=='orbit-leitura':
                check_reading(case)
            elif name=='orbit-menu':
                check_menu(case)
            elif name=='orbit-endereco':
                check_address(case)
            elif name=='orbit-instalacao':
                check_site_install(case)
            elif name.startswith('orbit-topo-'):
                check_top(name.removeprefix('orbit-topo-'),case)
            elif name.startswith('orbit-controles-'):
                check_controls(name.removeprefix('orbit-controles-'),case)
            elif name.startswith('orbit-movimento-'):
                check_motion(name.removeprefix('orbit-movimento-'),case)
            elif 'modos' in result or name=='perfis':
                require(case['kernel_sha256']==kernel, f'Kernel divergente em {name}')
            else:
                require(case['iso_sha256']==iso, f'ISO divergente em {name}')
            rows.extend(case['testes'])
        require(len(rows)==count and all(r['resultado']=='OK' for r in rows),
                f'Bateria incompleta em {name}')
        if name=='icones':
            require(result['atlas_sha256']==sha(ROOT/'assets/icones.bin'), 'Atlas diferente')
            for row in rows:
                require(len(row['icones'])==row['cliques_dock']==row['atalhos_verificados']==16,
                        'Ensaio de ícones incompleto')
        if name in ('rede-local','rede-defesa'):
            web.verify_evidence(name, result)
        if name=='utilitarios':
            require(rows[0]['capturas']==rows[1]['capturas'],'Telas divergentes em utilitários')
            for row in rows:
                proof=OUT/name/row['ensaio']
                log=(proof/'interacao.log').read_text(encoding='utf-8')
                with Image.open(proof/'ajuda.png') as help_page, \
                     Image.open(proof/'pagina-local.png') as page, \
                     Image.open(proof/'local-recuperada.png') as restored:
                    web.verify_page(help_page,'Ajuda',0,180)
                    web.verify_page(page,'Biblioteca',3,216)
                    web.verify_page(restored,'Arquivo da mesa',2,250)
                    require(page.crop(web.AREA)==restored.crop(web.AREA),
                            'A página local mudou ao voltar')
                require(row['capturas']['fim']==row['pixels_rgb_sha256']
                        and len(row['capturas'])>=16
                        and log.count("NAVEGADOR origem=arquivo")==3
                        and "LIXEIRA restaurar=true sucesso=true itens=0" in log
                        and "LIXEIRA restaurar=true sucesso=false itens=1" in log
                        and "LIXEIRA restaurar=false sucesso=true itens=0" in log,
                        'Navegação e recuperação sem comprovação')
        if name=='repouso':
            for row in rows:
                require(row['pit_hz']==250 and 0<row['em_hlt']<=9, 'Temporizador sem evidência de repouso')
                require(row['intervalo_s']>=2 and row['ticks_qemu']>=0,'Intervalo inválido')
                if 'antes' in row:
                    require(row['antes']['firmware']==row['firmware'] and
                            row['antes']['pit_hz'] is None and row['antes']['resultado']=='OK',
                            'Medição anterior inconsistente')
        if name=='instalacao':
            require(result['sistema_sha256']==raw, 'Imagem de sistema diferente')
        if name=='configuracoes':
            panel=OUT/name/'painel-1280x720.iso'
            versions=[case['iso_sha256'] for case in series if case['resolucao']=='1280x720']
            require(versions==[sha(panel)], 'ISO de 1280 × 720 divergente')
            hashes.add(panel.relative_to(OUT))
            for fw in ('bios','uefi'):
                with Image.open(OUT/name/fw/'visao-geral.png') as full, \
                     Image.open(OUT/name/fw/'brilho-75.png') as dim:
                    # O cartão redesenha o número e o botão do controle. Verificar
                    # a posição dele e cada canal RGB do restante da tela.
                    require(full.getpixel((738,510))==(255,)*3 and
                            dim.getpixel((668,510))==(191,)*3 and
                            dim.getpixel((704,510))==(53,61,84), 'Indicador de brilho incorreto')
                    for area in ((0,0,1280,464),(0,464,440,531),
                                 (760,464,1280,531),(0,531,1280,720)):
                        reference=full.crop(area).tobytes().translate(bytes(i*3//4 for i in range(256)))
                        require(dim.crop(area).tobytes()==reference, f'Brilho incoerente em {fw}')
        if name in ('audio', 'audio_perfil', 'audio_controles'):
            require({r['firmware'] for r in rows} == {'BIOS', 'UEFI'}, 'Faltou um firmware no áudio')
            for row in rows:
                folder=OUT/name/row['firmware'].lower()
                sound=folder/'volume.wav'
                require(sha(sound)==row['audio_sha256'], f'WAV divergente em {folder}')
                if name=='audio':
                    pcm=row['pcm']
                    cuts=[44+4*i for i in pcm['limites_quadros'][:-1]]
                    require(inspect_pcm(sound,cuts)==pcm, f'PCM divergente em {folder}')
                    trace=(folder/'interacao.log').read_text(encoding='utf-8')
                    require(trace.count('AUDIO fim\n')==5, 'Fluxo de saída incompleto')
                elif name=='audio_controles':
                    trace=(folder/'interacao.log').read_text(encoding='utf-8')
                    require(signal_peak(sound)==row['pico_pcm'] and trace.count('AUDIO fim\n')==6,
                            'Falha ao conferir os controles de áudio')
                else:
                    require(signal_peak(sound)==row['pico_pcm'], 'Pico de áudio incorreto')
                    with Image.open(folder/'volume-80.png') as screen:
                        part=screen.crop(result['recorte_xyxy']).convert('RGB')
                        require(digest(part.tobytes())==row['barras_sha256']['volume-80'],
                                'Barra de volume divergente')
        if name=='perfis':
            for path,expected in result['amostras_sha256'].items():
                require(sha(ROOT/path)==expected, f'Amostra diferente em {path}')
            for path,expected in result['evidencias_sha256'].items():
                require(sha(OUT/name/path)==expected, f'Prova diferente em {path}')
        runs.extend(rows)
        files=(OUT/name).rglob('*') if name else OUT.glob('*')
        for path in files:
            if path.is_file() and not path.is_symlink() and (path.suffix in ('.png','.log','.wav') or path.name=='resultados.json'):
                hashes.add(path.relative_to(OUT))
        if name in ('orbit-menu','orbit-endereco','orbit-instalacao'):
            # O menu só guarda recortes. O terceiro boot de instalação tem pasta própria.
            required={(OUT/name/'resultados.json').relative_to(OUT)}
            for rec in rows:
                folder=(OUT/name/rec.get('ensaio',rec['firmware'].lower())).relative_to(OUT)
                frames=rec['capturas'] if name=='orbit-instalacao' else rec['janelas']
                required.update(folder/(key+'.png') for key in (*frames,rec['caso']))
                required.update((folder/'interacao.log',folder/(rec['caso']+'.log')))
            require(required<=hashes, f'Provas sem hash em {name}: {required-hashes}')

    unit=(OUT/'testes.log').read_text(encoding='utf-8')
    match=re.search(r'test result: ok\. (\d+) passed; 0 failed; 0 ignored;',unit)
    require(match, 'O relatório de testes do host está incompleto')
    new_samples=process_samples(read('processos')['modos'])
    mouse_logs=set()
    by_type=Counter()
    native=Counter()
    process_types=Counter()
    failures=Counter()
    for name in groups:
        data=read(name)
        for batch in data.get('modos',[data]):
            for rec in batch['testes']:
                subdir=rec.get('perfil') or rec.get('etapa') or rec.get('ensaio') or batch.get('resolucao','')
                if name in ('janelas','icones','barra','espacos','orbit-menu'):
                    subdir=rec['firmware'].lower()
                root=OUT/name/subdir
                if rec['duplos_cliques']:
                    filename='interacao.log' if name=='janelas' else rec['caso']+'-mouse.log'
                    path=(root/filename).relative_to(OUT)
                    require(path not in mouse_logs, f'Registro de cliques repetido em {path}')
                    mouse_logs.add(path)
                    mode=batch['modo'] if name=='processos' else None
                    for ext,outcome in check_clicks(path,rec,mode):
                        by_type[ext,outcome]+=1
                        if ext!='apk' and (outcome=='retorno' or mode):
                            native[ext]+=1
                        if mode:
                            process_types[ext,outcome]+=1
                            if outcome=='recusado':
                                failures[mode]+=1
                to_check={rec['caso']:rec['pixels_rgb_sha256']}
                if name=='icones':
                    for index, test in enumerate(rec['icones']):
                        tag=f"{test['tema']}/{1+index%8}-{test['aplicativo'].lower()}"
                        to_check[tag+'-realce']=test['realce_sha256']
                        to_check[tag+'-janela']=test['janela_sha256']
                        to_check[test['tema']+'/mesa']=test['mesa_sha256']
                        require(test['pixels_opacos_conferidos']>38*38//(5 if test['aplicativo']=='Lixeira' else 2),
                                'Ícone sem cobertura suficiente')
                if name=='relogio':
                    to_check['mesa-0000']=rec['pixels_finais_sha256']
                    for full,bar in [(rec['caso'],'2359'),('mesa-0000','0000')]:
                        with Image.open(root/(full+'.png')) as screen, Image.open(root/('barra-'+bar+'.png')) as crop:
                            require(screen.crop(rec['recorte_xyxy']).tobytes()==crop.tobytes(),
                                    f'Recorte do relógio divergente em {full}')
                for title,expected in rec.get('capturas',{}).items():
                    key=rec['caso']+'-'+title if name=='temas' else title
                    to_check[key]=expected
                for stem,expected in to_check.items():
                    filename=root/(stem+'.png')
                    with Image.open(filename) as pic:
                        require(digest(pic.convert('RGB').tobytes())==expected,
                                f'Pixels divergentes em {filename}')
    inputs=set(read('perfis')['amostras_sha256'].values())
    truncated=set()
    for case in read('disco')['testes']:
        values=case['amostras_sha256'].values()
        if case['perfil']=='truncado':
            truncated.update(values)
        else:
            inputs.update(values)
    require(len(inputs)==12 and len(truncated)==3,'Conjunto de amostras diferente do esperado')
    inputs.update(new_samples)
    require(len(inputs)==17, 'Esperados quatro ELF e um EXE adicionais')
    attempts=sum(run['duplos_cliques'] for run in runs)
    # Os registros completos de instalação também incluem uma cópia dos cliques.
    logs={f for f in hashes if f.name.endswith('-mouse.log') or
          (f.name=='interacao.log' and f.parts[0]=='janelas')}
    require(logs==mouse_logs and sum(by_type.values())==attempts,'A contagem de cliques diverge da serial')
    require(failures=={'invalida':2,'nulo':2,'limite':2}, 'Faltam falhas de processo')
    require(all(by_type[ext,'recusado']-process_types[ext,'recusado']==1 for ext in ('elf','exe','apk')),
            'Os três casos truncados deveriam ser recusados')
    motion=[row for mode in orbit.MODES for row in read('orbit-movimento-'+mode)['testes']]
    controls=[row for mode in orbit.MODES for row in read('orbit-controles-'+mode)['testes']]
    top=[row for mode in orbit.MODES for row in read('orbit-topo-'+mode)['testes']]
    menu=read('orbit-menu')['testes']
    address_rows=read('orbit-endereco')['testes']
    site_rows=read('orbit-instalacao')['testes']
    downloads=read('orbit-downloads')['testes']
    voice=read('orbit-voz')
    report={
        'descricao':'Provas locais de laboratório. Só medem os perfis e as configurações exercitadas.',
        'iso_sha256':iso,'kernel_sha256':kernel,'sistema_sha256':raw,
        'testes_rust':int(match[1]),'inicializacoes':len(runs),
        'firmware':dict(Counter(run['firmware'] for run in runs)),
        'resolucoes':dict(Counter(run['resolucao'] for run in runs)),
        'duplos_cliques':attempts,'resultados':{f'{ext}_{key}':n for (ext,key),n in sorted(by_type.items())},
        'duplos_cpl3':dict(native),
        'processos':{'inicializacoes':groups['processos'],'duplos_cliques':sum(process_types.values()),
                     'falhas':dict(failures),
                     'resultados':{f'{ext}_{key}':n for (ext,key),n in sorted(process_types.items())}},
        'amostras_distintas':len(inputs),'arquivos_truncados':len(truncated),
        'arte_gsi1_sha256':sha(ROOT/'assets/icones.bin'),
        'orbit':{'atlas_sha256':sha(ROOT/'assets/orbit.bin'),
                 'fundo_sha256':sha(ROOT/'assets/orbit.slk'),
                 'inicializacoes':sum(count for name,count in groups.items() if name.startswith('orbit-')),
                 'inicializacoes_de_abas':len(top),
                 'icones_conferidos':sum(len(row['icones']) for row in top),
                 'topo':{'inicializacoes':len(top),'janelas_conferidas':sum(len(r['janelas']) for r in top)},
                 'menu':{'inicializacoes':len(menu),'janelas_conferidas':sum(len(r['janelas']) for r in menu)},
                 'endereco':{'inicializacoes':len(address_rows),
                             'janelas_conferidas':sum(len(r['janelas']) for r in address_rows),
                             'textos_conferidos':sum(len(items) for r in address_rows
                                                    for items in r['glifos'].values())},
                 'instalacao':{'inicializacoes':len(site_rows),
                               'capturas':sum(len(r['capturas']) for r in site_rows),
                               'duplos_cliques_atalho':sum(r['duplos_cliques_atalho'] for r in site_rows),
                               'atalhos_por_boot':[r['atalhos_iniciais'] for r in site_rows],
                               'requisicoes':sum(len(r['requisicoes']) for r in site_rows)},
                 'leitura':{'inicializacoes':groups['orbit-leitura'],'linhas_do_arquivo':len(reading.ROUTES),
                            'linhas_visiveis':reading.VISIBLE},
                 'ensino':{'inicializacoes':groups['orbit-ensino'],
                           'termo_sintetico':read('orbit-ensino')['entrada']['termo'],
                           'destino':read('orbit-ensino')['destino']},
                 'controles':{'inicializacoes':len(controls),
                              'cliques':sum(len(row['cliques']) for row in controls),
                              'estados':sum(len(row['janelas']) for row in controls),
                              'janelas_conferidas':sum(len(row['capturas']) for row in controls)},
                 'downloads':{'inicializacoes':len(downloads),
                              'requisicoes':sum(len(row['requisicoes']) for row in downloads),
                              'copias_sem_servidor':sum(row['servidor_encerrado_antes_da_leitura']
                                                        for row in downloads)},
                 'voz':{'inicializacoes':len(voice['testes']),
                        'termo_sintetico':voice['entrada']['termo'],
                        'entrada_pcm_sha256':voice['entrada']['sha256'],
                        'referencias_sha256':sha(ROOT/'assets/orbit/voz.bin'),
                        'parada_manual_ms':{r['firmware']:r['parada_manual_ms'] for r in voice['testes']},
                        'descartes':sum(3 for r in voice['testes'] if r['cancelamento'])},
                 'movimento':{'inicializacoes':len(motion),
                              'ciclos':sum(len(row['ciclos']) for row in motion),
                              'reducao_conferida':sum(row['movimento_reduzido'] for row in motion)}},
        'lago_rgb_sha256':sha(ROOT/'assets/lake.rgb'),
        'geometria_configuracoes_1280x720':verify_layout(),
        'iso_painel_1280x720_sha256':sha(OUT/'configuracoes'/'painel-1280x720.iso'),
        'audio_pcm':{r['firmware']:{'picos':[t['pico'] for t in r['pcm']['tons']],
                                      'razao_80_40':r['pcm']['razao_80_40'],
                                      'quadros_mudos':r['pcm']['quadros_mudos']}
                     for r in read('audio')['testes']},
        'volume_restaurado':read('audio_perfil')['volume'],
        'inicializacoes_de_referencia':sum(int('antes' in row) for row in runs),
        'repouso_pct_de_um_nucleo':{row['firmware']:row['cpu_qemu_pct'] for row in read('repouso')['testes']},
        'rede_restrita':{'inicializacoes':sum(groups[k] for k in
                                          ('rede-local','rede-defesa','orbit-downloads','orbit-instalacao')),
                         'recusas_tls':len(read('rede-defesa')['testes']),
                         'placa':'rtl8139'},
        'cliques_dock':sum(row.get('cliques_dock',0) for row in runs),
        'atalhos_dock':sum(row.get('atalhos_verificados',0) for row in runs),
        'capturas':sum(p.suffix=='.png' for p in hashes),
    }
    if 'orbit-voz-humana' in groups:
        report['orbit']['voz_humana']={
            'inicializacoes':groups['orbit-voz-humana'],
            'termos_na_vm':[r['termo'] for r in read('orbit-voz-humana')['entrada']['gravacoes']],
            'gravacoes_no_host':len(host),
            'respostas_no_host':dict(Counter(r['resposta'] for r in host)),
            'catalogo_sha256':sha(ROOT/'tests/voz-fontes.json')}
    summary=OUT/'matriz.json'
    summary.write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    hashes.add(summary.relative_to(OUT))
    (OUT/'evidencias.sha256').write_text(''.join(f'{sha(OUT/f)}  {f}\n' for f in sorted(hashes)),
                                       encoding='utf-8')
    print(summary.read_text(encoding='utf-8'))


if __name__=='__main__':
    main()
