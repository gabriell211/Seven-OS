#!/usr/bin/env python3
"""Visita pelo Seven Orbit em BIOS e UEFI. Somente --public permite saída."""
import argparse
from datetime import datetime, timezone
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import struct
from threading import Thread
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, expect, send_key
from icon_checks import FONT, MODE, steady

HOST = "10.0.2.90:8080"
LOCAL = f"http://{HOST}/"
PUBLIC = "https://example.com/"
HEADING = "Leitura em rede"
PARAGRAPH = "Esta página veio pela rede local."
LINK = "Ler novamente"
# Coluna de leitura de 660 px centralizada em 1024 × 768. Excluir o título,
# as abas e a barra de endereço da comparação do conteúdo da página.
AREA = (182, 210, 842, 584)
HTML = (
    '<!doctype html><html lang="pt-BR"><head><meta charset="utf-8">'
    '<title>Biblioteca local</title></head><body>'
    f'<h1>{HEADING}</h1><p>{PARAGRAPH}</p><a href="{LOCAL}">{LINK}</a>'
    '</body></html>'
).encode("utf-8")


class Page(BaseHTTPRequestHandler):
    """Só oferece a página de prova, sem acesso a arquivos nem a outros serviços."""
    protocol_version = "HTTP/1.1"
    timeout = 90

    def log_message(self, *args):
        pass

    def do_GET(self):
        # Aceitar uma única versão de cada cabeçalho observado. Não gravar
        # valores recebidos fora do conjunto de teste nem dados de autenticação.
        expected = {
            "Host": HOST, "Accept-Language": "pt-BR",
            "Accept-Encoding": "identity", "Connection": "close",
        }
        valid = (self.requestline == "GET / HTTP/1.1"
                 and all(self.headers.get_all(k) == [v] for k, v in expected.items())
                 and not any(k in self.headers for k in
                             ("Authorization", "Proxy-Authorization", "Cookie",
                              "Transfer-Encoding", "Content-Length")))
        self.server.visits.append(dict(metodo="GET", caminho="/", cabecalhos=expected)
                                  if valid else None)
        if not valid:
            self.send_error(400)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(HTML)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(HTML)


@contextmanager
def network(public):
    if public:
        # A ISO de laboratório cuida do proxy e da validação de TLS.
        target=os.environ.get("GENESIS_LAB_FORWARD")
        if target:
            require(re.fullmatch(r"(?:[0-9]{1,3}\.){3}[0-9]{1,3}:[0-9]{1,5}",target),
                    "Destino de laboratório inválido")
            yield f"user,id=eth0,restrict=on,guestfwd=tcp:10.0.2.92:8080-tcp:{target}", None
        else:
            yield "user,id=eth0", None
        return
    with ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
        server.visits = []
        port = server.server_address[1]
        thread = Thread(target=server.serve_forever, args=(.05,), daemon=True)
        thread.start()
        try:
            yield (f"user,id=eth0,restrict=on,guestfwd=tcp:{HOST}-tcp:127.0.0.1:{port}",
                   server.visits)
        finally:
            server.shutdown()
            thread.join()


def wait_network(record, start, pattern, seconds):
    """O DHCP pode ter terminado antes do primeiro quadro ou durante a sessão."""
    deadline = time.monotonic() + seconds
    while True:
        data = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
        match = re.search(pattern, data)
        if match:
            return match
        require(time.monotonic() < deadline and "PANIC" not in data
                and "INTERNET erro" not in data,
                f"Sem {pattern!r} na serial. Últimos dados {data[-500:]!r}")
        time.sleep(.05)


def verify_text(picture, text, font, y, x=292):
    """Compara a máscara dos glifos ao conteúdo observado no início da linha."""
    background = picture.getpixel((x - 4, y + 8))
    samples = []
    for ch in text:
        pos = 9 * (font * 224 + ord(ch) - 32)
        offset, dx, dy, w, h, advance = struct.unpack_from("<IbbBBB", FONT, pos)
        base = 224 * 6 * 9 + offset
        for j in range(h):
            for i in range(w):
                alpha = FONT[base + j * w + i]
                rgb = picture.getpixel((x + dx + i, y + dy + j))
                contrast = max(abs(a - b) for a, b in zip(rgb, background))
                samples.append((alpha, contrast))
        x += advance
    high = max(c for _, c in samples)
    errors = sum((a >= 128) != (c * 2 >= high) for a, c in samples)
    require(high > 60 and errors <= len(samples) // 40,
            f"Texto inesperado na página em y={y}, esperado {text!r}, "
            f"contraste {high}, divergências {errors}/{len(samples)}")
    return dict(pixels=len(samples), divergencias=errors, contraste=high)


