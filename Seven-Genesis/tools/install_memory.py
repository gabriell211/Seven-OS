#!/usr/bin/env python3
"""Instala e reinicia o mesmo disco em UEFI com 128 MiB nos dois chipsets."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from check import OUT, digest, require
from install_checks import ISO, SYSTEM, install, restart
from personal_disk import create


def main():
    result = dict(iso_sha256=digest(ISO.read_bytes()), sistema_sha256=digest(SYSTEM.read_bytes()),
                  testes=[])
    base = OUT / "instalacao-128"
    for machine in ("pc", "q35"):
        case = ("UEFI", machine, "virtio-vga", True, 128)
        dest = base / machine
        with TemporaryDirectory(prefix="genesis-128-") as tmp:
            disk = Path(tmp) / "destino.raw"
            create(disk, install=True)
            rows = [install(case, disk, "uefi", dest),
                    restart(case, disk, True, dest), restart(case, disk, False, dest)]
            require(rows[0]["depois_sha256"] == rows[1]["antes_sha256"]
                    and rows[1]["depois_sha256"] == rows[2]["antes_sha256"]
                    and rows[2]["antes_sha256"] == rows[2]["depois_sha256"], machine)
            result["testes"].extend(rows)
    result["evidencias_sha256"] = {str(p.relative_to(base)): digest(p.read_bytes())
                                   for p in sorted(base.glob("*/*/*")) if p.is_file()}
    (base / "resultados.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n",
                                          encoding="utf-8")
    print("Instalação, gravação e leitura após reinício sem CD passaram em UEFI com 128 MiB.")


if __name__ == "__main__":
    main()
