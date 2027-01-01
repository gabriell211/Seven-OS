#!/usr/bin/env python3
"""Recompila a amostra C++ de memória dinâmica com o mesmo conversor dos PE em C."""
import argparse
from build_unicode import build

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="só comparar os bytes compilados")
    build(parser.parse_args().check, heap=True)
