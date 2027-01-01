#!/usr/bin/env python3
"""Salva o volume em BIOS e testa a leitura em UEFI no mesmo disco temporário."""
from array import array
import json
from pathlib import Path
import struct
import sys
import tempfile
import wave
import zlib

from check import CASES, OUT, digest, require, run
from console_checks import click, expect, move, send_key
from icon_checks import MODE, steady
from personal_disk import create, header

ISO = OUT / "seven-genesis.iso"
DEST = OUT / "audio_perfil"
REGION = (646, 490, 975, 553)


def validate_disk(raw):
    meta = raw[512:1024]
    data = raw[1024:2048]
    require(raw[:512] == header() and not any(raw[2048:]), "Escrita fora da cópia A")
    require(meta[:16] == b"GENESIS-STATE-V1", "Assinatura do registro incorreta")
    generation, length, checksum = struct.unpack_from("<QII", meta, 16)
    require((generation, length) == (1, 40), "Geração ou comprimento incorreto")
    require(zlib.crc32(meta[:508]) == int.from_bytes(meta[508:], "little")
            and zlib.crc32(data) == checksum, "CRC do perfil incorreto")
    # As cinco aparências devem continuar intactas. Volume no byte 39, sem nota.
    expected = b"GNS-UI03\x04" + bytes((0, 0, 0, 60, 0, 100)) * 5 + bytes([80])
    require(data == expected.ljust(1024, b"\0"), "Perfil de áudio diferente do solicitado")


def signal_peak(path):
    # O instante de início e os intervalos de silêncio variam com o QEMU.
    with wave.open(str(path), "rb") as stream:
        require((stream.getframerate(), stream.getnchannels(), stream.getsampwidth()) ==
                (48000, 2, 2), "Esperado PCM estéreo de 16 bits em 48 kHz")
        pcm = array("h", stream.readframes(stream.getnframes()))
        require(len(pcm) == 2 * stream.getnframes(), "Gravação PCM truncada")
    if sys.byteorder != "little":
        pcm.byteswap()
    require(pcm[::2] == pcm[1::2], "Sinal diferente nos dois canais")
    peak = max(map(abs, pcm), default=0)
    require(128 < peak < 32767, f"Áudio ausente ou saturado em {path.name}")
    return peak


def slider(frame, level):
    # O botão ocupa o centro da barra, entre as partes azul e cinza.
    x = 664 + 277 * level // 100
    return (frame.getpixel((x, 534)) == (255, 255, 255)
            and frame.getpixel((x - 12, 534)) == (8, 122, 255)
            and frame.getpixel((x + 12, 534)) == (71, 82, 112))


def exercise(case, disk, previous=None):
    name = case[0].lower()
    folder = DEST / name
    folder.mkdir(parents=True, exist_ok=True)
    wav = folder / "volume.wav"
    captures = {}
    regions = {}
    fresh = previous is None

    def script(send, tty, record, path, png, desktop):
        del tty, png, desktop
        start = record.stat().st_size

        def key(code, marker):
            mark = record.stat().st_size
            send_key(send, code)
            expect(record, mark, marker + "\n")

        def shot(label, volume):
            frame = steady(send, path, lambda pic: slider(pic, volume), label)
            frame.save(folder / (label + ".png"))
            captures[label] = digest(frame.tobytes())
            regions[label] = digest(frame.crop(REGION).tobytes())

        try:
            length = 0 if fresh else 40
            expect(record, 0, f"PERFIL lido bytes={length} claro=false contraste=false br=true\n")
            key("f6", "JANELA Ajustes")
            if fresh:
                shot("volume-40", 40)
                move(send, "x", 886 - MODE[0] // 2)
                move(send, "y", 534 - MODE[1] // 2)
                mark = record.stat().st_size
                click(send)
                for marker in ("CLIQUE 886 534", "PERFIL salvo bytes=40", "VOLUME 80"):
                    expect(record, mark, marker + "\n")
                key("0", "CONFIG pagina=0")  # Oculta o cursor sem acionar o áudio.
                shot("volume-80", 80)
                require(regions["volume-40"] != regions["volume-80"], "Barra inalterada")
            else:
                shot("volume-80", 80)
                require(regions["volume-80"] == previous["barras_sha256"]["volume-80"],
                        "A barra não foi restaurada antes do teste de som")
                key("v", "VOLUME 80")
                shot("apos-teste", 80)
                require(regions["apos-teste"] == regions["volume-80"], "A tecla V alterou o volume")
            key("esc", "FECHAR Ajustes")
        finally:
            trace = record.read_bytes()[start:].decode(errors="replace").replace("\r", "")
            (folder / "interacao.log").write_text(trace, encoding="utf-8")
        require(not any(bad in trace for bad in
                        ("DUPLO ", "PANIC", "ERRO", "falha ao salvar", "AUDIO indisponivel")), trace)
        require(trace.count("CLIQUE ") == trace.count("PERFIL salvo ") == int(fresh), trace)
        require([line for line in trace.splitlines() if line.startswith("VOLUME ")] ==
                ["VOLUME 80"], trace)

    result = run(ISO, case, folder, [], "normal", resolution=MODE, script=script,
                 personal=disk, attached=True, audio=wav)
    result.update(ensaio=name, capturas=captures, barras_sha256=regions, duplos_cliques=0,
                  audio_sha256=digest(wav.read_bytes()), pico_pcm=signal_peak(wav))
    return result


def main():
    with tempfile.TemporaryDirectory(prefix="genesis-volume-") as temp:
        disk = Path(temp) / "perfil.raw"
        create(disk)
        bios = exercise(CASES[0], disk)
        saved = disk.read_bytes()
        validate_disk(saved)
        uefi = exercise(CASES[1], disk, bios)
        require(disk.read_bytes() == saved, "O teste em UEFI regravou o perfil")
        require(abs(uefi["pico_pcm"] / bios["pico_pcm"] - 1) <= .05,
                "Amplitude do som divergente após a reinicialização")
    report = dict(iso_sha256=digest(ISO.read_bytes()), testes=[bios, uefi],
                  perfil_sha256=digest(saved), bytes_perfil=40, volume=80, recorte_xyxy=REGION)
    (DEST / "resultados.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("Volume de 80% restaurado em UEFI. Barra e sinal AC97 conferidos sem regravar o perfil.")


if __name__ == "__main__":
    main()