def verify_page(picture, text, font, y):
    """Os documentos têm 10 px de margem dentro da coluna de leitura."""
    return verify_text(picture, text, font, y, x=AREA[0] + 10)


def exercise(iso, case, dest, public, rtc, nic="rtl8139"):
    stage = case[0].lower()
    folder = dest / stage
    folder.mkdir(parents=True, exist_ok=True)
    url = PUBLIC if public else LOCAL
    shots, stats = {}, {}

    def script(send, tty, record, path, png, desktop):
        def shot(name, ready):
            pic = steady(send, path, ready, name)
            pic.save(folder / (name + ".png"))
            shots[name] = digest(pic.tobytes())
            return pic

        pixels = desktop.tobytes()
        try:
            start = record.stat().st_size
            if not public:
                wait_network(record, 0, r"REDE ipv4=ativo\b", 30)
                send_key(send, "f6")
                expect(record, start, "JANELA Ajustes")
                send_key(send, "2")
                expect(record, start, "CONFIG pagina=2")
                from desktop_checks import settle
                settle(send, path, folder / "ethernet.png")
                renew = record.stat().st_size
                send_key(send, "d")
                expect(record, renew, "REDE renovar DHCP")
                wait_network(record, renew, r"REDE ipv4=ativo\b", 30)
                send_key(send, "esc")
                expect(record, renew, "FECHAR Ajustes")
                start = record.stat().st_size
            send_key(send, "f9")
            expect(record, start, "JANELA Seven Orbit\n")
            expect(record, start, "PARTICULAS fim\n")
            home = shot("inicio", lambda p: changed(p, pixels) > 130_000)
            wait_network(record, 0, r"REDE ipv4=ativo\b", 30)
            start = record.stat().st_size
            tty.sendall((url + "\n").encode("ascii"))
            tls = str(public).lower()
            match = wait_network(record, start,
                                 rf"INTERNET pagina tls={tls} bytes=(\d+)(?: linhas=(\d+))?\n",
                                 120 if public else 35)
            size = int(match[1])
            lines = int(match[2]) if match[2] is not None else None
            require(0 < size <= 65536 and (lines is None or 0 < lines <= 24), match.group())
            if not public:
                require(size == len(HTML) and lines == 3, match.group())
                require(len(visits) == 1 and visits[0], f"GET inesperado {visits!r}")
                stats["requisicao"] = visits[0]
            stats.update(bytes_html=size, linhas=lines, tls=public)
            # A barra pode mudar antes de a resposta ser desenhada.
            old = home.crop(AREA).tobytes()
            page = shot("pagina", lambda p: changed(p.crop(AREA), old) > 6_000)
            if public:
                # O recurso fornece <title> e <p>, sem <h1>.
                stats["titulo"] = verify_page(page, "Example Domain", 0, 180)
                stats["paragrafo"] = verify_page(page, "This domain is for use in documentation", 2, 216)
            else:
                stats["documento"] = verify_page(page, "Biblioteca local", 0, 180)
                stats["titulo"] = verify_page(page, HEADING, 3, 216)
                stats["paragrafo"] = verify_page(page, PARAGRAPH, 2, 250)
                stats["link"] = verify_page(page, LINK, 1, 284)
            start = record.stat().st_size
            send_key(send, "esc")
            expect(record, start, "FECHAR Seven Orbit\n")
            shot("fim", lambda p: p.tobytes() == pixels)
        finally:
            data = record.read_bytes()
            begin = data.find(b"Seven Genesis\r\n")
            log = data[max(0, begin):].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        require("MOUSE ps2=true" in log and "REDE ipv4=ativo" in log, log)
        require(log.count("INTERNET pagina ") == 1 and "PANIC" not in log
                and "ERRO" not in log and "INTERNET erro" not in log, log)

    with network(public) as (netdev, visits):
        row = run(iso, case, folder, [], "normal", resolution=MODE, script=script,
                  network=netdev, rtc=rtc, nic=nic)
    if not public:
        require(len(visits) == 1, f"Número inesperado de requisições {len(visits)}")
    require(shots["fim"] == row["pixels_rgb_sha256"], "A mesa final diverge")
    row.update(ensaio=stage, capturas=shots, **stats)
    return row


