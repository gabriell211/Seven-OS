"""Exercita o teclado PS/2 e a porta serial da VM em funcionamento."""
import time
import socket
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from PIL import Image, ImageChops

COMMANDS = set("""help uname free lspci apps run history clear exit
pwd cd ls mkdir rmdir touch cat cp mv rm set-content add-content test-path source
set-variable get-variable remove-variable echo printf expr seq basename dirname
sort uniq head tail grep cut tr rev measure-object join-string group-object""".split())

def expect(record, offset, marker):
    # Uma animação de 2,8 s no relógio da VM pode levar mais tempo sob TCG concorrente.
    timeout = time.monotonic() + (20 if marker.startswith("PARTICULAS fim") else 6)
    while True:
        section = record.read_bytes()[offset:].decode(errors="replace").replace('\r','')
        if marker in section:
            return section
        if time.monotonic() >= timeout or 'PANIC' in section:
            raise RuntimeError(f'Sem {marker!r}. Dados recentes {record.read_bytes()[-350:]!r}')
        time.sleep(.025)

@contextmanager
def record_uart(path):
    """Registra somente bytes recebidos pelo host, inclusive durante o boot."""
    # O logfile do chardev pode incluir tentativas de escrita repetidas quando
    # o socket enche. Um único leitor preserva o fluxo real, sem corrigir texto.
    tty, peer = socket.socketpair()
    with tty, peer, path.open("xb") as output, ThreadPoolExecutor(max_workers=1) as pool:
        peer.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, 1024 * 1024)

        def receive():
            while chunk := tty.recv(65536):
                output.write(chunk)
                output.flush()

        recording = pool.submit(receive)
        try:
            yield tty, peer
        finally:
            # O contexto da VM termina primeiro. Esperar o EOF conserva a
            # resposta final e propaga qualquer erro real de leitura ou escrita.
            peer.close()
            recording.result()


def send_key(send, code, *chord):
    send("send-key", keys=[{"type":"qcode","data":k} for k in (code, *chord)], **{"hold-time":35})
    # O QEMU libera as teclas pelo relógio da VM. Reservar mais tempo para
    # soltar modificadores antes da próxima tecla com várias VMs em TCG.
    time.sleep(.17 if chord else .12)

def event(send, kind, **kw):
    send("input-send-event", events=[{"type":kind, "data":kw}])

def click(send):
    event(send, "btn",button="left",down=True)
    time.sleep(.08)
    event(send, "btn",button="left",down=False)
    time.sleep(.085)

def move(send, axis, distance):
    while distance:
        # Dois deslocamentos agrupados ainda cabem no intervalo de -127 a 127.
        chunk = max(-63,min(63,distance))
        event(send, "rel",axis=axis,value=chunk)
        distance -= chunk
        time.sleep(.07 if distance else .10)

def snapshot(send, screenshot):
    send('screendump',filename=str(screenshot))
    with Image.open(screenshot) as pic:
        return pic.convert("RGB")

def changed(frame, original):
    base = Image.frombytes("RGB",frame.size,original)
    return frame.width*frame.height - ImageChops.difference(frame,base).convert("L").histogram()[0]

