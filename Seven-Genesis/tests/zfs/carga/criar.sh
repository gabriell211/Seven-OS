#!/usr/bin/env bash
# Execute a partir da raiz do Seven Genesis com o ambiente QEMU local.
# O primeiro argumento é uma execução concluída de tests/zfs/producer/create.py.
set -euo pipefail
root=$PWD
base=$(realpath -e "${1:?Informe o diretório de produção já compilado}")
out=$(realpath -m "${2:?Informe um diretório NOVO}")
[[ $EUID != 0 && "$out" != /dev && "$out" != /dev/* && "$out" =~ ^[-A-Za-z0-9_./+]+$ ]]
[[ -d "$base/guest/arquivos/Seven/Aplicativos" && -s "$base/guest/zfs.ko" ]]
mkdir -m 700 "$out"
cd "$out"
export TMPDIR=$PWD
mkdir -p base/usr/{bin,lib} zroot/usr
cp -a "$base/guest" .
cp -a "$base/base/boot" base/
cp -a "$base/base/usr/bin/cpio" base/usr/bin/
cp -a "$base/base/usr/lib/x86_64-linux-gnu" base/usr/lib/
cp -a "$base/zroot/usr/"{sbin,lib} zroot/usr/
cp "$root/tests/zfs/producer/"{env,vm,verify} .
mv guest/arquivos/Seven/Aplicativos originais
mkdir guest/arquivos/Seven/Aplicativos
python3 - "$root" <<'PY'
from pathlib import Path
import sys
root = Path(sys.argv[1])
target = Path("guest/arquivos/Seven/Aplicativos")
for system, ext in [("linux", "elf"), ("windows", "exe"), ("android", "apk")]:
    data = (root / "tests" / system / f"saida.{ext}").read_bytes()
    if ext == "elf":
        if not 0 < len(data) < 3 * 1024 * 1024:
            raise ValueError("Tamanho inesperado do ELF")
        # Evitar buracos ao gravar os blocos completos de preenchimento.
        data = data.ljust(3 * 1024 * 1024, b"A")
    for index in range(8):
        with (target / f"app{index}.{ext}").open("xb") as stream:
            stream.write(data)
PY
(cd guest/arquivos && sha256sum Pessoas/Gabriel/Documentos/nota.txt Seven/Aplicativos/app*.*) >guest/files.sha256
sed -e 's/-O compression=off/-O compression=off -O dedup=off/' \
    -e 's/zfs get compression,xattr/zfs get dedup,compression,xattr/' \
    "$root/tests/zfs/producer/init.guest" >guest/init
chmod 755 guest/init
(cd guest && find . -print0 | sort -z | ../base/usr/bin/cpio --null -o --format=newc --owner=0:0 --quiet | gzip -1) >guest.cpio.gz
bash vm genesis
bash verify
zstd -q -15 genesis.raw -o genesis.raw.zst
zstd -qdc genesis.raw.zst | cmp - genesis.raw
sha256sum genesis.raw >raw.sha256
python3 - <<'PY'
from pathlib import Path
import re

log = Path("genesis.log").read_text()
for prop in ("compression", "dedup"):
    if not re.search(r"^genesis\s+" + prop + r"\s+off\s+local\s*$", log, re.M):
        raise ValueError(f"Propriedade inesperada em {prop}")
blocks = Path("blocks.txt").read_text()
if "No leaks" not in blocks or not re.search(r"bp deduped:\s+0\b", blocks):
    raise ValueError("Alocação ZFS não conferida")
objects = Path("objects.txt").read_text()
offsets = set()
for i in range(8):
    name = f"/Seven/Aplicativos/app{i}.elf"
    body = objects.split("path\t" + name + "\n", 1)[1].split("\n\n", 1)[0]
    data = re.findall(r"\bL0\s+0:([0-9a-f]+):20000 20000L/20000P\b", body)
    if len(data) != 24 or len(set(data)) != 24 or offsets.intersection(data):
        raise ValueError(f"Blocos ausentes, repetidos ou comprimidos em {name}")
    offsets.update(data)
print(f"{len(offsets)} blocos de 128 KiB alocados em posições distintas para os ELF.")
PY
