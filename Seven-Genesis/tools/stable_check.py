#!/usr/bin/env python3
"""Confere Rust, dependências diretas do Genesis e BusyBox nos canais estáveis oficiais."""
import argparse
from datetime import date, datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import NamedTemporaryFile
import tomllib

if __package__:
    from . import get_busybox
else:
    import get_busybox

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = "https://static.rust-lang.org/dist/channel-rust-stable.toml"
ALPINE = "https://dl-cdn.alpinelinux.org/alpine/latest-stable/"
VERSION = r"[0-9]+\.[0-9]+\.[0-9]+"
DIRECT = {"encoding_rs", "getrandom", "linked_list_allocator", "ring", "rustls", "smoltcp", "webpki-roots"}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def check_rust(manifest, checksum, toolchain, verbose):
    """Validação isolada de bytes baixados, configuração do projeto e saída de rustc -Vv."""
    digest = sha256(manifest).hexdigest()
    if not re.fullmatch(digest + r" +channel-rust-stable\.toml\n?", checksum.decode("ascii")):
        raise ValueError("SHA-256 do manifesto Rust divergente ou arquivo .sha256 inválido.")
    data = tomllib.loads(manifest.decode("utf-8"))
    channel = tomllib.loads(toolchain.decode("utf-8")).get("toolchain", {}).get("channel")
    if not isinstance(channel, str) or not re.fullmatch(VERSION, channel):
        raise ValueError("Fixe uma versão estável exata em [toolchain].channel de rust-toolchain.toml.")
    fields = {}
    for name in ("release", "commit-hash", "host"):
        found = re.findall(r"^" + name + r": (\S+)$", verbose, re.M)
        if len(found) != 1:
            raise ValueError(f"Campo {name} ausente ou duplicado em rustc -Vv.")
        fields[name] = found[0]
    local, host = fields["release"], fields["host"]
    if not re.fullmatch(VERSION, local) or not verbose.startswith(f"rustc {local} "):
        raise ValueError(f"rustc -Vv não identificou um compilador estável válido ({local}).")
    if data.get("manifest-version") != "2":
        raise ValueError("Formato de manifesto Rust desconhecido.")
    compiler = data["pkg"]["rustc"]
    release = re.fullmatch(rf"({VERSION}) \(([0-9a-f]{{7,40}}) (\d{{4}}-\d{{2}}-\d{{2}})\)", compiler["version"])
    commit = compiler["git_commit_hash"]
    if not release or not re.fullmatch("[0-9a-f]{40}", commit) or not commit.startswith(release[2]):
        raise ValueError("Versão estável ou commit inválido no manifesto Rust.")
    if release[1] != channel or local != channel:
        raise ValueError(f"Versões divergentes. Canal estável {release[1]}, rust-toolchain.toml {channel}, rustc {local}.")
    if fields["commit-hash"] != commit:
        raise ValueError(f"Commit do rustc divergente. Esperado {commit}, encontrado {fields['commit-hash']}.")
    if compiler["target"].get(host, {}).get("available") is not True:
        raise ValueError(f"Compilador estável indisponível para {host}.")
    return dict(versao=local, commit=commit, host=host, manifesto=MANIFEST, manifesto_sha256=digest,
                publicado_em=date.fromisoformat(data["date"]).isoformat(), toolchain_sha256=sha256(toolchain).hexdigest())


def compatible(version, requirement):
    """Requisitos usados neste projeto: exato com três partes, circunflexo ou implícito."""
    if requirement.startswith("="):
        return requirement[1:] == version
    if not re.fullmatch(r"\^?[0-9]+(?:\.[0-9]+){0,2}", requirement):
        raise ValueError(f"Requisito Cargo não reconhecido: {requirement}")
    floor = tuple(map(int, requirement.lstrip("^").split(".")))
    prefix = next((i + 1 for i, n in enumerate(floor) if n), len(floor))
    candidate = tuple(map(int, version.split("+")[0].split(".")))
    return candidate >= floor and candidate[:prefix] == floor[:prefix]


def check_crate(name, pinned, spec, download):
    # Todos os nomes da lista fixa têm pelo menos quatro caracteres.
    url = f"https://index.crates.io/{name[:2]}/{name[2:4]}/{name}"
    try:
        raw = download(url, 4 * 1024 * 1024)
    except (subprocess.SubprocessError, OSError) as exc:
        raise ValueError(f"Índice de {name} indisponível em {url}. {exc}") from exc
    stable = {}
    for line in raw.splitlines():
        entry = json.loads(line)
        v = entry["vers"]
        if entry["name"] != name or not isinstance(entry["yanked"], bool):
            raise ValueError(f"Entrada inválida no índice de {name}.")
        if entry["yanked"] or not re.fullmatch(rf"{VERSION}(?:\+[0-9A-Za-z.-]+)?", v):
            continue
        key = tuple(map(int, v.split("+")[0].split(".")))
        if key in stable:
            raise ValueError(f"Versão ambígua no índice de {name}: {v}")
        stable[key] = entry
    options = [k for k in stable if name != "getrandom" or k[:2] == (0, 2)]
    if not options:
        raise ValueError(f"Índice de {name} sem versão estável elegível.")
    latest = stable[max(stable)]["vers"]
    selected = stable[max(options)]
    version = selected["vers"]
    if pinned["version"] != version or not compatible(version, spec["version"]):
        raise ValueError(f"{name} divergente. Cargo.toml {spec['version']}, Cargo.lock {pinned['version']}, "
                         f"estável exigida {version}.")
    if not re.fullmatch("[0-9a-f]{64}", selected["cksum"]) or selected["cksum"] != pinned["checksum"]:
        raise ValueError(f"SHA-256 divergente no Cargo.lock para {name} {version}.")
    info = dict(versao=version, estavel_geral=latest, requisito=spec["version"], pacote_sha256=selected["cksum"],
                indice=url, indice_sha256=sha256(raw).hexdigest())
    return info, selected


