#!/usr/bin/env python3
"""Reconstrói ISOs temporárias, testa cada tamanho no QEMU e conserva as provas."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile

from check import CASES, OUT, QEMU, ROOT, SIZES, compare, digest, run

# Modos adicionais comuns ao SeaBIOS e ao OVMF do laboratório.
DEFAULTS = ("800x600", "1280x720", "1280x800")


def verify(mode, dest, jobs):
    width, height = map(int, mode.split("x"))
    evidence = dest / mode
    evidence.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="genesis-video-") as tmp:
        build = Path(tmp)
        env = dict(os.environ, GENESIS_OUT=str(build), GENESIS_RESOLUTION=mode)
        subprocess.run(["bash", "tools/image.sh"], env=env, cwd=ROOT, check=True)
        iso = build / "seven-genesis.iso"

        def boot(case):
            return run(iso, case, evidence, [], "normal", resolution=(width, height))

        with ThreadPoolExecutor(max_workers=jobs) as pool:
            cases = list(pool.map(boot, CASES))
        compare(cases)
        info = dict(resolucao=mode, iso_sha256=digest(iso.read_bytes()),
                    kernel_sha256=digest((build / "genesis.elf").read_bytes()),
                    testes=cases)
    (evidence / "resultados.json").write_text(
        json.dumps(info, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=OUT / "resolucoes")
    parser.add_argument("--resolution", action="append", choices=SIZES,
                        help="modo a verificar, repetível")
    parser.add_argument("--jobs", type=int, default=2, choices=range(1, len(CASES)+1),
                        help="quantidade máxima de VMs simultâneas")
    args = parser.parse_args()
    modes = list(dict.fromkeys(args.resolution or DEFAULTS))
    report = dict(qemu=subprocess.check_output([QEMU, "--version"], text=True).splitlines()[0],
                  cpu="qemu64", vcpus=1, acelerador="TCG", rede=False,
                  modos=[verify(mode,args.out,args.jobs) for mode in modes])
    (args.out / "resultados.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(len(CASES)*len(modes), "inicializações validadas em", ", ".join(modes))


if __name__ == "__main__":
    main()
