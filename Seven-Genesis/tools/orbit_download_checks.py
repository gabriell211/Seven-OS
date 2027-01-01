#!/usr/bin/env python3
"""Baixa HTML por PS/2 e fecha a única origem acessível antes de abrir a cópia."""
import argparse
from contextlib import ExitStack
import json
import time
from pathlib import Path

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import MODE, steady
from network_checks import (AREA, HEADING, HTML, LINK, LOCAL, PARAGRAPH,
                            network, verify_page, wait_network)

DEST = OUT / "orbit-downloads"
RTC = "2026-12-30T10:07:00"
PANEL = (224, 270, 532, 418)
ADDRESS = (256, 131, 635, 162)
COPY = "orbit://salvas/1"
INTERNAL = "NAVEGADOR origem=interno linhas=3 "


def exercise(iso, case):
    stage = case[0].lower()
    folder = DEST / stage
    folder.mkdir(parents=True, exist_ok=True)
    shots, stats, clicks = {}, {}, []

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        x, y = MODE[0] // 2, MODE[1] // 2

        def shot(name, ready):
            pic = steady(send, path, ready, name)
            pic.save(folder / (name + ".png"))
            shots[name] = digest(pic.tobytes())
            return pic

        def key(*codes, marker=None):
            offset = record.stat().st_size
            send_key(send, *codes)
            if marker:
                expect(record, offset, marker)

        def visit(url):
            key("ctrl", "l")
            time.sleep(.16)
            for ch in url:
                key(*{":": ("shift", "slash"), "/": ("alt_r", "q"), ".": ("dot",)}.get(ch, (ch,)))
                # A liberação programada de AltGr e Shift usa o relógio da VM.
                time.sleep(.16)
            # A primeira navegação só é permitida com confirmação explícita.
            if url == LOCAL:
                require(not visits,"Requisição durante a digitação")
            offset = record.stat().st_size
            key("ret")
            return offset

        def hit(px, py, marker=None):
            nonlocal x, y
            move(send, "x", px - x)
            move(send, "y", py - y)
            x, y = px, py
            time.sleep(.15)
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f"CLIQUE {x} {y}\n")
            if marker:
                expect(record, offset, marker)
            clicks.append([x, y])

        def downloads():
            key("ctrl", "j")
            time.sleep(.16)

        def item(index, marker):
            hit(378, 329 + 32 * index, marker)

        def blur():
            # Não deixar a seta sobre o documento na comparação dos pixels.
            key("ctrl", "l")
            key("esc")

        def labels(pic):
            return dict(titulo=verify_page(pic, HEADING, 3, 216),
                        paragrafo=verify_page(pic, PARAGRAPH, 2, 250),
                        link=verify_page(pic, LINK, 1, 284))

        try:
            key("f9", marker="PARTICULAS fim\n")
            home = shot("inicio", lambda p: changed(p, desktop.tobytes()) > 130_000)
            wait_network(record, 0, r"REDE ipv4=ativo\b", 30)
            wait_network(record, visit(LOCAL), rf"INTERNET pagina tls=false bytes={len(HTML)} linhas=3\n", 35)
            require(len(visits) == 1 and visits[0], f"GET inesperado {visits!r}")
            origin = shot("origem", lambda p: changed(p.crop(AREA), home.crop(AREA).tobytes()) > 6000)
            stats["texto_origem"] = labels(origin)
            downloads()
            empty = shot("painel", lambda p: changed(p.crop(PANEL), origin.crop(PANEL).tobytes()) > 900)
            item(0, "ORBIT download salvo\n")
            listing = shot("salvo", lambda p: changed(p.crop((240,353,511,404)), empty.crop((240,353,511,404)).tobytes()) > 350)
            # O HTTP de teste é o único destino permitido pela rede restrita.
            # Finalizar o servidor mesmo antes de descartar o Browser original.
            server.close()
            offline = record.stat().st_size
            key("esc")  # Submenu Downloads
            key("esc")  # Menu Mais
            key("esc", marker="FECHAR Seven Orbit\n")
            key("f9", marker="PARTICULAS fim\n")
            shot("reaberto", lambda p: p == home)
            downloads()
            # Não incluir o ponteiro nem a linha realçada na lista salva.
            rows = (240, 353, 511, 404)
            require(changed(listing.crop(rows), empty.crop(rows).tobytes()) > 100,
                    "Item salvo ausente da lista de downloads")
            shot("lista", lambda p: p.crop(rows) == listing.crop(rows))
            item(1, INTERNAL)
            blur()
            body = origin.crop(AREA)
            copy = shot("copia", lambda p: p.crop(AREA) == body)
            require(changed(copy.crop(ADDRESS), origin.crop(ADDRESS).tobytes()) > 120,
                    "A cópia manteve a barra original")
            stats["texto_copia"] = labels(copy)
            require(stats["texto_copia"] == stats["texto_origem"], "Glifos da cópia divergentes")
            stats["conteudo_rgb_sha256"] = digest(body.tobytes())
            hit(160, 146, INTERNAL)
            blur()
            shot("recarregada", lambda p: p == copy)
            downloads()
            item(2, "ORBIT downloads limpos\n")
            mark = visit(COPY)
            expect(record, mark, "NAVEGADOR origem=interno linhas=1 ")
            removed = shot("removida", lambda p: changed(p.crop(AREA), body.tobytes()) > 400)
            stats["aviso"] = verify_page(removed, "Cópia indisponível neste espaço", 3, 216)
            key("esc", marker="FECHAR Seven Orbit\n")
            shot("fim", lambda p: p == desktop)
        finally:
            data = record.read_bytes()
            log = data[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        after = data[offline:].decode(errors="replace")
        require("INTERNET " not in after and "NAVEGADOR origem=externo" not in after, after)
        require(log.count("INTERNET pagina ") == log.count("ORBIT download salvo") == 1
                and log.count("ORBIT downloads limpos") == 1 and log.count(INTERNAL) == 2
                and log.count("JANELA Seven Orbit") == log.count("FECHAR Seven Orbit") == 2
                and "PANIC" not in log and "ERRO" not in log and "INTERNET erro" not in log, log)

    with ExitStack() as server:
        netdev, visits = server.enter_context(network(False))
        row = run(iso, case, folder, [], "normal", resolution=MODE, script=script,
                  network=netdev, rtc=RTC)
    require(len(visits) == 1, f"Número inesperado de requisições {len(visits)}")
    require(shots["fim"] == row["pixels_rgb_sha256"], "A mesa final diverge")
    row.update(ensaio=stage, capturas=shots, cliques_xy=clicks, requisicoes=visits,
               servidor_encerrado_antes_da_leitura=True, bytes_html=len(HTML), **stats)
    return row


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--iso", type=Path, default=OUT / "seven-genesis.iso")
    iso = cli.parse_args().iso.resolve()
    rows = [exercise(iso, case) for case in CASES[:2]]
    compare(rows)
    require(rows[0]["capturas"] == rows[1]["capturas"], "Telas de downloads divergentes")
    report = dict(iso_sha256=digest(iso.read_bytes()), html_sha256=digest(HTML), publica=False,
                  rtc=RTC, url=LOCAL, copia=COPY, placa="rtl8139", testes=rows)
    (DEST / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print("Leitura sem o servidor, recarga e limpeza de downloads em BIOS e UEFI.")


if __name__ == "__main__":
    main()
