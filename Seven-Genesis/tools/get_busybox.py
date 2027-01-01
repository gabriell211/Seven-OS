#!/usr/bin/env python3
"""Obtém dois ELF oficiais do Alpine em ambiente local. Não executa os programas."""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
import io
from pathlib import Path
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory
import zlib


DEST = Path(__file__).resolve().parents[1] / ".local" / "elf12"
KEY = "alpine-devel@lists.alpinelinux.org-6165ee59.rsa.pub"
KEY_SHA256 = "207e4696d3c05f7cb05966aee557307151f1f00217af4143c1bcaf33b8df733f"
# Consulta em 31/12/2026 UTC. O latest-stable então informado pelo Alpine
# era v3.25, x86_64, BusyBox 1.38.0-r13 (PIE). O ET_EXEC é só para regressão.
# Ramo, versão, nome local, SHA-256 do pacote e do binário, bytes e e_type.
BUILDS = {
    "exec": (
        "v3.22", "1.37.0-r24", "busybox",
        "df999906665ef6e59baf870715fc8a19bd350788ba016747f726f29ed3040f22",
        "5493562116f854d59f948e56c16f747a57dd9c8f6382e02015dfb79b0f5f86a9",
        1034152, 2,
    ),
    "pie": (
        "v3.25", "1.38.0-r13", "busybox-pie",
        "5822fd18865b838db1b7a803084e9c54c72055d6d471d2482ac2444315a6a41d",
        "d8183ca90f7fa4baec8cdb03f1922fd4926d618c56748a68f956ec56d74e0342",
        1046880, 3,
    ),
}


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def save(path, data):
    """Não substitui dados locais, mesmo se uma versão divergente já existir."""
    if path.exists():
        require(path.read_bytes() == data, f"Conteúdo local divergente em {path}")
    else:
        with path.open("xb") as f:
            f.write(data)
        path.chmod(0o600)


def download(url, limit=1048576):
    return subprocess.check_output([
        "curl", "--proto", "=https", "--proto-redir", "=https", "-fsSL",
        "--max-time", "60", "--max-filesize", str(limit), url,
    ])


def check_latest():
    """Uma alteração no ramo estável exige nova revisão e novos hashes."""
    root = "https://dl-cdn.alpinelinux.org/alpine/latest-stable/"
    releases = download(root + "releases/x86_64/latest-releases.yaml").decode()
    found = set(re.findall(r"^  branch: (v[0-9]+[.][0-9]+)$", releases, re.M))
    files = download(root + "main/x86_64/", 8 * 1024 * 1024).decode()
    names = set(re.findall(r'href="(busybox-static-[^"]+[.]apk)"', files))
    branch, version, _, expected, *_ = BUILDS["pie"]
    filename = f"busybox-static-{version}.apk"
    print(datetime.now(timezone.utc).isoformat(), "latest-stable", sorted(found), sorted(names))
    require(found == {branch} and names == {filename},
            "A versão estável mudou. Confira a procedência e atualize a prova antes de usá-la.")
    require(sha256(download(root + "main/x86_64/" + filename)).hexdigest() == expected,
            "O pacote da versão estável diverge do arquivo fixado.")


def fetch(url, digest, offline):
    file = DEST / url.rsplit("/", 1)[1]
    if file.is_file():
        data = file.read_bytes()
    else:
        require(not offline, f"Faltou {file} no cache local")
        data = download(url)
    require(sha256(data).hexdigest() == digest, f"SHA-256 divergente em {url}")
    save(file, data)
    return data


def member(block, path):
    """Lê só uma entrada regular de nome exato, sem extrair caminhos do TAR."""
    with tarfile.open(fileobj=io.BytesIO(block), mode="r:") as archive:
        found = [m for m in archive if m.name == path]
        require(len(found) == 1 and found[0].isreg(), f"Entrada inválida em {path}")
        return archive.extractfile(found[0]).read()


def verify(package, public_key, version):
    # O formato APK v2 tem três membros gzip consecutivos. A assinatura
    # RSA/SHA-1 original cobre o bloco de controle ainda comprimido.
    blocks = []
    for _ in range(3):
        dec = zlib.decompressobj(wbits=31)
        plain = dec.decompress(package, 2 * 1024 * 1024)
        require(dec.eof, "Membro gzip incompleto ou fora do limite")
        blocks.append((package[:len(package) - len(dec.unused_data)], plain))
        package = dec.unused_data
    require(not package, "Dados excedentes no pacote")
    sig = member(blocks[0][1], ".SIGN.RSA." + KEY)
    with TemporaryDirectory(prefix="genesis-alpine-") as tmp:
        pub = Path(tmp) / "key.pem"
        signature = Path(tmp) / "signature"
        pub.write_bytes(public_key)
        signature.write_bytes(sig)
        subprocess.run(["openssl", "dgst", "-sha1", "-verify", pub,
                        "-signature", signature], input=blocks[1][0], check=True)
    info = member(blocks[1][1], ".PKGINFO").decode().splitlines()
    for field, value in (
        ("pkgname", "busybox-static"), ("pkgver", version),
        ("arch", "x86_64"), ("license", "GPL-2.0-only"),
        ("datahash", sha256(blocks[2][0]).hexdigest()),
    ):
        entries = [line for line in info if line.startswith(field + " = ")]
        require(entries == [f"{field} = {value}"], f"Campo inválido em .PKGINFO, {field}")
    return member(blocks[2][1], "bin/busybox.static")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--variant", choices=["exec", "pie", "both"], default="both")
    ap.add_argument("--offline", action="store_true", help="usa só a chave e pacotes guardados")
    ap.add_argument("--check", action="store_true", help="compara com os ELF existentes sem baixar")
    ap.add_argument("--verify-current", action="store_true",
                    help="confere a versão PIE com o latest-stable atual via HTTPS")
    args = ap.parse_args()
    offline = args.offline or args.check
    if args.verify_current:
        if offline or args.variant == "exec":
            ap.error("--verify-current exige internet e a variante pie ou both")
        check_latest()
    if not offline:
        DEST.mkdir(parents=True, exist_ok=True)
    key = fetch("https://alpinelinux.org/keys/" + KEY, KEY_SHA256, offline)
    for mode in ("pie", "exec"):
        branch, version, local, archive_hash, elf_hash, size, kind = BUILDS[mode]
        if args.variant not in ("both", mode):
            continue
        url = f"https://dl-cdn.alpinelinux.org/alpine/{branch}/main/x86_64/busybox-static-{version}.apk"
        payload = verify(fetch(url, archive_hash, offline), key, version)
        require(len(payload) == size and sha256(payload).hexdigest() == elf_hash, f"ELF divergente em {mode}")
        require(payload[:7] == b"\x7fELF\x02\x01\x01" and
                payload[16:20] == bytes([kind, 0, 62, 0]), "Formato ELF inesperado")
        destination = DEST / local
        require(not args.check or destination.is_file(), f"Faltou {destination}")
        save(destination, payload)
        print("Referência estável em 31/12/2026" if mode == "pie" else "Regressão",
              branch, version, elf_hash, destination, flush=True)


if __name__ == "__main__":
    main()
