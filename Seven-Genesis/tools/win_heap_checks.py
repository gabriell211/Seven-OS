#!/usr/bin/env python3
"""Valida alocação dinâmica Win64 e saída Unicode do mesmo bloco em um EXE C++."""
from check import OUT
from win_checks import suite

# 1 GetProcessHeap, 2 HeapAlloc, 3 HeapSize, 1 HeapReAlloc, 2 HeapFree,
# 1 GetStdHandle, 1 WriteConsoleW e 1 ExitProcess.
PROGRAMS = [("heap", 0, "Memória C++ verificada", 12)]

if __name__ == "__main__":
    suite(PROGRAMS, OUT / "win64-heap", "build_heap.py")
