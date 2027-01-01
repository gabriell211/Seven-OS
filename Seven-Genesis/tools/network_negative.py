#!/usr/bin/env python3
"""Confere redirecionamento, UTF-8 em blocos e recusa de HTTPS em rede isolada."""
from contextlib import contextmanager
from datetime import datetime, timezone
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import re
import socket
from socketserver import BaseRequestHandler, ThreadingTCPServer
import ssl
import subprocess
import tempfile
from threading import Event, Thread
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, expect, send_key
from icon_checks import MODE, steady
from network_checks import (AREA, HEADING, HOST, HTML, LINK, LOCAL, PARAGRAPH, Page,
                            verify_page, wait_network)

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "rede-defesa"
TLS_IP = "10.0.2.91"
TLS_HOST = f"{TLS_IP}:8443"
HTTPS = f"https://{TLS_HOST}/"
ERROR = "Emissor do certificado não confiável."
REFUSED = "INTERNET erro " + ERROR
LOCATION = "./leitura"
BODY = HTML.replace(b"Biblioteca local", HEADING.encode("utf-8"))
PAGE = f"INTERNET pagina tls=false bytes={len(BODY)} linhas=3"


def credentials():
    # A chave fica somente no diretório privado temporário e no SSLContext.
    # A folha é válida para o IP solicitado, mas o emissor não integra a ISO.
    with tempfile.TemporaryDirectory(prefix="genesis-tls-") as tmp:
        cert, key = Path(tmp) / "folha.pem", Path(tmp) / "chave.pem"
        subprocess.run([
            "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256",
            "-days", "1", "-subj", f"/CN={TLS_IP}",
            "-addext", f"subjectAltName=IP:{TLS_IP}",
            "-addext", "basicConstraints=critical,CA:FALSE",
            "-addext", "keyUsage=critical,digitalSignature,keyEncipherment",
            "-addext", "extendedKeyUsage=serverAuth",
            "-keyout", str(key), "-out", str(cert),
        ], check=True, stdin=subprocess.DEVNULL, capture_output=True, timeout=30)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.set_alpn_protocols(["http/1.1"])
        context.load_cert_chain(cert, key)
        fingerprint = digest(ssl.PEM_cert_to_DER_cert(cert.read_text(encoding="ascii")))
    return context, fingerprint


class Redirect(Page):
    def do_GET(self):
        headers = {"Host": HOST, "Accept-Language": "pt-BR",
                   "Accept-Encoding": "identity", "Connection": "close"}
        if (self.requestline not in ("GET / HTTP/1.1", "GET /leitura HTTP/1.1")
                or any(self.headers.get_all(k) != [v] for k, v in headers.items())
                or any(k in self.headers for k in ("Authorization", "Proxy-Authorization",
                                                   "Cookie", "Content-Length", "Transfer-Encoding"))):
            self.server.visits.append(None)
            self.send_error(400)
            return
        self.server.visits.append(dict(metodo="GET", caminho=self.path, cabecalhos=headers))
        if self.path == "/":
            self.send_response(302)
            self.send_header("Location", LOCATION)
            self.send_header("Content-Length", "0")
        else:
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Transfer-Encoding", "chunked")
        self.send_header("Connection", "close")
        self.end_headers()
        if self.path == "/leitura":
            # A fronteira entre blocos corta o "á" de "página" entre seus bytes.
            split = BODY.index("á".encode("utf-8")) + 1
            for part in (BODY[:split], BODY[split:]):
                self.wfile.write(f"{len(part):x}\r\n".encode("ascii") + part + b"\r\n")
            self.wfile.write(b"0\r\n\r\n")
        # O guestfwd multiplexa as conexões TCP sucessivas da VM em um único
        # canal com o host. O navegador fecha cada conexão do seu lado.
        self.close_connection = False


class Untrusted(BaseRequestHandler):
    def handle(self):
        # O QEMU abre o canal ao iniciar. Esperar o ClientHello nesta thread,
        # sem bloquear o servidor HTTP nem o encerramento de uma VM que falhou.
        self.request.settimeout(90)
        try:
            if self.request.recv(1, socket.MSG_PEEK) != b"\x16":
                return
            self.server.attempts += 1
            with self.server.context.wrap_socket(self.request, server_side=True) as stream:
                self.server.accepted += 1
                if stream.recv(1):
                    self.server.reads += 1
        except (ssl.SSLError, ConnectionError, TimeoutError):
            # Só o motivo preciso na serial e na tela comprova a recusa.
            pass
        finally:
            self.server.done.set()


@contextmanager
def network(context):
    loopback = ("127.0.0.1", 0)
    with (ThreadingHTTPServer(loopback, Redirect) as http,
          ThreadingTCPServer(loopback, Untrusted) as tls):
        http.visits = []
        tls.daemon_threads = True
        tls.context = context
        tls.done = Event()
        tls.attempts = tls.accepted = tls.reads = 0
        threads = []
        try:
            for server in (http, tls):
                worker = Thread(target=server.serve_forever, args=(.05,), daemon=True)
                worker.start()
                threads.append((server, worker))
            netdev = ("user,id=eth0,restrict=on"
                      f",guestfwd=tcp:{HOST}-tcp:127.0.0.1:{http.server_address[1]}"
                      f",guestfwd=tcp:{TLS_HOST}-tcp:127.0.0.1:{tls.server_address[1]}")
            yield netdev, http, tls
        finally:
            for server, worker in threads:
                server.shutdown()
                worker.join()


