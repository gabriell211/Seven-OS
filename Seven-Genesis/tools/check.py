#!/usr/bin/env python3
"""Inicializa a ISO em VMs descartáveis e confere a serial e os pixels pelo QMP."""
import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import stat
import subprocess
import tempfile
import time
from console_checks import changed, exercise, mouse, record_uart, snapshot, COMMANDS

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / os.environ.get('GENESIS_OUT','out')
SIZES = ('800x600','1024x768','1280x720','1280x800','1366x768')
QEMU = os.environ.get("QEMU", "qemu-system-x86_64")
CASES = [
    # firmware, chipset, vídeo, placa de teste, RAM em MiB
    ("BIOS", "pc",  "virtio-vga", True, 128),
    ("UEFI", "q35", "virtio-vga", True, 256),
    ("BIOS", "pc",  "VGA", False, 64),
    ("UEFI", "q35", "VGA", True, 192),
]

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def setup_fd(disk, *, blank=False):
    """A VM recebe apenas o descritor de uma cópia anônima já preparada."""
    from personal_disk import GPT_SIZE, gpt_marker
    require(hasattr(disk, 'fileno'), 'Use TemporaryFile, sem caminho de arquivo ou dispositivo')
    fd = disk.fileno()
    info = os.fstat(fd)
    require(stat.S_ISREG(info.st_mode) and info.st_uid == os.getuid() and info.st_nlink == 0
            and info.st_size == GPT_SIZE and disk.readable() and disk.writable(),
            'A GPT gravável exige um temporário anônimo de 500 MiB')
    require(os.pread(fd, 512, 1024*512) == gpt_marker(1024), 'Marcador da instalação ausente')
    if blank:
        require(os.pread(fd, 512, 0) == gpt_marker(0), 'Disco sem marcador de destino')
    else:
        require(os.pread(fd, 8, 512) == b'EFI PART', 'A cópia não contém GPT')
    return fd


def setup_pair(first, second, handles):
    """Manter abertos os dois arquivos verificados até o encerramento do QEMU."""
    from personal_disk import GPT_SIZE, gpt_marker
    fds = []
    for target in (Path(first), Path(second)):
        entry = target.lstat()
        require(stat.S_ISREG(entry.st_mode) and entry.st_uid == os.getuid()
                and entry.st_nlink == 1 and entry.st_size == GPT_SIZE,
                'Cada destino precisa ser um arquivo de teste independente de 500 MiB')
        fd = handles.enter_context(target.open('r+b', buffering=0)).fileno()
        require(os.path.samestat(entry, os.fstat(fd))
                and all(os.pread(fd, 512, n*512) == gpt_marker(n) for n in (0, 1024)),
                'Destino trocado ou sem os dois marcadores GPT de teste')
        fds.append(fd)
    require(not os.path.samestat(*map(os.fstat, fds)), 'Os dois discos apontam para o mesmo arquivo')
    return tuple(fds)


def firmware(tmp):
    defaults = Path('/usr/share/OVMF')
    code = Path(os.environ.get('OVMF_CODE', defaults / 'OVMF_CODE_4M.fd'))
    nv = Path(os.environ.get('OVMF_VARS', defaults / 'OVMF_VARS_4M.fd'))
    state = tmp / "vars.fd"
    shutil.copyfile(nv, state)
    return ['-drive', f'if=pflash,unit=0,format=raw,readonly=on,file={code}',
            '-drive', f'if=pflash,unit=1,format=raw,file={state}']

def receive(conn):
    raw = conn.readline()
    require(raw, "QMP desconectou")
    return json.loads(raw)

def command(sock, conn, op, **args):
    sock.sendall(json.dumps({'execute':op,'arguments':args}).encode()+b'\n')
    while True:
        obj = receive(conn)
        require('error' not in obj, f"Erro em {op} {obj}")
        if 'return' in obj:
            return obj['return']

