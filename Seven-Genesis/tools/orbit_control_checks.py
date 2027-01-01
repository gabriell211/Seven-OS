#!/usr/bin/env python3
"""Opera os controles do Orbit na VM com eventos PS/2. Dispensa a placa de rede."""
import argparse
import json
from pathlib import Path
import time

from check import CASES, OUT, compare, digest, require, run
from console_checks import changed, click, expect, move, send_key, snapshot
from network_checks import verify_text
from orbit_checks import MODES, SHORTCUTS
from orbit_top import menu_row, submenu_y


def exercise(iso, mode, case):
    _, left, top, width, _ = MODES[mode]
    size = tuple(map(int, mode.split("x")))
    stage = case[0].lower()
    folder = OUT / ("orbit-controles-" + mode) / stage
    folder.mkdir(parents=True, exist_ok=True)
    right, cx = left + width, left + width // 2
    step = min((width - 279) // len(SHORTCUTS), 184)
    tabrow = (left + 40, top + 5, right - 136, top + 45)
    window = (left, top, right, top + 566)
    content = (left + 20, top + 94, right - 20, top + 491)
    star = (right - 325, top + 53, right - 305, top + 73)
    panel = (cx - 185, top + 100, cx + 185, top + 382)
    address = (left + 158, top + 48, right - 295, top + 79)
    shots, windows, clicks = {}, {}, []
    navigation = "NAVEGADOR origem=interno "

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        x, y = size[0] // 2, size[1] // 2

        def key(*codes, marker=None):
            offset = record.stat().st_size
            send_key(send, *codes)
            if marker:
                expect(record, offset, marker)
            time.sleep(.06)

        def hit(label, px, py, marker=None):
            nonlocal x, y
            move(send, "x", px - x)
            move(send, "y", py - y)
            x, y = px, py
            time.sleep(.12)
            offset = record.stat().st_size
            click(send)
            expect(record, offset, f"CLIQUE {x} {y}\n")
            if marker:
                expect(record, offset, marker)
            clicks.append([label, x, y])

        def item(label, index, marker=None):
            hit(label, cx, top + 146 + index * 32, marker)

        def more_item(label, index, marker=None):
            hit(label, right - 289, menu_row(top, index), marker)

        def stable(name, ready, save=False, *, transient=False):
            previous = None
            end = time.monotonic() + 8
            while time.monotonic() < end:
                time.sleep(.11)
                picture = snapshot(send, path)
                require(picture.size == size, f"Resolução incorreta em {stage}/{name}")
                if picture == previous and ready(picture):
                    if transient:
                        return picture
                    windows[name] = digest(picture.crop(window).tobytes())
                    if save:
                        picture.save(folder / (name + ".png"))
                        shots[name] = digest(picture.tobytes())
                    return picture
                previous = picture
            raise RuntimeError(f"Quadro incorreto em {mode}/{stage}/{name}")

        def difference(ref, box, minimum):
            before = ref.crop(box).tobytes()
            return lambda p: changed(p.crop(box), before) > minimum

        def same(ref, box):
            before = ref.crop(box)
            return lambda p: p.crop(box) == before

        def shows(label, px, py, font=0):
            def ready(picture):
                try:
                    verify_text(picture, label, font, py, px)
                    return True
                except RuntimeError:
                    return False
            return ready

        def blur():
            # Tira o ponteiro sem perder o estado da aba ou visitar outro URL.
            key("ctrl", "l")
            key("esc")

        def background(theme, reference):
            # Exercita a entrada direta para o fundo liso e o caminho pelo menu
            # para restaurar a imagem de planeta, em ambas as paletas do sistema.
            hit("Personalizar", right - 86, top + 528)
            item("Fundo discreto", 1)
            blur()
            flat = stable("discreto-" + theme, difference(reference, content, 40_000), True)
            sky = (left + 12, top + 458, right - 18, top + 498)
            require(len(flat.crop(sky).getcolors(2) or []) == 1,
                    "Fundo discreto não é uniforme abaixo dos atalhos")
            hit("Mais", right - 170, top + 63)
            stable("mais-" + theme, shows("Personalizar", right - 381, menu_row(top, 5) - 8),
                   transient=True)
            more_item("Personalizar", 5)
            style = submenu_y(top, 5, 6)
            stable("submenu-" + theme, shows("Planeta e anéis", right - 722, style + 51),
                   transient=True)
            hit("Planeta e anéis", right - 584, style + 60)
            # Esperar o desenho do fundo antes de enviar Ctrl+L e Esc.
            stable("fundo-" + theme, same(reference, sky), transient=True)
            blur()
            stable("planeta-" + theme, same(reference, window))

        def theme(light):
            key("f6", marker="JANELA Ajustes\n")
            key("t", marker=f"TEMA claro={str(light).lower()}\n")
            key("esc", marker="FECHAR Ajustes\n")

        try:
            key("f9", marker="PARTICULAS fim\n")
            home = stable("inicio", difference(desktop, window, 100_000), True)
            key("ctrl", "l")
            stable("endereco", difference(home, address, 200))
            key("esc")
            key("ctrl", "t", marker="ORBIT abas=1 ativa=1\n")
            stable("nova-aba", difference(home, tabrow, 500))
            key("ctrl", "w", marker="ORBIT abas=0 ativa=0\n")
            stable("fechou-aba", same(home, window))

            hit("Mais ferramentas", left + 27, top + 29)
            tools = submenu_y(top, 6, 5)
            stable("ferramentas", shows("Abas abertas", right - 722, tools + 83), True)
            hit("Abas abertas", right - 584, tools + 92)
            no_tabs = shows("Nenhuma aba aberta", cx - 179, top + 141)
            stable("aba-vazia", no_tabs, transient=True)
            key("esc")
            stable("fechou-ferramentas", same(home, window))

            hit("Segurança", left + 177, top + 63)
            stable("seguranca", difference(home, panel, 20_000), True)
            key("esc")
            stable("fechou-painel", same(home, window))
            background("escuro", home)
            theme(True)
            # O aviso de fechamento dos Ajustes precede a troca do framebuffer.
            # Só tomar a referência clara com o planeta e a busca já restaurados.
            light_tabs, home_body = difference(home, tabrow, 9_000), same(home, content)
            light = stable("claro", lambda p: light_tabs(p) and home_body(p), True)
            background("claro", light)
            theme(False)
            stable("escuro", same(home, window))

            # Cria e remove o atalho sem abrir o endereço reservado .test.
            hit("Adicionar", cx + 174, top + 395)
            for ch in "https://a.test":
                key(*{":": ("shift", "slash"), "/": ("alt_r", "q"), ".": ("dot",)}.get(ch, (ch,)))
            key("ret")
            shortcut = (cx + 140, top + 364, cx + 208, top + 442)
            stable("atalho", difference(home, shortcut, 250), True)
            hit("Personalizar", right - 86, top + 528)
            item("Remover atalho", 2)
            blur()
            stable("removeu-atalho", same(home, window))

            hit("Lista de abas", right - 258, top + 63)
            stable("lista-abas", no_tabs, True)
            key("esc")
            stable("fechou-lista", home_body, transient=True)
            hit("Documentação", left + 125 + step, top + 26, navigation)
            blur()
            help_page = stable("documentacao", difference(home, content, 80_000), True)
            hit("Início", left + 133, top + 63, "ORBIT abas=1 ativa=0\n")
            stable("inicio-com-aba", home_body)
            hit("Mais", right - 170, top + 63)
            more_item("Ajuda", 9, navigation)
            blur()
            stable("ajuda", same(help_page, content))
            hit("Recarregar", left + 98, top + 63, navigation)
            hit("Favoritar", right - 315, top + 63)
            blur()
            marked = stable("marcada", difference(help_page, star, 12), True)
            require(same(help_page, content)(marked), "Favoritar mudou a página")

            hit("Perfil", right - 213, top + 63)
            item("Privacidade", 1, navigation)
            blur()
            privacy = stable("privacidade", difference(help_page, content, 1000), True)
            require(same(help_page, star)(privacy), "Estrela ativa na página incorreta")
            key("ctrl", "h")
            history = submenu_y(top, 2, 2)
            stable("historico", shows("seven://ajuda", right - 722, history + 83), True)
            hit("Página anterior", right - 584, history + 92, navigation)
            blur()
            stable("pelo-historico", same(marked, content))
            hit("Voltar", left + 29, top + 63, navigation)
            blur()
            stable("voltou", same(privacy, content))
            hit("Avançar", left + 62, top + 63, navigation)
            blur()
            stable("avancou", same(marked, content))

            hit("Mais", right - 170, top + 63)
            more_item("Início", 1, "ORBIT abas=2 ativa=0\n")
            blur()
            stable("pagina-inicial", same(home, content))
            key("ctrl", "shift", "o")
            favorites = submenu_y(top, 4, 1)
            filled = stable("favoritos", shows("seven://ajuda", right - 722, favorites + 51), True)
            hit("Abrir favorito", right - 584, favorites + 60, navigation)
            blur()
            favorite = stable("pelo-favorito", same(marked, content), True)
            require(same(marked, star)(favorite), "A nova aba não preservou a estrela")
            hit("Remover favorito", right - 315, top + 63)
            blur()
            unmarked = stable("desmarcada", same(help_page, star))
            require(same(help_page, content)(unmarked), "Remover favorito mudou a página")
            key("ctrl", "shift", "o")
            empty = stable("sem-favoritos", shows("Use a estrela para salvar", right - 722, favorites + 51), True)
            first = (right - 731, favorites + 44, right - 437, favorites + 75)
            require(difference(filled, first, 200)(empty), "O favorito ainda está na lista")
            key("esc")  # Submenu
            key("esc")  # Menu dos três pontos
            key("esc", marker="FECHAR Seven Orbit\n")
            # O relógio da barra superior pode mudar de minuto durante os cliques.
            stable("fim", same(desktop, (0, 40, *size)))
        finally:
            data = record.read_bytes()
            log = data[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(log, encoding="utf-8")
        require(log.count("JANELA Seven Orbit") == log.count("FECHAR Seven Orbit") == 1,
                "Número inesperado de janelas")
        require(log.count("CLIQUE ") == len(clicks) and "DUPLO " not in log, log)
        require("NAVEGADOR origem=externo" not in log and "INTERNET " not in log
                and b"REDE ipv4=ativo" not in data and "PANIC" not in log and "ERRO" not in log, log)

    row = run(iso, case, folder, [], "normal", resolution=size, script=script, network=None,
              rtc="2026-12-30T21:48:00")
    row.update(ensaio=stage, capturas=shots, janelas=windows, cliques=clicks)
    return row


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--resolution", choices=MODES, default="1024x768")
    cli.add_argument("--iso", type=Path, help="ISO já montada para a resolução informada")
    args = cli.parse_args()
    iso = (args.iso or MODES[args.resolution][0]).resolve()
    require(iso.is_file(), f"ISO ausente para {args.resolution} em {iso}")
    tests = [exercise(iso, args.resolution, case) for case in CASES[:2]]
    compare(tests)
    require(tests[0]["janelas"] == tests[1]["janelas"], "Janelas divergentes em BIOS e UEFI")
    report = dict(iso_sha256=digest(iso.read_bytes()), resolucao=args.resolution,
                  rede=False, testes=tests)
    dest = OUT / ("orbit-controles-" + args.resolution)
    (dest / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                          + "\n", encoding="utf-8")
    print(f"Seven Orbit em {args.resolution}. Controles conferidos em BIOS e UEFI.")


if __name__ == "__main__":
    main()