def check_cargo(manifest, lock, download):
    project = tomllib.loads(manifest.decode("utf-8"))
    packages = tomllib.loads(lock.decode("utf-8"))["package"]
    root = [p for p in packages if p["name"] == project["package"]["name"]]
    specs = dict(project["dependencies"])
    for target in project["target"].values():
        specs.update(target.get("dependencies", {}))
    if set(specs) != DIRECT or len(root) != 1 or sorted(root[0]["dependencies"]) != sorted(DIRECT):
        raise ValueError("As sete dependências diretas devem constar em Cargo.toml e Cargo.lock.")
    results, entries = {}, {}
    for name in sorted(DIRECT):
        pinned = [p for p in packages if p["name"] == name]
        spec = specs[name] if isinstance(specs[name], dict) else dict(version=specs[name])
        if (len(pinned) != 1 or pinned[0].get("source") != REGISTRY
                or set(spec).intersection({"git", "path", "registry", "package"})):
            raise ValueError(f"Falta uma referência única a {name} do crates.io.")
        results[name], entries[name] = check_crate(name, pinned[0], spec, download)
    # ring restringe a série de getrandom. O Genesis seleciona rdrand para o alvo sem SO.
    reqs = [dep["req"] for dep in entries["ring"]["deps"]
            if dep["name"] == "getrandom" and dep["kind"] == "normal"]
    if (len(reqs) != 1 or not re.fullmatch(r"\^?0\.2(?:\.[0-9]+)?", reqs[0])
            or not compatible(results["getrandom"]["versao"], reqs[0])):
        raise ValueError("A exigência de getrandom 0.2 pelo ring precisa ser revista.")
    for name, flag in (("getrandom", "rdrand"), ("ring", "less-safe-getrandom-custom-or-rdrand")):
        if flag not in specs[name].get("features", []) or flag not in entries[name]["features"]:
            raise ValueError(f"Recurso obrigatório ausente em {name}: {flag}")
    results["getrandom"].update(requisito_ring=reqs[0], ressalva="Última estável da série 0.2 exigida pelo "
                                "ring. O Genesis habilita rdrand para o alvo sem sistema operacional.")
    return dict(cargo_toml_sha256=sha256(manifest).hexdigest(), cargo_lock_sha256=sha256(lock).hexdigest(),
                dependencias_diretas=results)


def verify():
    stage = "rust-toolchain.toml"
    try:
        pin = (ROOT / stage).read_bytes()
        stage = "rustc -Vv"
        verbose = subprocess.check_output([os.environ.get("RUSTC") or "rustc", "-Vv"], cwd=ROOT,
                                          text=True, timeout=20, env=dict(os.environ, RUSTUP_AUTO_INSTALL="0"))
        stage = "canal estável do Rust"
        rust = check_rust(get_busybox.download(MANIFEST, 4 * 1024 * 1024),
                          get_busybox.download(MANIFEST + ".sha256", 1024), pin, verbose)
        stage = "canal estável do Alpine"
        get_busybox.check_latest()
        stage = "dependências diretas do Cargo"
        cargo = check_cargo((ROOT / "Cargo.toml").read_bytes(), (ROOT / "Cargo.lock").read_bytes(),
                            get_busybox.download)
    except (subprocess.SubprocessError, OSError) as exc:
        raise ValueError(f"{stage} indisponível. {exc}") from exc
    except (ValueError, KeyError, TypeError, AttributeError) as exc:
        raise ValueError(f"Falha na conferência de {stage}. {exc}") from exc
    branch, version, _, digest, *_ = get_busybox.BUILDS["pie"]
    return dict(verificado_em_utc=datetime.now(timezone.utc).isoformat(), rust=rust, cargo=cargo,
                busybox=dict(ramo=branch, versao=version, pacote_sha256=digest,
                             pacote=f"{ALPINE}main/x86_64/busybox-static-{version}.apk"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default = ROOT / os.environ.get("GENESIS_OUT", "out") / "stable.json"
    parser.add_argument("--report", type=Path, nargs="?", const=default, metavar="ARQUIVO",
                        help="salva JSON após validar todos os canais (padrão GENESIS_OUT/stable.json)")
    path = parser.parse_args().report
    try:
        result = verify()
        if path:
            path.parent.mkdir(parents=True, exist_ok=True)
            with NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as temp:
                json.dump(result, temp, ensure_ascii=False, indent=2)
                temp.write("\n")
            try:
                os.replace(temp.name, path)
            finally:
                Path(temp.name).unlink(missing_ok=True)
    except (OSError, ValueError) as exc:
        sys.exit(f"Conferência incompleta. {exc}")
    print(f"Versões estáveis confirmadas. Rust {result['rust']['versao']} e BusyBox {result['busybox']['versao']}.")
    rng = result["cargo"]["dependencias_diretas"]["getrandom"]
    print(f"Sete dependências diretas conferidas. getrandom {rng['versao']} na série exigida pelo ring. "
          f"Estável geral {rng['estavel_geral']}.")


if __name__ == "__main__":
    main()