def wait_opening(send, path, png, serial, resolution, sample):
    """Não confundir dois quadros iguais do cubo com o menu pronto."""
    deadline = time.monotonic() + 18
    frames = []
    previous = None
    while True:
        log = serial.read_bytes().decode(errors='replace').replace('\r', '')
        require('PANIC' not in log and time.monotonic() < deadline,
                f'Abertura do instalador interrompida {log[-500:]}')
        if 'INSTALADOR abertura=pronta\n' in log:
            break
        if sample and len(frames) < 32:
            frame = snapshot(send, path)
            require(frame.size == resolution, 'Resolução inesperada durante a abertura')
            pixels = frame.tobytes()
            if previous != pixels:
                frames.append(frame)
                previous = pixels
        time.sleep(.065)
    require(log.count('INSTALADOR abertura=inicio\n') == 1
            and log.index('INSTALADOR abertura=inicio\n') < log.index('INSTALADOR abertura=pronta\n'),
            f'Sequência de abertura ausente {log[-500:]}')
    png.with_suffix('.log').write_text(log[log.index('Seven Genesis\n'):], encoding='utf-8')
    if sample:
        # Só salvar depois de observar a animação. A compressão do PNG
        # durante a amostragem perderia os quadros de aproximação.
        require(len(frames) >= 3, f'Apenas {len(frames)} quadros na abertura')
        pick = (0, len(frames) // 3, (len(frames) * 2) // 3)
        # Um ponteiro ou foco piscando não basta para provar a transição.
        w, h = resolution
        middle = (w//4, h//8, w*3//4, h*3//4)
        first = frames[0].crop(middle).tobytes()
        require(changed(frames[pick[-1]].crop(middle), first) > w*h//100,
                'Faltou o movimento da marca na região central')
        for i, number in enumerate(pick, start=1):
            frames[number].save(png.with_stem(f'{png.stem}-abertura-{i}'))


def capture(path, sock, png, tty, serial, extra, resolution, gui, script, *, installer=False,
            sample_opening=False):
    with sock, sock.makefile('rb') as conn:
        require('QMP' in receive(conn), 'Saudação QMP inválida')
        command(sock, conn, "qmp_capabilities")
        def send(op, **kwargs):
            return command(sock,conn,op,**kwargs)
        if installer:
            wait_opening(send, path, png, serial, resolution, sample_opening)
        # O log da CPU pode preceder o desenho. Aguardar duas capturas
        # estáveis da área de trabalho sem depender da paleta do tema.
        deadline = time.monotonic() + 5
        previous = None
        while True:
            frame = snapshot(send,path)
            pixels = frame.tobytes()
            if frame.size == resolution and frame.getcolors(128) is None and pixels == previous:
                break
            previous = pixels
            require(time.monotonic() < deadline, f"Tela inesperada {frame.size}, esperada {resolution}")
            time.sleep(.15)
        frame.save(png)
        count = 0
        if gui:
            gui(send,tty,serial,path,png,frame)
        if script:
            script(send,tty,serial,path,png,frame)
        else:
            if not extra:
                count = exercise(send,tty,serial,path,png.with_stem(png.stem+'-terminal'),pixels,resolution)
            mouse(send,serial,path,png,pixels,extra,resolution)
        command(sock, conn, 'quit')
        return digest(pixels), count

NICS = {
    "rtl8139": ("10ec:8139", "rtl8139"),
    "e1000": ("8086:100e", "e1000"),
    "e1000-82544gc": ("8086:100c", "e1000"),
    "e1000-82545em": ("8086:100f", "e1000"),
    "e1000e": ("8086:10d3", "e1000"),
    "virtio-net-pci": ("1af4:1000", "virtio-net"),
    "virtio-net-pci-non-transitional": ("1af4:1041", "virtio-net"),
}


def run(iso, case, output, extra, profile, disk=None, *, resolution=(1024,768), gui=None, script=None,
        personal=None, attached=False, rtc="2026-12-30T10:07:00", audio=None, network=None, nic="rtl8139", usb=None, printer=False,
        synthetic_alsa=None, disk_kind='fat16', zfs_files=3, sample_opening=False, second_target=None):
    """gui é executado antes da bateria interativa. script a substitui."""
    width,height = resolution
    installer = profile == 'setup' and width >= 640 and height >= 480
    require(installer or not sample_opening, 'A animação exige a mídia de instalação')
    dual = second_target is not None
    dual_boot = disk_kind == 'zfs-pair'
    clones = dual_boot and profile == 'clones'
    if dual_boot:
        require(dual and profile in ('first-run', 'clones') and iso is None and personal is not None
                and attached and disk is None and network is None and script is not None,
                'O reinício duplo exige dois temporários anônimos, sem ISO nem rede')
    elif dual:
        require(installer and iso is not None and personal is not None and attached
                and disk is None and network is None,
                'Dois destinos exigem somente a ISO de instalação, dois discos de teste e nenhuma rede')
    mode = f"{width}x{height}"
    writable = disk_kind == 'zfs-setup'
    anonymous = writable or disk_kind == 'zfs-setup-ro'
    via_virtio = anonymous or (disk_kind == 'zfs-virtio' and disk is not None)
    extra_fds = ()
    if anonymous:
        require(iso is None and personal is None and not attached and network is None,
                'O primeiro acesso exige apenas a GPT anônima e nenhuma rede')
        extra_fds = (setup_fd(disk),)
    fw, machine, gpu, edu, ram = case
    driver = {'VGA': 'framebuffer', 'ati-vga,model=rv100': 'rv100'}.get(gpu, 'virtio-gpu')
    name = f'{fw.lower()}-{driver}'
    print('Iniciando',name,mode,flush=True)
    with tempfile.TemporaryDirectory(prefix="genesis-") as t, ExitStack() as handles:
        tmp = Path(t)
        serial = tmp / 'serial'
        monitor = tmp / 'qmp'
        args = [QEMU, '-machine', machine, '-accel','tcg','-cpu','qemu64','-m',str(ram),
                '-smp','1','-display','none','-no-reboot','-nic','none','-vga','none',
                '-device',gpu,'-rtc',f'base={rtc},clock=vm',
                '-qmp',f'unix:{monitor},server=on,wait=off']
        if profile == 'setup':
            # Preservar QMP após desligamento pelo convidado para consultar
            # o estado da máquina antes de encerrar o processo do QEMU.
            args.append('-no-shutdown')
        if writable and profile == 'first-run':
            # O assistente precisa de entropia para criar o sal da conta local.
            # Reinícios usam a CPU básica para exercitar a leitura sem RDRAND.
            args[args.index('-cpu') + 1] = 'qemu64,+rdrand,vendor=GenuineIntel'
        if network is not None:
            args[args.index("-cpu")+1] = "qemu64,+rdrand,vendor=GenuineIntel"
            off = args.index("-nic")
            del args[off:off+2]
            pci_id, module = NICS[nic]
            args.extend(["-netdev", network, "-device", f"{nic},netdev=eth0"])
        if printer:
            args.extend(["-parallel", "file:" + str(tmp / "job.pcl")])
        if usb:
            require(usb in ("piix3", "piix4"), "Controlador USB inválido")
            args.extend(["-device", f"{usb}-usb-uhci,id=u", "-device", "usb-kbd,bus=u.0,port=1",
                         "-device", "usb-mouse,bus=u.0,port=2"])
        if iso is None:
            require((personal and attached) or via_virtio or (disk and disk_kind == 'zfs'), "Inicialização sem CD exige o disco de testes")
            # bootindex mantém a ordem PCI e torna o Disco 1 o único candidato.
            args.extend(['-boot', 'strict=on' if dual_boot else 'order=c'])
        else:
            args.extend(['-cdrom',str(iso),'-boot','order=d'])
        if via_virtio:
            source = f'/proc/self/fd/{extra_fds[0]}' if anonymous else disk
            ro = 'off' if writable else 'on'
            args.extend(['-drive', f'file={source},format=raw,if=none,id=seven,readonly={ro}',
                         '-device', 'virtio-blk-pci,disable-legacy=on,drive=seven'])
        elif disk:
            args.extend(['-drive', f'file={disk},if=ide,index=0,media=disk,format=raw,snapshot=on'])
        if dual:
            if dual_boot:
                extra_fds = (setup_fd(personal, blank=not clones), setup_fd(second_target))
                require(not os.path.samestat(*map(os.fstat, extra_fds)), 'Cópias repetidas')
            else:
                extra_fds = setup_pair(personal, second_target, handles)
            for i, (device, fd) in enumerate(zip(('personal', 'destino2'), extra_fds)):
                order = ',bootindex=1' if dual_boot and i == 1 else ''
                args.extend(['-drive', f'file=/proc/self/fd/{fd},format=raw,if=none,id={device}',
                             '-device', f'virtio-blk-pci,disable-legacy=on,id=disco{i},drive={device}{order}'])
        elif personal:
            args.extend(['-drive',f'file={personal},format=raw,if=none,id=personal',
                         '-device','virtio-blk-pci,disable-legacy=on,drive=personal'])
        if edu:
            args.extend(['-device','edu'])
        environment = None
        has_audio = audio is not None or synthetic_alsa is not None
        if synthetic_alsa is not None:
            require(audio is None and network is None, "O ensaio de voz requer uma VM isolada")
            environment = dict(os.environ, ALSA_CONFIG_PATH=str(synthetic_alsa.resolve(strict=True)))
            args.extend(['-audiodev', 'alsa,id=som,timer-period=10000,in.dev=ensaio,in.try-poll=off,'
                         'in.frequency=48000,in.channels=2,in.format=s16,in.buffer-length=10000,'
                         'in.period-length=5000,out.dev=descarte,out.try-poll=off',
                         '-device', 'AC97,audiodev=som'])
        elif audio is not None:
            wav = str(audio.resolve()).replace(',', ',,')
            args.extend(['-audiodev', f'wav,id=som,path={wav},out.frequency=48000,out.channels=2,out.format=s16',
                         '-device', 'AC97,audiodev=som'])
        if fw == 'UEFI':
            args.extend(firmware(tmp))
        # A conexão da UART já existe quando o firmware emite o primeiro byte.
        with record_uart(serial) as (tty, peer), subprocess.Popen(
            [*args, '-chardev', f'socket,id=tty,fd={peer.fileno()}', '-serial', 'chardev:tty'],
            pass_fds=(peer.fileno(), *extra_fds), stdin=subprocess.DEVNULL, env=environment,
        ) as vm:
            peer.close()
            try:
                deadline = time.monotonic()+40
                while True:
                    data = serial.read_bytes() if serial.exists() else b''
                    if b'GENESIS_READY\r\n' in data:
                        break
                    require(vm.poll() is None and time.monotonic()<deadline and b'PANIC ' not in data,
                            f'Falha no boot de {name} {data[-800:]!r}')
                    time.sleep(.08)
                start = data.find(b'Seven Genesis\r\n')
                require(start>=0, "Sem início da serial")
                log = data[start:].decode().replace('\r\n','\n')
                (output / f'{name}.log').write_text(log, encoding='utf-8')
                inicio = 'INSTALADOR Menu' if profile == 'setup' else f'RELOGIO {rtc[11:16]}'
                if clones:
                    inicio = 'INSTALADOR origem ambigua'
                elif anonymous or dual_boot or profile in ('first-run', 'restored'):
                    inicio = 'PRIMEIRO etapa=boas-vindas' if profile == 'first-run' else 'PRIMEIRO restaurado '
                if profile == 'blocked':
                    inicio = 'PRIMEIRO preferencias invalidas, entrada bloqueada'
                devices = sum((edu, driver != 'framebuffer', attached, dual and not clones, via_virtio,
                               has_audio, network is not None, bool(usb)))
                tests = [inicio, f'BOOT x86_64 {fw}', 'MEM pool=', f'VIDEO {driver} {mode}',
                         f'vinculadas={devices}\n']
                if profile in ('restored', 'blocked'):
                    require(inicio in log and 'PRIMEIRO etapa=desbloqueio' in log
                            and log.index(inicio) < log.index('PRIMEIRO etapa=desbloqueio')
                            and not any(s in log for s in ('RELOGIO ', 'PRIMEIRO desbloqueado',
                                                          'JANELA ', 'DUPLO ', 'TERMINAL_')),
                            'O perfil deve ser restaurado e bloqueado antes da sessão')
                if network is not None:
                    tests += [f"{pci_id} {module}", f"PROBE {module} OK"]
                if usb:
                    tests += ["PROBE uhci OK", "teclado=true mouse=true"]
                if has_audio:
                    tests += ['8086:2415 ac97', 'PROBE ac97 OK']
                if attached or via_virtio:
                    tests += ['PROBE virtio-blk OK']
                if dual:
                    require(log.count('PROBE virtio-blk OK\n') == (1 if clones else 2),
                            f'Vínculos VirtIO inesperados {log}')
                if edu:
                    tests += ['1234:11e8 edu', 'EDU 12345678 -> edcba987',
                              'EDU a55a00ff -> 5aa5ff00', 'PROBE edu OK','KPI seven_edu OK 37525553 -> c8adaaac']
                if driver == 'rv100':
                    tests += ['1002:5159 rv100', 'PROBE rv100 OK']
                if driver == 'virtio-gpu':
                    tests += ['1af4:1050 virtio-gpu', 'PROBE virtio-gpu OK']
                if via_virtio or dual_boot or (disk and disk_kind == 'zfs'):
                    tests.append('DISCO VirtIO setores=1024000 base_somente_leitura=true'
                                 if via_virtio or dual_boot else 'DISCO IDE setores=1024000')
                    if profile != 'setup':
                        status = 'false' if clones else 'true'
                        tests += ['GPT Seven A inicio=235520 setores=262144',
                                  'ZFS txg=', f'ZFS Seven/Aplicativos total={zfs_files} ',
                                  f'INICIO disco=true sistema=true instalado={status} laboratorio=false']
                elif disk:
                    tests.extend(['DISCO IDE setores=32768','FAT16 0 bytes=', 'FAT16 1 bytes=', 'FAT16 2 bytes='])
                if profile == 'normal':
                    tests += [f'MODULO {label} bytes=' for label in ('Linux', 'Windows','SevenDroid')]
                    require('DUPLO ' not in log, log)
                    require('REJEITADO' not in log, log)
                for marker in tests + ['MOUSE ps2=true']:
                    require(marker in log, f'Faltou {marker!r} em {log}')
                errors = [line for line in log.splitlines() if 'ERRO' in line]
                if clones:
                    require(errors == ['PROBE virtio-blk ERRO segundo disco GPT'], log)
                elif personal and not attached:
                    require(len(errors) == 1 and errors[0].startswith('PROBE virtio-blk ERRO '), log)
                else:
                    require(not errors,log)
                require('PANIC' not in log,log)
                require(('PROBE edu' in log) == edu and ('PROBE virtio-gpu' in log) == (driver=='virtio-gpu'),log)
                tail = r'(?:INSTALADOR abertura=(?:inicio|pronta)\n)*' if installer else r'(?:REDE ipv4=(?:ativo|inativo)\n)*'
                require(log.count('VIDEO ') == 1 and re.search(r'GENESIS_READY\n'+tail+'$',log),log)
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.settimeout(8)
                    sock.connect(str(monitor))
                    sha,count = capture(tmp / 'frame.ppm',sock,output / f'{name}.png',tty,serial,
                                        extra,resolution,gui,script,installer=installer,
                                        sample_opening=sample_opening)
                vm.wait(timeout=4)
                if printer:
                    (output / "impressao.pcl").write_bytes((tmp / "job.pcl").read_bytes())
                require(vm.returncode == 0, "QEMU falhou ao encerrar")
            finally:
                if vm.poll() is None:
                    vm.terminate()
                    try:
                        vm.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        vm.kill()
    return dict(caso=name,firmware=fw,chipset=machine,memoria_mib=ram,gpu=gpu,edu=edu,
                video=driver,resolucao=mode,comandos_distintos=len(COMMANDS) if count else 0,linhas_terminal=count,duplos_cliques=0 if script else 3,pixels_rgb_sha256=sha,resultado='OK')

def compare(results):
    for driver in {case['video'] for case in results}:
        group = [case for case in results if case['video']==driver]
        require({case['firmware'] for case in group} == {'BIOS','UEFI'},
                f'Faltam provas de firmware para {driver}')
        require(len({case['pixels_rgb_sha256'] for case in group}) == 1,
                f'Pixels divergentes entre BIOS e UEFI, {driver}')

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--resolution',choices=SIZES,default=os.environ.get('GENESIS_RESOLUTION','1024x768'))
    p.add_argument('--iso',type=Path,default=OUT / 'seven-genesis.iso')
    p.add_argument('--out',type=Path,default=OUT)
    p.add_argument('--prova-alternativa',action='append',default=[],metavar='TEXTO',
                   help='testar só BIOS com módulos alternativos e exigir TEXTO na serial')
    a = p.parse_args()
    a.out.mkdir(parents=True,exist_ok=True)
    alt = a.prova_alternativa
    cases = CASES[:1] if alt else CASES
    resolution = tuple(map(int,a.resolution.split('x')))
    results = [run(a.iso.resolve(),c,a.out,alt,'extra' if alt else 'normal',
                   resolution=resolution) for c in cases]
    if not alt:
        compare(results)
    info = dict(qemu=subprocess.check_output([QEMU,'--version'],text=True).splitlines()[0],
                cpu="qemu64",vcpus=1,acelerador="TCG",rede=False,iso_sha256=digest(a.iso.read_bytes()),
                testes=results)
    (a.out/'resultados.json').write_text(json.dumps(info,ensure_ascii=False,indent=2)+'\n')
    print(len(cases), 'inicializações validadas')

if __name__ == '__main__':
    main()
