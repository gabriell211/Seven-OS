"""Monta os objetos ELF oficiais que o build.rs de ring não seleciona para target_os=none."""
import hashlib
import io
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib


def main():
    # Obter os fontes do mesmo pacote validado por Cargo sem modificar seu cache.
    lock = tomllib.loads(Path("Cargo.lock").read_text())
    ring, = [p for p in lock["package"] if p["name"] == "ring"]
    name = "ring-" + ring["version"]
    cache = Path(os.environ["CARGO_HOME"]) / "registry/cache"
    for archive in sorted(cache.glob(f"*/{name}.crate")):
        data = archive.read_bytes()
        if hashlib.sha256(data).hexdigest() == ring["checksum"]:
            break
    else:
        raise SystemExit(f"Pacote {name} ausente ou inválido. Execute cargo fetch --locked.")
    out = Path(os.environ["OUT_DIR"])
    with tempfile.TemporaryDirectory(dir=out) as scratch:
        root = Path(scratch) / name
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as files:
            for entry in files:
                if entry.isfile() and entry.name.startswith((name+"/include/", name+"/pregenerated/")):
                    files.extract(entry, scratch, filter="data")
        asm = root / "pregenerated"
        sources = sorted(asm.glob("*x86_64*elf.S"))
        if not sources:
            raise SystemExit("Sem objetos ELF x86-64 para ring")
        for src in sources:
            obj = out / src.with_suffix(".o").name
            subprocess.run([os.getenv("GENESIS_CC", "gcc"), "-m64", "-mno-red-zone",
                            "-ffreestanding", "-fno-pie", "-mcmodel=kernel",
                            "-I", root/"include", "-I", asm, "-c", src, "-o", obj], check=True)
            print(f"cargo:rustc-link-arg={obj}")


if __name__ == "__main__":
    main()
