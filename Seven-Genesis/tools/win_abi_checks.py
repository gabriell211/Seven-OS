#!/usr/bin/env python3
"""Executa o teste dos IDs e relógios Win64 em BIOS e UEFI, sem rede."""

from check import OUT
from win_checks import SOURCE, suite

# Dez consultas de identidade e erro, sete de tempo, texto e encerramento.
# check.run fixa o RTC em 2026-12-30T10:07:00 UTC, o minuto aceito pelo EXE.
PROGRAMS = [("relogio", 42, "Relógio e IDs válidos", 19)]

if __name__ == "__main__":
    suite(PROGRAMS, OUT / "win64-abi", "build.py", source=SOURCE / "abi")