def verify_evidence(name, result):
    """Compara os registros, textos e capturas das duas provas de rede isolada."""
    from PIL import Image
    rows = result['testes']
    require(name in ('rede-local', 'rede-defesa') and len(rows) == 2
            and all(r['ensaio'] == r['firmware'].lower() for r in rows), name)
    require(result['publica'] is False and result['placa']=='rtl8139'
            and {r['firmware'] for r in rows}=={'BIOS','UEFI'} and
            rows[0]['capturas']==rows[1]['capturas'], 'Matriz de rede incompleta')
    for row in rows:
        proof=OUT/name/row['ensaio']
        log=(proof/'interacao.log').read_text(encoding='utf-8')
        with Image.open(proof/'pagina.png') as pic:
            title='Biblioteca local' if name=='rede-local' else HEADING
            require(row['documento']==verify_page(pic,title,0,180)
                    and row['titulo']==verify_page(pic,HEADING,3,216)
                    and row['paragrafo']==verify_page(pic,PARAGRAPH,2,250)
                    and row['link']==verify_page(pic,LINK,1,284),
                    'Texto da página de rede divergente')
            original=pic.crop(AREA)
        require('REDE ipv4=ativo' in log and 'PROBE rtl8139 OK' in log and
                row['linhas']==3 and row['capturas']['fim']==row['pixels_rgb_sha256']
                and log.count('INTERNET pagina tls=false bytes='+str(row['bytes_html'])+' linhas=3')==
                (1 if name=='rede-local' else 2), 'Sem evidência de HTTP no navegador')
        if name=='rede-defesa':
            denial=row['rejeicao_tls']
            with Image.open(proof/'bloqueio.png') as blocked, \
                 Image.open(proof/'recuperada.png') as recovered:
                require(row['mensagem']==verify_page(blocked,denial['motivo'],2,250)
                        and original==recovered.crop(AREA),
                        'Recusa ou retorno ao documento não conferem')
            require(denial['tentativas']==1 and denial['leituras']==denial['conexoes_aceitas']==0
                    and row['recuperada'] and row['blocos']==2
                    and [r['caminho'] for r in row['requisicoes']]==['/','/leitura','/leitura']
                    and log.count('INTERNET erro Emissor do certificado não confiável.')==1,
                    'Recusa HTTPS ou recuperação sem comprovação')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--iso", type=Path, default=OUT / "seven-genesis.iso")
    cli.add_argument("--public", action="store_true",
                     help="Visitar https://example.com/ com uma ISO de laboratório")
    args = cli.parse_args()
    dest = OUT / ("rede-publica" if args.public else "rede-local")
    iso = args.iso.resolve()
    # Mesmo instante de RTC nos dois firmwares. A data de HTTPS vem do host UTC.
    rtc = (datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:00")
           if args.public else "2026-12-30T10:07:00")
    rows = [exercise(iso, case, dest, args.public, rtc) for case in CASES[:2]]
    compare(rows)
    if not args.public:
        require(rows[0]["capturas"] == rows[1]["capturas"],
                "A página local diverge entre BIOS e UEFI")
    report = dict(iso_sha256=digest(iso.read_bytes()), publica=args.public, rtc=rtc,
                  url=PUBLIC if args.public else LOCAL, placa="rtl8139", testes=rows)
    if not args.public:
        report["html_sha256"] = digest(HTML)
    (dest / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print(f"Seven Orbit em BIOS e UEFI, {report['url']}. Resultados em {dest}")


if __name__ == "__main__":
    main()
