#!/usr/bin/env python3
"""Reproduz dois PE32+ próprios, sem usar o SDK nem binários da Microsoft."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
from runpy import run_path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
# O teste de processos do Genesis já converte objetos x86-64 do GNU para COFF.
TOOLCHAIN = run_path(str(HERE.parent / "processos/build.py"))


def build(check, *, heap=False):
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    linker = Path(sysroot) / "lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
    link = [linker, "-flavor", "link"]
    with TemporaryDirectory(prefix="genesis-win-") as tmp:
        env = dict(os.environ, TMPDIR=tmp, LC_ALL="C", SOURCE_DATE_EPOCH="0")

        def run(*args):
            subprocess.run(args, cwd=tmp, env=env, check=True)

        for lib in ("kernel32", "user32"):
            run(*link, "/lib", "/machine:x64", f"/out:{lib}.lib", f"/def:{HERE}/{lib}.def")
        programs = [("dialogo", "windows"), ("console", "console")]
        flags = TOOLCHAIN["FLAGS"]
        extension = "c"
        if heap:
            programs = [("heap", "console")]
            flags = ["g++", "-std=c++17", "-fno-exceptions", "-fno-rtti",
                     *(s for s in flags[1:] if not s.startswith("-std="))]
            extension = "cpp"
        for name, subsystem in programs:
            run(*flags, "-mabi=ms", "-fPIE", "-finput-charset=UTF-8",
                "-c", HERE / f"{name}.{extension}", "-o", f"{name}.o")
            obj = TOOLCHAIN["coff"](Path(tmp) / f"{name}.o", env)
            run(*link, "/nodefaultlib", "/entry:inicio", f"/subsystem:{subsystem}",
                "/timestamp:0", "/machine:x64", f"/out:{name}.exe", obj.name,
                "kernel32.lib", "user32.lib")
            dest = HERE / f"{name}.exe"
            code = (Path(tmp) / dest.name).read_bytes()
            if check:
                if dest.read_bytes() != code:
                    raise RuntimeError(f"Amostra divergente da recompilação de {dest.name}")
            else:
                dest.write_bytes(code)
            print(sha256(code).hexdigest(), dest.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="só comparar os bytes compilados")
    build(parser.parse_args().check)
