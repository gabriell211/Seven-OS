#!/usr/bin/env python3
"""Monta as provas PE32+ em Linux x86-64, sem DLLs nem SDK da Microsoft."""

from pathlib import Path
from struct import pack_into, unpack_from
from subprocess import check_output, run
from tempfile import TemporaryDirectory

source = Path(__file__).resolve().parent
rustlib = Path(check_output(["rustc", "--print", "sysroot"], text=True).strip())
link = [rustlib / "lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld", "-flavor", "link"]


def convert_relocations(obj, offsets):
    # GNU objcopy preserva o número da relocação ELF R_X86_64_PC32 (2).
    # O mesmo endereçamento relativo a RIP em COFF é IMAGE_REL_AMD64_REL32 (4).
    data = bytearray(obj.read_bytes())
    reloc = unpack_from("<I", data, 20 + 24)[0]
    if data[20:25] != b".text" or unpack_from("<H", data, 20 + 32)[0] != len(offsets):
        raise ValueError("Formato de objeto inesperado. Verifique a versão do binutils.")
    for index, expected in enumerate(offsets, 1):
        offset, symbol, kind = unpack_from("<IIH", data, reloc)
        if offset != expected or symbol != index or kind not in (2, 4):
            raise ValueError("Relocação inesperada.")
        pack_into("<H", data, reloc + 8, 4)
        reloc += 10
    obj.write_bytes(data)


with TemporaryDirectory() as tmp:
    def build(*args):
        run(args, cwd=tmp, check=True)

    for lib in ("kernel32", "user32"):
        build(*link, "/lib", "/machine:x64", f"/out:{lib}.lib", f"/def:{source}/{lib}.def")
    for name, offsets in [
            ("prova", [14]), ("saida", [7, 13, 27]), ("normal", []),
            ("janela", [9, 16, 25, 33])]:

        build("as", "--64", source / f"{name}.s", "-o", f"{name}.o")
        build("objcopy", "-O", "pe-x86-64", f"{name}.o", f"{name}.obj")
        libs = []
        if offsets:
            convert_relocations(Path(tmp) / f"{name}.obj", offsets)
            libs.append("kernel32.lib")
        subsystem = "console"
        if name == "janela":
            libs.append("user32.lib")
            subsystem = "windows"
        build(*link, "/nodefaultlib", f"/entry:{name}", "/timestamp:0", f"/subsystem:{subsystem}",
              "/machine:x64", f"/out:{name}.exe", f"{name}.obj", *libs)
        (source / f"{name}.exe").write_bytes((Path(tmp) / f"{name}.exe").read_bytes())
