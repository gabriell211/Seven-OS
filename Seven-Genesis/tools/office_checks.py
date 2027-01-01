"""Ensaio local. Filas descartáveis e respostas IPP/eSCL de teste, sem hardware real."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from threading import Thread
from xml.etree import ElementTree
import json
import subprocess
import time

from PIL import Image, ImageDraw
from check import CASES, OUT, compare, digest, require, run
from console_checks import send_key, expect, move, click
from desktop_checks import settle
from network_checks import wait_network, verify_text

IP = "10.0.2.90"
NOTE = "ação"
IMAGE = Image.new("L", (600, 825), 255)
pen = ImageDraw.Draw(IMAGE)
pen.rectangle((48, 60, 552, 260), fill=32)
pen.ellipse((105, 97, 230, 222), fill=219)
for i in range(5):
    pen.rectangle((65, 339+i*60, 535-i*30, 356+i*60), fill=91)
stream = BytesIO()
IMAGE.save(stream, format="PNG")
PNG = stream.getvalue()


class Device(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *args):
        pass

    def reply(self, code, data, mime, location=None):
        self.send_response(code)
        self.send_header('Content-Type', mime)
        self.send_header('Content-Length', str(len(data)))
        if location:
            self.send_header('Location', location)
        self.end_headers()
        self.wfile.write(data)
        # O guestfwd mantém um único canal do host entre conexões TCP da VM.
        self.close_connection = False

    def do_POST(self):
        data = self.rfile.read(int(self.headers['Content-Length']))
        print(self.path, flush=True)
        self.server.visits.append((self.path, data))
        if self.path == '/eSCL/ScanJobs':
            self.reply(201, b'', 'text/xml', '/eSCL/ScanJobs/test-1')
        elif self.path == '/ipp/print':
            self.reply(200, b'\1\1\0\0\0\0\0\1\1\x03', 'application/ipp')
        else:
            self.send_error(404)

    def do_GET(self):
        print(self.path, flush=True)
        self.server.visits.append((self.path, b''))
        if self.path == '/eSCL/ScanJobs/test-1/NextDocument':
            self.reply(200, PNG, 'image/png')
        else:
            self.send_error(404)


@contextmanager
def server():
    with ThreadingHTTPServer(('127.0.0.1', 0), Device) as host:
        host.visits = []
        thread = Thread(target=host.serve_forever, args=(.05,), daemon=True)
        thread.start()
        try:
            dest = f'tcp:127.0.0.1:{host.server_address[1]}'
            yield f'user,id=eth0,restrict=on,guestfwd=tcp:{IP}:80-{dest},guestfwd=tcp:{IP}:631-{dest}', host.visits
        finally:
            host.shutdown()
            thread.join()


def verify_options(folder):
    # Mesma região da tela. A mudança na multifuncional não altera a outra fila.
    for name, text, font, x, y in [
            ('impressora', 'A4', 0, 919, 331), ('outra', 'A4', 0, 919, 331),
            ('painel', 'Carta', 0, 901, 331), ('padrao', 'Impressora IP', 1, 373, 389),
            ('padrao', 'Multifuncional', 1, 373, 322), ('removida', 'Multifuncional', 1, 373, 322)]:
        with Image.open(folder / (name+'.png')) as frame:
            verify_text(frame, text, font, y, x)


def exercise(case):
    folder = OUT / 'multifuncional' / case[0].lower()
    folder.mkdir(parents=True, exist_ok=True)

    def script(send, tty, record, path, png, desktop):
        def keys(*codes):
            for code in codes:
                send_key(send, code)
        def shot(label):
            return settle(send, path, folder / (label+'.png'))
        start = record.stat().st_size
        try:
            wait_network(record, 0, r"REDE ipv4=ativo\b", 20)
            expect(record, 0, "IMPRESSORA porta=LPT1")
            keys("f4")
            expect(record, start, "JANELA Notas")
            tty.sendall(NOTE.encode("latin-1"))
            time.sleep(.3)
            send_key(send, "ctrl", "p")
            keys("esc")
            send_key(send, "ctrl", "p")
            shot("confirmar")
            keys("ret")
            expect(record, start, "IMPRESSORA envio=LPT1")
            keys("f6", "3", "p")
            expect(record, start, "CONFIG pagina=14")
            for address in [IP, "10.0.2.91"]:
                keys("a")
                tty.sendall(address.encode()+b'\r')
                time.sleep(.35)
            keys("3","m")
            shot("impressora")
            keys("esc")
            shot("lista")
            # Segunda linha, a multifuncional. Seleção por ponteiro.
            move(send,"y",-44)
            click(send)
            expect(record,start,"CLIQUE 512 340")
            keys("p", "t")
            shot("painel")
            keys("esc","3")
            shot("outra")
            keys("r","esc","esc")
            shot("padrao")
            keys("2","s")
            expect(record, start, "CONFIG pagina=15")
            keys("d")
            shot("pedido")
            expect(record, start, "SCANNER imagem=600x825")
            scan = shot("scanner")
            # Centro no papel branco e faixa cinza da imagem recebida.
            require(scan.getpixel((505, 300)) == (32,)*3 and scan.getpixel((505, 530)) == (255,)*3,
                    "A tela não reproduziu a imagem")
            keys("x", "esc", "esc","3","r","ret")
            shot("removida")
            keys("esc","esc","f4")
            send_key(send, "ctrl", "p")
            shot("confirmar-ipp")
            keys("ret")
            expect(record, start, "IMPRESSORA envio=IPP")
            shot("impressao")
        finally:
            log = record.read_bytes()[start:].decode(errors="replace").replace('\r','')
            (folder / 'entrada.log').write_text(log)
        require(log.count('IMPRESSORA envio=') == 2 and 'PANIC' not in log and NOTE not in log, log)

    with server() as (netdev, visits):
        row = run(OUT/'seven-genesis.iso', case, folder, [], 'normal', script=script,
                  network=netdev, nic='e1000e', printer=True)
    require([v[0] for v in visits] == ['/eSCL/ScanJobs', '/eSCL/ScanJobs/test-1/NextDocument',
                                        '/ipp/print'], 'Sequência incorreta')
    xml = ElementTree.fromstring(visits[0][1])
    require(xml.findtext('{*}ColorMode') == 'Grayscale8', 'Cor incorreta')
    pcl = (folder / 'impressao.pcl').read_bytes()
    require(pcl.startswith(b'\x1bE\x1b&l26A') and pcl.endswith(NOTE.encode('latin-1')+b'\x0c\x1bE'),
            'LPT1 diferente da nota')
    data = visits[2][1]
    require(data[:8] == b'\1\1\0\2\0\0\0\1' and b'na_letter_8.5x11in' in data, 'IPP inválido')
    ps = data[data.index(b'%!PS'):]
    require(b'<61e7e36f> show' in ps, 'Acentos perdidos')
    (folder / 'nota.ps').write_bytes(ps)
    subprocess.run(['gs','-q','-dSAFER','-dBATCH','-dNOPAUSE','-sDEVICE=pnggray',
                    '-sOutputFile='+str(folder/'folha.png'), str(folder/'nota.ps')], check=True)
    with Image.open(folder / 'folha.png') as page:
        require(page.size == (612,792) and page.getextrema()[0] == 0, 'Página vazia ou tamanho errado')
    verify_options(folder)
    row.update(iso_sha256=digest((OUT/'seven-genesis.iso').read_bytes()), pcl=digest(pcl), ipp=digest(data), png=digest(PNG))
    print('Impressão e scanner OK', case[0])
    return row


if __name__ == '__main__':
    rows = [exercise(c) for c in CASES[:2]]
    compare(rows)
    for name in ('padrao','painel','outra','scanner','removida'):
        screens = [digest((OUT/'multifuncional'/fw/(name+'.png')).read_bytes()) for fw in ('bios','uefi')]
        require(screens[0] == screens[1], 'Telas divergentes em '+name)
    (OUT/'multifuncional/resultados.json').write_text(json.dumps(rows, indent=2)+'\n')
