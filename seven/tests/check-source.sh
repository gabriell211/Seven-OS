#!/usr/bin/env bash
set -Eeuo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
python3 - <<'PY'
from pathlib import Path
import subprocess

for path in Path("seven").rglob("*"):
    if not path.is_file():
        continue
    data = path.read_bytes()
    if data.startswith((b"#!/bin/sh", b"#!/bin/busybox sh")):
        subprocess.run(["dash", "-n", path], check=True)
    elif data.startswith((b"#!/bin/bash", b"#!/usr/bin/env bash")):
        subprocess.run(["bash", "-n", path], check=True)
    elif path.suffix == ".py":
        compile(data, str(path), "exec")
PY
bash seven/tests/test-seven-install.sh
bash seven/tests/test-seven-win.sh
python3 seven/tests/test-seven-mail.py
python3 seven/tests/test-seven-catalog.py
python3 seven/tests/test-seven-discord.py
python3 seven/tests/test-seven-desk.py
python3 seven/tests/test-seven-steam.py
python3 seven/tests/test-seven-guard.py
python3 seven/tests/test-guard-av.py
bash seven/tests/test-boot-checks.sh
bash seven/tests/test-runtime-data.sh
