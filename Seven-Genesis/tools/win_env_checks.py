#!/usr/bin/env python3
"""Verifica GS, TEB, PEB e identidade do EXE em duas VMs sem rede."""
from check import OUT
from win_checks import SOURCE, suite

if __name__ == "__main__":
    suite([("ambiente", 42, "Ambiente Win64 válido", 26)], OUT / "win64-ambiente",
          "build.py", source=SOURCE / "env")
