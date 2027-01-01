#!/usr/bin/env python3
"""Mede alocações e leituras de setor pelo código real do leitor ZFS.

Uso na raiz do Genesis, com Cargo preparado para trabalhar sem rede.

    python3 -B tools/zfs_bench.py > medidas.json
    python3 -B tools/zfs_bench.py --fonte src --disco outro.raw > medidas.json

A fonte alternativa deve conter zfs.rs e a pasta zfs. A entrada opcional é
um vdev de referência de 128 MiB com os mesmos arquivos, sem GPT.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / "tests/zfs"
COLUMNS = (
    "inicio_bytes", "pico_bytes", "fim_bytes", "pedidos_bytes",
    "pedidos", "maior_pedido_bytes", "leituras", "repetidas",
)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def build(tmp, source):
    # Pacote isolado, sem build.rs do kernel. Compila os mesmos arquivos do
    # leitor, o mesmo perfil de otimização e as dependências de Cargo.lock.
    src = tmp / "src"
    (src / "zfs").mkdir(parents=True)
    shutil.copyfile(ROOT / "Cargo.toml", tmp / "Cargo.toml")
    shutil.copyfile(ROOT / "Cargo.lock", tmp / "Cargo.lock")
    for name in ("tests", "boot", "assets"):
        (tmp / name).symlink_to(ROOT / name, target_is_directory=True)
    shutil.copyfile(Path(__file__).with_suffix(".rs"), src / "main.rs")
    modules = [source / "zfs.rs", *sorted((source / "zfs").glob("*.rs"))]
    for path in modules:
        shutil.copyfile(path, src / path.relative_to(source))
    page_limit = re.search(r"^pub const PAGES: usize = [0-9]+;$",
                           (ROOT / "src/apps.rs").read_text(), re.M)
    if not page_limit:
        raise ValueError("Limite de aplicativos não encontrado")
    (src / "limites.rs").write_text(page_limit.group() + "\n")
    args = ["cargo", "rustc", "--offline", "--locked", "--release",
            "--manifest-path", tmp / "Cargo.toml", "--target-dir", tmp / "target",
            "--", "--cfg", "test", "--check-cfg=cfg(por_demanda)"]
    modes = ["integral"]
    if re.search(r"\bpub fn index\s*\(", (src / "zfs.rs").read_text()):
        modes.append("demanda")
        args.extend(["--cfg", "por_demanda"])
    subprocess.run(args, cwd=ROOT, check=True)
    provenance = {str(p.relative_to(tmp)): digest(p)
                  for p in [tmp / "Cargo.lock", tmp / "Cargo.toml", *sorted(src.rglob("*.rs"))]}
    return tmp / "target/release/seven-genesis", modes, provenance


def run(executable, disk, mode, repeats):
    result = None
    for _ in range(repeats):
        data = subprocess.check_output([executable, disk, mode], text=True)
        if result is not None and result != data:
            raise ValueError("Contadores divergentes entre processos")
        result = data
    phases = {}
    for line in result.splitlines():
        name, *values = line.split("\t")
        phases[name] = dict(zip(COLUMNS, map(int, values), strict=True))
    if next(reversed(phases.values()))["fim_bytes"]:
        raise ValueError("Heap não foi liberado ao final do ensaio")
    totals = {k: sum(row[k] for row in phases.values())
              for k in ("pedidos_bytes", "pedidos", "leituras", "repetidas")}
    totals["pico_bytes"] = max(row["pico_bytes"] for row in phases.values())
    totals["residual_bytes"] = next(reversed(phases.values()))["fim_bytes"]
    totals["bytes_lidos"] = 512 * totals["leituras"]
    if mode == "demanda":
        totals["indice_residente_bytes"] = phases["liberar_volume"]["fim_bytes"]
        totals["leituras_antes_do_clique"] = phases["abertura"]["leituras"] + phases["indice"]["leituras"]
    return dict(total=totals, etapas=phases)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fonte", type=Path, default=ROOT / "src")
    parser.add_argument("--disco", type=Path, action="append", default=[],
                        help="Acrescentar outro volume de referência descompactado")
    parser.add_argument("--repeticoes", type=int, default=3)
    args = parser.parse_args()
    if not 1 <= args.repeticoes <= 100:
        parser.error("Use entre 1 e 100 repetições")
    with tempfile.TemporaryDirectory(prefix="genesis-zfs-") as work:
        tmp = Path(work)
        raw = tmp / "genesis.raw"
        subprocess.run(["zstd", "-dq", REF / "genesis.raw.zst", "-o", raw], check=True)
        if digest(raw) != (REF / "raw.sha256").read_text().split()[0]:
            raise ValueError("O volume de referência diverge do manifesto")
        binary, modes, provenance = build(tmp, args.fonte)
        sizes = {ext: (ROOT / "tests" / platform / f"saida.{ext}").stat().st_size
                 for ext, platform in [("elf", "linux"), ("exe", "windows"), ("apk", "android")]}
        rows = []
        for disk in [raw, *args.disco]:
            if not disk.is_file() or disk.stat().st_size != 128 * 1024 * 1024:
                raise ValueError("Use um arquivo de referência de 128 MiB")
            before = digest(disk)
            row = dict(sha256=before)
            for mode in modes:
                row[mode] = run(binary, disk, mode, args.repeticoes)
            if digest(disk) != before:
                raise ValueError("Volume modificado durante a execução")
            rows.append(row)
        result = dict(
            rustc=subprocess.check_output(["rustc", "--version"], cwd=ROOT, text=True).strip(),
            fontes_sha256=provenance, repeticoes_identicas=args.repeticoes,
            metodo=[
                "Cada modo abre o volume em processo novo. As três amostras são comparadas byte a byte.",
                "Pico, início e fim usam bytes vivos solicitados ao alocador do host. O pico inclui a base de cada etapa.",
                "Cada realocação bem-sucedida é um pedido do tamanho novo no lugar do anterior.",
                "No integral os destinos dos três apps ficam à parte. Em demanda o Vec de cada arquivo integra o pico e é liberado antes do próximo.",
                "Leituras de setores de 512 bytes na interface Disk. Uma repetição reutiliza um endereço já lido em qualquer etapa do processo.",
                "Exclui pilha, páginas do SO, arredondamento, GPT, transporte da VM e buffers da instrumentação. Não mede RAM total nem tempo.",
            ],
            aplicativos_bytes=sizes, destinos_integral_bytes=sum(sizes.values()),
            destinos_integral_paginas_bytes=sum((n+4095)//4096*4096 for n in sizes.values()),
            volumes=rows,
        )
        print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
