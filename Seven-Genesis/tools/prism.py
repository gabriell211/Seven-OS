"""Compila as sete peças do símbolo para o instalador, sem alterar o SVG do sistema."""
import argparse
import hashlib
import io
from pathlib import Path
import struct
import subprocess
import xml.etree.ElementTree as ET

from PIL import Image


ROOT = Path(__file__).resolve().parents[1]
SVG = ROOT / "assets/icons/brand.svg"
ATLAS = ROOT / "assets/prisma.bin"
SIZE = 336
NS = "{http://www.w3.org/2000/svg}"


def tile(source, index, size):
    tree = ET.fromstring(source)
    parts = tree.find(NS + "g")
    arms = parts.findall(NS + "g")
    if len(arms) != 6 or len(parts) <= 6:
        raise ValueError("São necessárias as seis pontas e o núcleo do hexagrama")
    if index < 6:
        parts[:] = [arms[index]]
    elif index == 6:
        parts[:] = [part for part in parts if part not in arms]
    # Rasterização no host. A redução em RGBA pré-multiplicado preserva as
    # bordas claras e translúcidas das facetas mesmo no cabeçalho de 64 px.
    png = subprocess.run(
        ["inkscape", "--pipe", "--export-type=png", "--export-filename=-",
         "--export-area-page", "--export-background-opacity=0", f"--export-width={4 * size}"],
        input=ET.tostring(tree), capture_output=True, check=True,
    ).stdout
    pixels = Image.open(io.BytesIO(png)).convert("RGBA").resize((size, size), Image.Resampling.BOX)
    x, y, right, bottom = pixels.getbbox()
    # Bordas vazias para interpolar as peças sem acessar a próxima textura.
    return (x - 1, y - 1), pixels.crop((x - 1, y - 1, right + 1, bottom + 1))


def build():
    source = SVG.read_bytes()
    entries, pixels = bytearray(), bytearray()
    for idx in range(8):
        (x, y), part = tile(source, idx, SIZE if idx < 7 else 64)
        entries += struct.pack("<hhHHI", x, y, part.width, part.height, 8 * 12 + len(pixels))
        pixels += part.convert("RGBa").tobytes("raw", "BGRa")
    data = entries + pixels
    if len(data) > 512_000:
        raise ValueError("O atlas do instalador excede 500 KiB")
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Confere sem gravar")
    args = parser.parse_args()
    data = build()
    if args.check:
        if data != ATLAS.read_bytes():
            raise SystemExit("Atlas desatualizado")
    else:
        ATLAS.write_bytes(data)
    print(hashlib.sha256(data).hexdigest(), ATLAS.name, f"({len(data)} bytes)")
