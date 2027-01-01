#!/usr/bin/env python3
"""Recompila a prova TEB/PEB e confere os contratos de importação."""
import argparse
from hashlib import sha256
from pathlib import Path
from runpy import run_path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
build = run_path(str(HERE.parent / "abi/build.py"))["build"]
IMPORTS = {
    "api-ms-win-core-processenvironment-l1-1-0.dll": ("GetCommandLineA", "GetCommandLineW",
        "GetEnvironmentVariableA", "GetEnvironmentVariableW", "SetEnvironmentVariableA",
        "SetEnvironmentVariableW", "ExpandEnvironmentStringsA", "ExpandEnvironmentStringsW"),
    "api-ms-win-core-libraryloader-l1-1-0.dll": (
        "GetModuleHandleA", "GetModuleHandleW", "GetModuleFileNameA", "GetModuleFileNameW"),
    "KERNEL32.dll": ("GetCurrentProcessId", "GetCurrentThreadId", "GetProcessHeap",
                     "GetLastError", "SetLastError", "OutputDebugStringW", "ExitProcess"),
}

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="win64-env-") as work:
        binary = build(Path(work), IMPORTS, HERE / "ambiente.c")
    output = HERE / "ambiente.exe"
    if args.check:
        if output.read_bytes() != binary:
            raise SystemExit("O teste do ambiente Win64 diverge da recompilação")
    else:
        output.write_bytes(binary)
    print(sha256(binary).hexdigest(), output.name)
