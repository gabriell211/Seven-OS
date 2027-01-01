#!/usr/bin/env python3
"""Confere os mesmos duplos cliques com outras entradas, sem mudar a ISO."""
import argparse
from pathlib import Path
import json
import subprocess
import tempfile
from check import OUT, ROOT, CASES, run, digest, require, compare

PROFILES = [
    ("normal", ["retorno=7 texto=Outro ELF", "retorno=37 texto=Sem texto",
                "retorno=35 texto=Outro APK"]),
    ("prova", ["retorno=42 texto=Seven Genesis", "retorno=42 texto=Sem texto",
               "retorno=42 texto=Sem texto"]),
    ("truncado", ["REJEITADO"] * 3)
]

def make_disk(folder, variant):
    disk = folder / "entrada.img"
    subprocess.run(["mformat","-C","-i",str(disk),"-T","32768","-H","0","-v","GENESIS","::"],check=True)
    blobs = {}
    for platform,ext in (("linux","elf"),("windows","exe"),("android","apk")):
        stem = "saida" if variant == "truncado" else variant
        data = (ROOT / "tests" / platform / f"{stem}.{ext}").read_bytes()
        if variant=="truncado":
            data = data[:32]
        item = folder / f"teste.{ext}"
        item.write_bytes(data)
        subprocess.run(["mcopy","-i",str(disk),str(item),f"::{variant.upper()}.{ext.upper()}"],check=True)
        blobs[ext]=digest(data)
    if variant == "normal":
        for platform,ext in (("linux","elf"),("windows","exe"),("android","apk")):
            sample = ROOT / "tests" / platform / f"saida.{ext}"
            subprocess.run(["mcopy","-i",str(disk),str(sample),f"::MENSAGEM.{ext.upper()}"],check=True)
            blobs["segunda_"+ext]=digest(sample.read_bytes())
    return disk,blobs

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--both", action="store_true", help="usa BIOS e UEFI com o mesmo disco IDE")
    both = parser.parse_args().both
    cases = [CASES[0]]
    if both:
        cases = [(fw, "pc", "virtio-vga", True, 256) for fw in ("BIOS", "UEFI")]
    base = OUT / ("disco-duplo" if both else "disco")
    iso=OUT/"seven-genesis.iso"
    evidence={"iso_sha256":digest(iso.read_bytes()),"testes":[]}
    for variant,answers in PROFILES:
        print("FAT16",variant,flush=True)
        dest = base / variant
        dest.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="genesis-files-") as tmp:
            disk,inputs=make_disk(Path(tmp),variant)
            before=digest(disk.read_bytes())
            checks=[f'DUPLO {ext} {answer}' for ext, answer in zip(("elf","exe","apk"),answers)]
            results = []
            for case in cases:
                info = run(iso, case, dest, checks, "extra", disk)
                require(digest(disk.read_bytes()) == before, "Imagem de entrada alterada")
                info.update(amostras_sha256=inputs, esperado=checks, perfil=variant,
                            disco_preservado=True, disco_sha256=before)
                results.append(info)
            if both:
                compare(results)
                for suffix in ("elf", "exe", "apk"):
                    shots = [digest((dest / f"{item['caso']}-{suffix}.png").read_bytes())
                             for item in results]
                    require(shots[0] == shots[1], f"Painel {suffix} divergente em {variant}")
            evidence["testes"].extend(results)
    (base / "resultados.json").write_text(json.dumps(evidence, indent=2, ensure_ascii=False)
                                           + "\n", encoding="utf-8")

if __name__=="__main__":
    main()