def exercise(send, tty, record, screenshot, dest, original, resolution=(1024,768)):
    begin = record.stat().st_size
    send_key(send,"ret")
    expect(record,begin,"TERMINAL_READY\n")
    keyboard = record.stat().st_size
    for code in ["h","e","l","o","backspace","p","ret"]:
        send_key(send,code)
    report = expect(record,keyboard,"TERMINAL_DONE\n")
    if "seven > help\nSeven Genesis / Comandos" not in report:
        raise RuntimeError(report)
    # No ABNT2 de fábrica AltGr+Q é barra e a tecla física slash é ponto e vírgula.
    keyboard = record.stat().st_size
    for code in (*"echo", "spc"):
        send_key(send, code)
    send_key(send, "alt_r", "q")
    send_key(send, "slash")
    send_key(send, "ret")
    expect(record, keyboard, "seven > echo /;\n/;\nTERMINAL_DONE\n")
    def acao(prefix, result):
        # Apagar o ã composto e redigitá-lo testa edição e gravação em UTF-8.
        offset = record.stat().st_size
        for key in (*prefix, 'spc', 'a', 'semicolon', 'apostrophe', 'a', 'backspace',
                    'apostrophe', 'a', 'o', 'ret'):
            send_key(send, key)
        expect(record, offset, result + "TERMINAL_DONE\n")
    def run(cmd,*expected):
        offset = record.stat().st_size
        tty.sendall((cmd+'\n').encode())
        log = expect(record,offset,"TERMINAL_DONE\n")
        parts = log.strip().splitlines()
        if not parts or parts[0] != "seven > "+cmd:
            raise RuntimeError(log)
        if any(not any(msg in line for line in parts[1:-1]) for msg in expected):
            raise RuntimeError(f'Esperava {expected!r} em {log!r}')
        if any(marker in log for marker in ("Comando inválido","ERRO","PANIC","cancelado.")):
            raise RuntimeError(log)
    acao((*"set", "minus", *"content", "spc", "a"), "seven > set-content a ação\n")
    run("cat a", "ação")
    run("cat a | cut 2 3 | rev", "ãç")
    for cmd, expected in [
        ("uname","Seven Genesis 0.1.0"),("free","livres"),("lspci",None),
        ("apps","apk / "),("mkdir docs",None),("cd docs",None),("pwd","/docs"),
        ("touch a",None),("set-content a beta",None),("add-content a alfa",None),
        ("cat a | sort | head 1","alfa"),("cat a | tail 1 | rev","afla"),
        ("ls | grep a","a"),("cp a b",None),("mv b c",None),("rm c",None),
        ("test-path c","Falso"),("test-path a","Verdadeiro"),("rm a",None),
        ("cd /",None),("rmdir docs",None),("test-path docs","Falso"),
        ("printf abc\\nabc | uniq | cut 2 3 | tr c X","bX"),
        ("printf a\\na | group-object","2 a"),("seq 1 3 | join-string +","1+2+3"),
        ("echo sete | measure-object","Linhas 1 | Palavras 1"),
        ("set-variable x 7",None),("get-variable x","7"),("expr $x * 6","42"),
        ("remove-variable x",None),("echo $x","Variável ausente"),
        ("set-content teste echo bom",None),("add-content teste expr 3 + 2",None),
        ("source teste","5"),("history","source teste"),("basename /a/b","b"),
        ("dirname /a/b","/a"),("clear",None),("uname","Seven Genesis 0.1.0"),
    ]:
        run(cmd,*([expected] if expected is not None else []))
    for name in ("elf","exe","apk"):
        run('run '+name,"Ola do "+name.upper(),"Retorno 42")
    acao("echo", "seven > echo ação\nação\n")
    time.sleep(.25)
    raw = snapshot(send,screenshot)
    if raw.size != resolution or changed(raw,original) < raw.width*raw.height//10:
        raise RuntimeError(f'Terminal ausente ou tamanho inesperado {raw.size}')
    raw.save(dest.with_suffix(".png"))
    run("mkdir docs")
    run("exit")
    # O ícone da Lixeira só volta ao estado inicial após recuperar os dois itens.
    offset = record.stat().st_size
    for code, marker in [
        ("f10", "JANELA Lixeira"),
        ("ret", "LIXEIRA restaurar=true sucesso=true itens=1"),
        ("ret", "LIXEIRA restaurar=true sucesso=true itens=0"),
        ("esc", "FECHAR Lixeira"),
    ]:
        send_key(send,code)
        expect(record,offset,marker)
        offset=record.stat().st_size
    until = time.monotonic()+5
    while True:
        time.sleep(.18)
        pic = snapshot(send, screenshot)
        if pic.size == resolution and pic.tobytes() == original:
            break
        if time.monotonic()>until:
            raise RuntimeError("O comando exit não restaurou a tela")
    transcript = record.read_bytes()[begin:].decode().replace("\r","")
    dest.with_suffix(".log").write_text(transcript, encoding="utf-8")
    used=set()
    for line in transcript.splitlines():
        if line.startswith("seven > "):
            for step in line[8:].split("|"):
                used.add(step.strip().split()[0].lower())
    if used != COMMANDS:
        raise RuntimeError(f'Cobertura divergente {used ^ COMMANDS}')
    return transcript.count("TERMINAL_DONE")


def mouse(send, record, screenshot, dest, original, expected, resolution=(1024,768)):
    """Movimento relativo PS/2 do QEMU, sem atalhos para despachar os programas."""
    w,h = resolution
    spacing = min(128, (h - 146) // 3)
    target_x = w - 84
    center_y = (h - 45) // 2
    offset=record.stat().st_size
    checks = expected or [f'DUPLO {name} retorno=42 texto=Ola do {name.upper()}'
                           for name in ('elf','exe','apk')]
    if len(checks)!=3:
        raise RuntimeError("Forneça uma asserção por formato")
    if b"arquivo=MENSAGEM.APK" in record.read_bytes():
        for page in (2,1):
            marker = record.stat().st_size
            send_key(send,"spc")
            expect(record, marker, f"PAGINA {page}/2")
            time.sleep(.35)
            send("screendump", filename=str(screenshot))
            with Image.open(screenshot) as pic:
                raw=pic.convert("RGB")
                if (raw.tobytes() == original) != (page == 1):
                    raise RuntimeError("Troca de página não corresponde aos arquivos")
                if page == 2:
                    raw.save(dest.with_stem(dest.stem+"-pagina2").with_suffix(".png"))
    move(send,"x",target_x-w//2)
    for idx,name in enumerate(('elf','exe','apk')):
        move(send,"y",spacing if idx else center_y-h//2-spacing)
        time.sleep(.2)
        mark=record.stat().st_size
        click(send)
        first=expect(record,mark,f"CLIQUE {target_x} {center_y + (idx-1)*spacing}")
        if "DUPLO " in first:
            raise RuntimeError("Programa abriu com um único clique")
        click(send)
        expect(record,mark,checks[idx])
        time.sleep(.37)
        send('screendump',filename=str(screenshot))
        with Image.open(screenshot) as pic:
            frame = pic.convert('RGB')
            # O painel precisa alterar uma área grande além do ponteiro.
            if frame.size != resolution or changed(frame,original) < w*h//70:
                raise RuntimeError("Sem painel de saída")
            frame.save(dest.with_stem(dest.stem+'-'+name).with_suffix(".png"))
        mark=record.stat().st_size
        send_key(send,"esc")
        expect(record,mark,"PAINEL_FECHADO")
        time.sleep(.25)
    log=record.read_bytes()[offset:].decode().replace("\r","")
    if log.count("CLIQUE ")!=6 or log.count("DUPLO ")!=3 or "PANIC" in log:
        raise RuntimeError(log)
    dest.with_stem(dest.stem+"-mouse").with_suffix(".log").write_text(log,encoding="utf-8")
