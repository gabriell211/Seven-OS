#!/usr/bin/env python3
"""Compila uma prova de conjuntos de API do Win64 e verifica a tabela de importações."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import re
from runpy import run_path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
COMPILER = run_path(str(HERE.parents[1] / "processos/build.py"))
IMPORTS = {
    "api-ms-win-core-processthreads-l1-1-0.dll": (
        "GetCurrentProcess", "GetCurrentProcessId", "GetCurrentThread", "GetCurrentThreadId",
        "GetProcessId", "GetThreadId"),
    "api-ms-win-core-profile-l1-1-0.dll": ("QueryPerformanceCounter", "QueryPerformanceFrequency"),
    "KERNEL32.dll": ("GetTickCount64", "GetTickCount", "GetSystemTimeAsFileTime", "GetLastError",
                     "OutputDebugStringW", "ExitProcess"),
}


def build(tmp, imports=IMPORTS, source=HERE / "relogio.c"):
    name = source.stem
    env = dict(os.environ, TMPDIR=str(tmp), LC_ALL="C", SOURCE_DATE_EPOCH="0")

    def call(*args):
        subprocess.run(args, cwd=tmp, env=env, check=True)

    root = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    link = [root / "lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld", "-flavor", "link"]
    libs = []
    for index, (dll, names) in enumerate(imports.items()):
        lib = f"api{index}"
        (tmp / f"{lib}.def").write_text(f"LIBRARY {dll}\nEXPORTS\n" + "\n".join(names) + "\n")
        call(*link, "/lib", "/machine:x64", f"/out:{lib}.lib", f"/def:{lib}.def")
        libs.append(f"{lib}.lib")

    call(*COMPILER["FLAGS"], "-mabi=ms", "-fPIE", "-finput-charset=UTF-8", "-nostdinc",
         "-c", source, "-o", f"{name}.o")
    obj = COMPILER["coff"](tmp / f"{name}.o", env)
    call(*link, "/nodefaultlib", "/entry:inicio", "/subsystem:console", "/machine:x64",
         "/timestamp:0", f"/out:{name}.exe", obj.name, *libs)
    target = tmp / f"{name}.exe"
    table = subprocess.check_output(["objdump", "-p", target], env=env, text=True)
    seen = {}
    for part in table.split("DLL Name: ")[1:]:
        dll, rows = part.split("\n", 1)
        if dll in seen:
            raise ValueError("Biblioteca repetida na IAT")
        seen[dll] = sorted(re.findall(r"\b[0-9a-f]{4}\s+([A-Za-z][A-Za-z0-9]+)\s*$",
                                      rows.split("\n\n", 1)[0], re.MULTILINE))
    if seen != {dll: sorted(names) for dll, names in imports.items()}:
        raise ValueError(f"Importações inesperadas na prova Win64 {seen}")
    return target.read_bytes()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compara os bytes sem substituir o EXE")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="win64-abi-") as work:
        binary = build(Path(work))
    output = HERE / "relogio.exe"
    if args.check:
        if binary != output.read_bytes():
            raise SystemExit("A prova Win64 em C diverge da recompilação")
    else:
        output.write_bytes(binary)
    print(sha256(binary).hexdigest(), output.name)
