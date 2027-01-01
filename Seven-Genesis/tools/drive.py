"""Compila a unidade VirtIO em RGBA de 192 × 96 para o instalador."""
import argparse
import hashlib
import io
from pathlib import Path
import subprocess

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/drive.bin"


def build():
    png = subprocess.run(
        ["inkscape", "--pipe", "--export-type=png", "--export-filename=-",
         "--export-area-page", "--export-background-opacity=0", "--export-width=1536"],
        input=(ROOT / "assets/icons/drive.svg").read_bytes(),
        capture_output=True, check=True,
    ).stdout
    with Image.open(io.BytesIO(png)) as src:
        if src.size != (1536, 768):
            raise ValueError("A proporção do desenho deve ser 2 para 1")
        # RGBA usa alfa pré-multiplicado durante a redução no Pillow.
        img = src.convert("RGBA").resize((192, 96), Image.Resampling.LANCZOS)
    if not img.getbbox() or img.getpixel((0, 0))[3]:
        raise ValueError("O desenho deve ser visível e ter fundo transparente")
    return img.tobytes("raw", "RGBA")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Confere sem gravar")
    data = build()
    if parser.parse_args().check:
        if OUT.read_bytes() != data:
            raise SystemExit("Recompile o desenho da unidade VirtIO")
    else:
        OUT.write_bytes(data)
    print(hashlib.sha256(data).hexdigest(), OUT.name)