def wait_refusal(record, start):
    # wait_network trata qualquer erro como falha. Aqui é preciso aguardar
    # a linha inteira para distinguir a recusa da autoridade de outra falha.
    deadline = time.monotonic() + 60
    while True:
        text = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
        event = re.search(r"INTERNET (?:erro|pagina) [^\n]*\n", text)
        if event:
            require(event.group() == REFUSED + "\n", text)
            return
        require("PANIC" not in text and time.monotonic() < deadline,
                f"Sem recusa explícita do emissor. Últimos dados {text[-500:]!r}")
        time.sleep(.05)


def exercise(case, rtc, context):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, stats = {}, {}

    def script(send, tty, record, path, png, desktop):
        def shot(name, ready):
            pic = steady(send, path, ready, name)
            pic.save(folder / (name + ".png"))
            shots[name] = digest(pic.tobytes())
            return pic

        def key(code, marker):
            start = record.stat().st_size
            send_key(send, code)
            expect(record, start, marker + "\n")

        original = desktop.tobytes()
        try:
            key("f9", "PARTICULAS fim")
            home = shot("inicio", lambda p: changed(p, original) > 130_000)
            wait_network(record, 0, r"REDE ipv4=ativo\b", 30)
            start = record.stat().st_size
            tty.sendall((LOCAL + "\n").encode("ascii"))
            wait_network(record, start, re.escape(PAGE) + r"\n", 40)
            expected = ["/", "/leitura"]
            require([v and v["caminho"] for v in http.visits] == expected, http.visits)
            baseline = home.crop(AREA).tobytes()
            page = shot("pagina", lambda p: changed(p.crop(AREA), baseline) > 6_000)
            stats["documento"] = verify_page(page, HEADING, 0, 180)
            stats["titulo"] = verify_page(page, HEADING, 3, 216)
            stats["paragrafo"] = verify_page(page, PARAGRAPH, 2, 250)
            stats["link"] = verify_page(page, LINK, 1, 284)
            content = page.crop(AREA).tobytes()

            start = record.stat().st_size
            tty.sendall((HTTPS + "\n").encode("ascii"))
            wait_refusal(record, start)
            blocked = shot("bloqueio", lambda p: changed(p.crop(AREA), content) > 500)
            stats["mensagem"] = verify_page(blocked, ERROR, 2, 250)
            require(len(http.visits) == 2 and tls.attempts == 1 and tls.accepted == 0,
                    "Conexão inesperada durante a validação do certificado")

            # Voltar deve consultar a URL final de novo, sem repetir o salto
            # nem abrir outra janela. O botão Avançar muda fora do recorte.
            start = record.stat().st_size
            send_key(send, "backspace")
            wait_network(record, start, re.escape(PAGE) + r"\n", 40)
            expected.append("/leitura")
            require([v and v["caminho"] for v in http.visits] == expected, http.visits)
            shot("recuperada", lambda p: p.crop(AREA).tobytes() == content)
            key("esc", "FECHAR Seven Orbit")
            shot("fim", lambda p: p.tobytes() == original)
        finally:
            data = record.read_bytes()
            begin = max(0, data.find(b"Seven Genesis\r\n"))
            log = data[begin:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        events = [s for s in log.splitlines() if s.startswith(("INTERNET erro", "INTERNET pagina"))]
        require(events == [PAGE, REFUSED, PAGE], events)
        require(log.count("JANELA Seven Orbit") == log.count("FECHAR Seven Orbit") == 1
                and "REDE ipv4=ativo" in log and "MOUSE ps2=true" in log
                and "PANIC" not in log and "ERRO" not in log, log)

    with network(context) as (netdev, http, tls):
        row = run(ISO, case, folder, [], "normal", resolution=MODE, script=script,
                  network=netdev, rtc=rtc)
        require(tls.done.wait(5) and tls.attempts == 1 and tls.accepted == tls.reads == 0,
                "A sessão TLS não foi recusada antes de enviar dados de aplicação")
        require(len(http.visits) == 3, http.visits)
    require(shots["fim"] == row["pixels_rgb_sha256"], "A mesa final diverge")
    row.update(ensaio=stage, capturas=shots, bytes_html=len(BODY), linhas=3,
               tls=False, requisicao=http.visits[0], requisicoes=http.visits,
               location=LOCATION, blocos=2, recuperada=True,
               rejeicao_tls=dict(motivo=ERROR, tentativas=tls.attempts,
                                 conexoes_aceitas=tls.accepted, leituras=tls.reads), **stats)
    return row


def main():
    context, fingerprint = credentials()
    # Escolher o instante após a emissão, sem arredondar para antes do início da
    # validade. Reservar tempo no mesmo minuto para a comparação exata da mesa.
    now = datetime.now(timezone.utc)
    if now.second > 35:
        time.sleep(60 - now.second)
    rtc = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")
    tests = [exercise(case, rtc, context) for case in CASES[:2]]
    compare(tests)
    require(tests[0]["capturas"] == tests[1]["capturas"], "Telas divergentes entre firmwares")
    report = dict(iso_sha256=digest(ISO.read_bytes()), publica=False, rtc=rtc,
                  url=LOCAL, url_tls=HTTPS, placa="rtl8139", html_sha256=digest(BODY),
                  certificado_der_sha256=fingerprint, testes=tests)
    (DEST / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print("Redirecionamento, resposta em blocos, recusa do emissor e recuperação em BIOS e UEFI.")


if __name__ == "__main__":
    main()
