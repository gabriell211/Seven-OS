#!/usr/bin/env python3
"""Instala no destino de laboratório e religa sem unidade óptica."""
import json
import tempfile
import time
from pathlib import Path
from check import OUT, CASES, run, require, digest
from console_checks import move, click, send_key, expect, mouse
from desktop_checks import settle, save_keys
from personal_disk import create, SIZE

ISO = OUT / 'seven-genesis.iso'
SYSTEM = OUT / 'sistema.raw'
DEST = OUT / 'instalacao'
PROFILE = slice(1024*512,1031*512)


def install(case, disk, label, dest=DEST):
    folder = dest / label
    folder.mkdir(parents=True,exist_ok=True)
    old = disk.read_bytes()

    def test(send,tty,record,path,png,original):
        x, y = 512,384
        start = record.stat().st_size
        def hit(u,v):
            nonlocal x,y
            move(send,'x',u-x)
            move(send,'y',v-y)
            x,y=u,v
            time.sleep(.12)
            offset = record.stat().st_size
            click(send)
            expect(record,offset,f'CLIQUE {u} {v}')
            return offset

        def shot(name):
            return settle(send,path,folder/(name+'.png'))

        expect(record,0,'MIDIA instalador=true')
        expect(record,0,'INSTALADOR Choose')
        hit(682,510)
        require('INSTALADOR verificando' not in record.read_bytes()[start:].decode(),
                'Sem a confirmação o disco deveria ficar intacto')
        if label=='cancelar':
            marker = hit(352,510)
            expect(record,marker,'INSTALADOR fechado')
            shot('sessao')
        else:
            marker = hit(276,444)
            expect(record,marker,'INSTALADOR Confirm')
            shot('confirmar')
            marker = hit(682,510)
            expect(record,marker,'INSTALADOR verificando')
            limit = time.monotonic()+100
            while time.monotonic()<limit:
                report = record.read_bytes()[marker:].decode()
                if any(k in report for k in ['INSTALADOR recusado','INSTALADOR concluido','PANIC']):
                    break
                time.sleep(.1)
            want='INSTALADOR recusado Destino contem outros dados' if label=='ocupado' else 'INSTALADOR concluido'
            require(want in report,report)
            shot('resultado')
        transcript = record.read_bytes()[start:].decode().replace('\r','')
        require('TERMINAL_READY' not in transcript and 'PANIC' not in transcript,transcript)
        (folder/'interacao.log').write_text(transcript,encoding='utf-8')

    info = run(ISO,case,folder,[],'normal',personal=disk,attached=True,script=test)
    actual = disk.read_bytes()
    if label in ('cancelar','ocupado'):
        require(actual==old,'Cancelamento ou recusa alterou o destino')
    else:
        expected = bytearray(SYSTEM.read_bytes())
        expected[PROFILE] = old[PROFILE]
        require(actual==expected, 'Diferença entre os bytes do disco e a imagem do sistema')
    info.update(etapa=label,antes_sha256=digest(old),depois_sha256=digest(actual))
    return info


def enter(send, record, write):
    from first_run_checks import type_pin, require_locked, wait_pin
    def submit(event):
        offset = record.stat().st_size
        send_key(send, 'ret')
        wait_pin(record, offset, event)
    if write:
        submit('PRIMEIRO etapa=regiao')
        for key in 'seven':
            send_key(send, key)
        submit('PRIMEIRO etapa=pin')
        type_pin(send)
        send_key(send, 'tab')
        type_pin(send)
        submit('PRIMEIRO etapa=acessibilidade')
        submit('PRIMEIRO etapa=aparencia')
        submit('PRIMEIRO etapa=resumo')
        require_locked(record)
        submit('PRIMEIRO salvo')
    else:
        require_locked(record)
        type_pin(send)
        submit('PRIMEIRO desbloqueado')
    expect(record, 0, 'RELOGIO ')


def restart(case,disk,write=False,dest=DEST,*,account=False):
    name=case[0].lower() + ('-sem-cd' if write else '-reabrir')
    folder=dest/name
    folder.mkdir(parents=True,exist_ok=True)
    old=disk.read_bytes()

    def test(send,tty,record,path,png,original):
        expect(record,0,'MIDIA instalador=false')
        start=record.stat().st_size
        if account:
            enter(send,record,write)
            original = settle(send,path,folder/'mesa.png')
        if write:
            expect(record,0,'PERFIL lido bytes=0')
            send_key(send,'f4')
            for key in 'sete':
                send_key(send,key)
            save_keys(send)
            expect(record,start,'PERFIL salvo bytes=141' if account else 'PERFIL salvo bytes=13')
        else:
            expect(record,0,'PERFIL lido bytes=141' if account else 'PERFIL lido bytes=13')
            send_key(send,'f4')
        settle(send,path,folder/'notas.png')
        send_key(send,'esc')
        expect(record,start,'FECHAR Notas')
        if write:
            mouse(send,record,path,png,original.tobytes(),[])
        log=record.read_bytes()[start:].decode().replace('\r','')
        require('INSTALADOR' not in log and 'PANIC' not in log and 'ERRO' not in log,log)
        (folder/'interacao.log').write_text(log,encoding='utf-8')

    profile = ('first-run' if write else 'restored') if account else 'normal'
    info=run(None,case,folder,[],profile,personal=disk,attached=True,script=test)
    actual=disk.read_bytes()
    require(old[:PROFILE.start]==actual[:PROFILE.start] and old[PROFILE.stop:]==actual[PROFILE.stop:],
            'Abertura de Notas alterou o sistema')
    if write and account:
        import hashlib
        from first_run_checks import PIN, ITERATIONS
        body = actual[1029*512:1029*512+141]
        require(body[:8] == b'S7PREF03' and body[136:] == b'\0sete'
                and body[104:136] == hashlib.pbkdf2_hmac('sha256', PIN.encode(), body[88:104], ITERATIONS),
                'Nota ou PIN ausente no perfil legado')
    elif write:
        require(actual[1026*512:1026*512+13]==b'GNS-UI01\x04sete','Dados pessoais divergentes')
    else:
        require(actual==old,'Leitura gravou dados')
        earlier=dest/(case[0].lower()+'-sem-cd')/'notas.png'
        require((folder/'notas.png').read_bytes()==earlier.read_bytes(),'A nota mudou após reiniciar')
    info.update(etapa=name,antes_sha256=digest(old),depois_sha256=digest(actual),
                duplos_cliques=3 if write else 0)
    return info


def main():
    tests=[]
    with tempfile.TemporaryDirectory(prefix='genesis-setup-') as temp:
        for case in CASES[:2]:
            disk=Path(temp)/(case[0]+'.raw')
            create(disk,install=True)
            if case[0]=='BIOS':
                tests.append(install(case,disk,'cancelar'))
            tests.append(install(case,disk,case[0].lower()))
            tests.append(restart(case,disk,True))
            tests.append(restart(case,disk))
        bad=Path(temp)/'ocupado.raw'
        create(bad,install=True)
        with bad.open('r+b') as f:
            f.seek(SIZE-4)
            f.write(b'TEST')
        tests.append(install(CASES[0],bad,'ocupado'))
    result=dict(iso_sha256=digest(ISO.read_bytes()),sistema_sha256=digest(SYSTEM.read_bytes()),testes=tests)
    (DEST/'resultados.json').write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    print('Instalação gráfica BIOS e UEFI, dois boots por disco sem CD, cancelamento e recusa validados.')


if __name__=='__main__':
    main()
