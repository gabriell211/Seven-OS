#!/usr/bin/env bash
# Teste optativo em rede administrada com proxy HTTP e raiz adicional.
# A imagem do ensaio nunca substitui a ISO normal. Somente example.com:443.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CODEX_PROXY_CERT:?Indique a raiz PEM do laboratório}"
: "${HTTPS_PROXY:?Indique o proxy HTTP sem credenciais}"
umask 077
dest="${GENESIS_OUT:-out}/rede-publica"
mkdir -p "$dest"
work=$(mktemp -d -t genesis-web.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
export GENESIS_LAB_CA_DER="$work/ca.der"
openssl x509 -in "$CODEX_PROXY_CERT" -outform DER -out "$GENESIS_LAB_CA_DER"
GENESIS_LAB_FORWARD=$(python3 - <<'PY'
import os
import socket
from urllib.parse import urlsplit
a = urlsplit(os.environ["HTTPS_PROXY"])
if a.scheme != "http" or not a.hostname or a.username is not None or a.password is not None or a.path not in ("", "/") or a.query or a.fragment:
    raise SystemExit("Use um proxy HTTP sem credenciais nem caminho")
print(socket.gethostbyname(a.hostname) + ":" + str(a.port or 80))
PY
)
export GENESIS_LAB_FORWARD GENESIS_LAB_PROXY=10.0.2.92:8080
unset GENESIS_KERNEL
export CARGO_TARGET_DIR="$work/target"
GENESIS_INSTALLER=0 GENESIS_OUT="$work/build" bash tools/image.sh
cp "$work/build/SHA256SUMS" "$dest/imagem-temporaria.sha256"
python3 -B tools/network_checks.py --public --iso "$work/build/seven-genesis.iso"
