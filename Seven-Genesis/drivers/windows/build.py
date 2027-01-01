#!/usr/bin/env python3
"""Gera diagnósticos PE32+ Native sem baixar DLLs, SDK ou drivers."""

import argparse
import hashlib
from pathlib import Path
from struct import pack_into, unpack_from
from subprocess import check_output, run
from tempfile import TemporaryDirectory

SOURCE = Path(__file__).resolve().parent
NAMES = {"service", "__imp_KeGetCurrentIrql", "__imp_HalGetBusDataByOffset",
         "__imp_RtlInitUnicodeString", "__imp_RtlEqualUnicodeString"}


def relocations(path):
    records = {}
    for line in check_output(["objdump", "-r", path], text=True).splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[1].startswith(("R_", "IMAGE_REL_")):
            offset = int(fields[0], 16)
            if offset in records:
                raise ValueError("Duas realocações com o mesmo endereço")
            records[offset] = fields[1:]
    return records


def relative_calls(elf, coff):
    # A instrução endereça o fim do deslocamento de 4 bytes via RIP.
    # objcopy conserva o valor 2 do ELF. No COFF a operação REL32 é 4.
    original, converted = relocations(elf), relocations(coff)
    data = bytearray(coff.read_bytes())
    start, cursor = unpack_from("<II", data, 20 + 20)
    count, = unpack_from("<H", data, 20 + 32)
    if data[20:25] != b".text" or count != len(original) or original.keys() != converted.keys():
        raise ValueError("Layout de objeto inesperado")
    names = set()
    for _ in range(count):
        offset, symbol, kind = unpack_from("<IIH", data, cursor)
        relocation, name = converted[offset]
        if (kind not in (2, 4) or not symbol or name not in NAMES
                or relocation not in {"IMAGE_REL_AMD64_ADDR32", "IMAGE_REL_AMD64_REL32"}
                or original[offset] != ["R_X86_64_PC32", name + "-0x0000000000000004"]
                or data[start + offset:start + offset + 4] != bytes(4)):
            raise ValueError("Realocação inesperada")
        names.add(name)
        pack_into("<H", data, cursor + 8, 4)
        cursor += 10
    if names != NAMES:
        raise ValueError("Símbolos inesperados")
    coff.write_bytes(data)


PROBES = (
    ("SevenEdu.sys", "edu.c", ("gcc", "-std=c11")),
    ("SevenVideo.sys", "video.cpp", ("g++", "-std=c++17", "-fno-exceptions", "-fno-rtti")),
)


def compile_sys(tmp, name, source, compiler):
    def build(*args):
        run(args, cwd=tmp, check=True)

    rustlib = Path(check_output(["rustc", "--print", "sysroot"], text=True).strip())
    link = [rustlib / "lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld", "-flavor", "link"]
    for lib in ("ntoskrnl", "hal"):
        build(*link, "/lib", "/machine:x64", f"/out:{lib}.lib", f"/def:{SOURCE}/{lib}.def")
    build(*compiler, "-nostdinc", "-Wall", "-Wextra", "-Werror", "-Os", "-m64", "-march=x86-64",
          "-mabi=ms", "-mno-red-zone", "-fshort-wchar", "-fno-ident", "-fno-stack-protector",
          "-fno-asynchronous-unwind-tables", "-ffreestanding", "-fPIE",
          "-c", SOURCE / source, "-o", "probe.o")
    build("objcopy", "-R", ".note.GNU-stack", "-O", "pe-x86-64", "probe.o", "probe.obj")
    relative_calls(tmp / "probe.o", tmp / "probe.obj")
    build(*link, "/nodefaultlib", "/entry:DriverEntry", "/machine:x64", "/timestamp:0",
          "/base:0x140000000", "/subsystem:native", "/driver", "/fixed", "/release",
          f"/out:{name}", "probe.obj", "ntoskrnl.lib", "hal.lib")
    return (tmp / name).read_bytes()


def exercise(tmp, video):
    # Mesmo objeto ELF anterior à conversão para COFF. Nenhum .sys do disco
    # é mapeado ou executado no host.
    flags = ["-DVIDEO"] if video else []
    run(["gcc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-Os", "-m64", "-mabi=ms",
         "-fshort-wchar", "-ffreestanding", "-nostdinc", *flags, SOURCE / "check.c", "probe.o",
         "-o", "exercise"], check=True, cwd=tmp)
    code = run([tmp / "exercise"], cwd=tmp).returncode
    if code:
        raise SystemExit(f"Falha na prova de lógica em check.c, código ou linha {code}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compara todos os bytes sem gravar")
    parser.add_argument("--test", action="store_true", help="testa com uma HAL simulada no host")
    args = parser.parse_args()
    for name, source, compiler in PROBES:
        with TemporaryDirectory() as temp:
            payload = compile_sys(Path(temp), name, source, compiler)
            if args.test:
                exercise(Path(temp), name == "SevenVideo.sys")
        output = SOURCE / name
        if args.check:
            if payload != output.read_bytes():
                raise SystemExit(f"O diagnóstico gerado diverge de {output.name}")
        else:
            output.write_bytes(payload)
        print(hashlib.sha256(payload).hexdigest(), output.name)
