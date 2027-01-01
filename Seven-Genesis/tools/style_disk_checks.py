#!/usr/bin/env python3
"""Salva um estilo em BIOS e verifica o mesmo disco em UEFI pelo PS/2."""
import json
from pathlib import Path
import struct
import tempfile
import zlib

from check import CASES, OUT, ROOT, digest, require, run
from console_checks import changed, click, expect, move, send_key
from icon_checks import MODE, XS, Y, steady, verify_atlas
from personal_disk import create, header

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "estilo"
STYLE = "ESTILO espaco=1 todos=false fundo=2 cor=1 tema=0 vidro=60 superior=true"
VIOLET = (0x8A, 0x57, 0xF6)
TOP = 44 + 9 + 19


def validate_disk(raw):
    # Uma confirmação cria a geração 1. O restante da mídia continua intocado.
    meta = raw[512:1024]
    payload = raw[1024:2048]
    require(raw[:512] == header() and not any(raw[2048:]), "Escrita fora da primeira cópia")
    require(meta[:16] == b"GENESIS-STATE-V1", "Cabeçalho de perfil ausente")
    generation, size, checksum = struct.unpack_from("<QII", meta, 16)
    require((generation, size) == (1, 39), "Geração ou tamanho de perfil incorreto")
    require(zlib.crc32(meta[:508]) == int.from_bytes(meta[508:], "little")
            and zlib.crc32(payload) == checksum, "CRC do perfil incorreto")
    # Tema, cor, fundo, transparência, posição do Dock e brilho, em cada espaço.
    personal = bytes((0, 1, 2, 60, 1, 100))
    default = bytes((0, 0, 0, 60, 0, 100))
    expected = b"GNS-UI02\x04" + personal + default * 4
    require(payload == expected.ljust(1024, b"\0"), "Estilo gravado nos espaços incorretos")


def exercise(case, disk, previous=None):
    firmware = case[0].lower()
    folder = DEST / firmware
    folder.mkdir(parents=True, exist_ok=True)
    captures = {}
    clicks = []

    def script(send, tty, record, path, png, desktop):
        del tty, png
        start = record.stat().st_size
        x, y = MODE[0] // 2, MODE[1] // 2
        initial = desktop.tobytes()

        def key(code, marker):
            mark = record.stat().st_size
            send_key(send, code)
            expect(record, mark, marker + "\n")

        def hit(u, v, *markers):
            nonlocal x, y
            move(send, "x", u - x)
            move(send, "y", v - y)
            x, y = u, v
            mark = record.stat().st_size
            click(send)
            expect(record, mark, f"CLIQUE {x} {y}\n")
            for marker in markers:
                expect(record, mark, marker + "\n")
            clicks.append([x, y])

        def shot(label, ready):
            frame = steady(send, path, ready, label)
            frame.save(folder / (label + ".png"))
            captures[label] = digest(frame.tobytes())
            return frame

        def active(frame):
            # O indicador sob Ajustes deve mudar de posição e de cor.
            return frame.getpixel((XS[5], TOP + 24)) == VIOLET

        def save():
            expect(record, 0, "PERFIL lido bytes=0 claro=false contraste=false br=true\n")
            key("f6", "JANELA Ajustes")
            key("4", "CONFIG pagina=4")
            shot("aparencia", lambda frame: changed(frame, initial) > 250_000)
            # Janela de 970 × 568 em (27, 82). Estilo apenas do espaço Pessoal.
            hit(734, 451)  # Terceiro papel de parede
            hit(766, 310)  # Destaque violeta
            hit(910, 575)  # Dock na parte superior
            hit(895, 622, "PERFIL salvo bytes=39", STYLE)
            shot("estilo-salvo", active)
            key("esc", "FECHAR Ajustes")
            modified = shot("pessoal", lambda frame: not active(frame)
                            and changed(frame, initial) > 400_000)
            # Exigir as cores exatas do atlas nas áreas opacas. O centro
            # transparente do navegador muda com o papel de parede.
            atlas = (ROOT / "assets/icones.bin").read_bytes()
            verify_atlas(desktop, atlas)
            verify_atlas(modified, atlas, cy=TOP, previous_y=Y)

        def reopen():
            expect(record, 0, "PERFIL lido bytes=39 claro=false contraste=false br=true\n")
            require(digest(initial) == previous["capturas"]["pessoal"],
                    "O estilo do primeiro espaço não sobreviveu à reinicialização")
            key("f6", "JANELA Ajustes")
            shot("ajustes-reabertos", active)
            key("esc", "FECHAR Ajustes")
            shot("apos-ajustes", lambda frame: frame.tobytes() == initial)
            key("f7", "ESPACOS aberto=true")
            key("3", "ESPACO ativo=3 total=3")
            baseline = previous["pixels_rgb_sha256"]
            shot("jogos", lambda frame: digest(frame.tobytes()) == baseline)
            key("f7", "ESPACOS aberto=true")
            key("1", "ESPACO ativo=1 total=3")
            shot("pessoal-restaurado", lambda frame: frame.tobytes() == initial)

        try:
            if previous is None:
                save()
            else:
                reopen()
        finally:
            trace = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(trace, encoding="utf-8")
        require(not any(bad in trace for bad in ("DUPLO ", "PANIC", "ERRO", "falha ao salvar")),
                trace)
        require(trace.count("CLIQUE ") == len(clicks), trace)
        require(trace.count("PERFIL salvo ") == trace.count("ESTILO ") == int(previous is None),
                trace)

    result = run(ISO, case, folder, [], "normal", resolution=MODE, script=script,
                 personal=disk, attached=True)
    result.update(ensaio=firmware, capturas=captures, cliques=clicks, duplos_cliques=0)
    return result


def main():
    with tempfile.TemporaryDirectory(prefix="genesis-estilo-") as temp:
        disk = Path(temp) / "estilo.raw"
        create(disk)
        bios = exercise(CASES[0], disk)
        saved = disk.read_bytes()
        validate_disk(saved)
        uefi = exercise(CASES[1], disk, bios)
        require(disk.read_bytes() == saved, "A leitura do perfil em UEFI modificou o disco")
    report = dict(iso_sha256=digest(ISO.read_bytes()), testes=[bios, uefi],
                  perfil_sha256=digest(saved), estilo=STYLE, bytes_perfil=39)
    (DEST / "resultados.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("Estilo e Dock do espaço Pessoal restaurados em UEFI. Jogos manteve a mesa original.")


if __name__ == "__main__":
    main()
