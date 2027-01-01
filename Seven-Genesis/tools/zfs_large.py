#!/usr/bin/env python3
"""Compara o heap da leitura sob demanda antes e depois da leitura direta.

    python3 -B tools/zfs_large.py

Usa Cargo offline e a cópia de 0ea4e76 em tests/zfs/memoria. O resultado vai para
$GENESIS_OUT/memoria/grandes.json (por padrão, out/memoria/grandes.json).
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

from zfs_bench import REF, ROOT, digest, run


BASE = "0ea4e7689636d759c93c3c33146738f8d0ba8973"
ARCHIVE = REF / "memoria/etapa14-leitor.tar.zst"
LOAD = REF / "carga"
TOOLS = ROOT / "tools"
LARGE = 3 * 1024 * 1024


def check(value, message):
    if not value:
        raise ValueError(message)


def baseline(src):
    # Conteúdo de git show 0ea4e76:src/<nome>, em pacote de seis arquivos.
    # Nenhum checkout ou acesso ao histórico é necessário na reprodução.
    sha, name = ARCHIVE.with_name("etapa14-leitor.sha256").read_text().split()
    check(name == ARCHIVE.name and digest(ARCHIVE) == sha, "Fonte de referência divergente")
    expected = {"zfs.rs", "zfs/block.rs", "zfs/dmu.rs", "zfs/gpt.rs", "zfs/label.rs", "zfs/zap.rs"}
    tar = src.parent / "etapa14.tar"
    with tar.open("xb") as stream:
        subprocess.run(["zstd", "-dqc", ARCHIVE], stdout=stream, check=True)
    with tarfile.open(tar, mode="r:") as archive:
        check(sorted(archive.getnames()) == sorted(expected), "Lista de fontes inválida")
        for member in archive.getmembers():
            check(member.isfile() and 0 < member.size < 65536, "Fonte inválida no pacote")
            archive.extract(member, src, filter="data")


def build(work, before):
    """Copia o leitor intacto, trocando somente a carga do ensaio no hospedeiro."""
    src = work / "src"
    (src / "zfs").mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copyfile(ROOT / name, work / name)
    for name in ("tests", "boot", "assets"):
        (work / name).symlink_to(ROOT / name, target_is_directory=True)
    if before:
        baseline(src)
    else:
        for path in [ROOT / "src/zfs.rs", *(ROOT / "src/zfs").glob("*.rs")]:
            shutil.copyfile(path, work / path.relative_to(ROOT))
    limit = re.search(r"^pub const PAGES: usize = [0-9]+;$",
                      (ROOT / "src/apps.rs").read_text(), re.M)
    check(limit, "Limite de páginas ausente")
    (src / "limites.rs").write_text(limit.group() + "\n")
    meter, marker, _ = (TOOLS / "zfs_bench.rs").read_text().partition("\nconst EXPECTED: ")
    check(marker and "fn measure<T>" in meter, "Instrumentação de zfs_bench.rs mudou")
    (src / "main.rs").write_text(meter + '\ninclude!("grandes.rs");\n')
    shutil.copyfile(TOOLS / "zfs_large.rs", src / "grandes.rs")
    subprocess.run(["cargo", "rustc", "--offline", "--locked", "--release",
                    "--manifest-path", work / "Cargo.toml", "--target-dir", work / "target",
                    "--", "--cfg", "test"], cwd=ROOT, check=True)
    provenance = {str(p.relative_to(work)): digest(p)
                  for p in [work / "Cargo.lock", work / "Cargo.toml", src / "zfs.rs",
                            *sorted((src / "zfs").glob("*.rs"))]}
    for name in ("limites.rs", "main.rs", "grandes.rs"):
        provenance["instrumentacao/" + name] = digest(src / name)
    return work / "target/release/seven-genesis", provenance


def measure(folder, raw, sizes, repeats, before):
    binary, sources = build(folder, before)
    result = run(binary, raw, "demanda", repeats)
    phases = result["etapas"]
    check(len(phases) == 4 + 2 * len(sizes), "Número inesperado de etapas")
    total = result["total"]
    resident = total["indice_residente_bytes"]
    for name, size in sizes.items():
        read, free = phases[name], phases["liberar_" + name]
        check(read["inicio_bytes"] == resident and read["leituras"] > 0
              and read["fim_bytes"] == resident + size <= read["pico_bytes"]
              and free["inicio_bytes"] == resident + size and free["fim_bytes"] == resident,
              f"Alocação ou liberação divergente para {name}")
    large = [phases[name] for name in sizes if name.endswith(".elf")]
    peak = max(row["pico_bytes"] for row in large)
    check(peak == total["pico_bytes"], "O maior pico ocorreu fora da leitura de um ELF")
    result["elf_3_mib"] = dict(
        arquivos=len(large), tamanho_por_arquivo_bytes=LARGE, pico_bytes=peak,
        temporarios_no_pico_bytes=peak - resident - LARGE,
        setores_lidos=sum(row["leituras"] for row in large),
        pedidos_bytes=sum(row["pedidos_bytes"] for row in large),
        pedidos=sum(row["pedidos"] for row in large))
    result["fontes_sha256"] = sources
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeticoes", type=int, default=3)
    args = parser.parse_args()
    if not 1 <= args.repeticoes <= 100:
        parser.error("Use entre 1 e 100 repetições")
    for line in (LOAD / "SHA256SUMS").read_text().splitlines():
        sha, name = line.split()
        check(digest(LOAD / name) == sha, f"Referência divergente em {name}")
    lengths = {"elf": LARGE, "exe": (ROOT / "tests/windows/saida.exe").stat().st_size,
               "apk": (ROOT / "tests/android/saida.apk").stat().st_size}
    sizes = {f"app{i}.{ext}": size for i in range(8) for ext, size in lengths.items()}
    files = [s.split("  Seven/Aplicativos/")[1] for s in (LOAD / "files.sha256").read_text().splitlines()
             if "  Seven/Aplicativos/" in s]
    check(sorted(files) == sorted(sizes), "O manifesto precisa conter os 24 aplicativos")
    with tempfile.TemporaryDirectory(prefix="grandes-seven-") as temp:
        tmp = Path(temp)
        raw = tmp / "genesis.raw"
        subprocess.run(["zstd", "-dq", LOAD / "genesis.raw.zst", "-o", raw], check=True)
        sha = (LOAD / "raw.sha256").read_text().split()[0]
        check(digest(raw) == sha, "Volume de carga divergente")
        old = measure(tmp / "antes", raw, sizes, args.repeticoes, True)
        new = measure(tmp / "depois", raw, sizes, args.repeticoes, False)
        check(digest(raw) == sha, "Volume alterado durante o ensaio")
    for path, sha256 in old["fontes_sha256"].items():
        if not path.startswith("src/zfs"):
            check(new["fontes_sha256"][path] == sha256, "Mudança na instrumentação em " + path)
    savings = {key: old["elf_3_mib"][key] - new["elf_3_mib"][key]
               for key in ("pico_bytes", "temporarios_no_pico_bytes", "setores_lidos",
                           "pedidos_bytes", "pedidos")}
    report = dict(
        rustc=subprocess.check_output(["rustc", "--version"], cwd=ROOT, text=True).strip(),
        revisao_antes=BASE, referencia_sha256=digest(ARCHIVE),
        revisao_depois="arquivos locais identificados pelos SHA-256",
        ferramentas_sha256={name: digest(TOOLS / name) for name in
                            ("zfs_bench.py", "zfs_bench.rs", "zfs_large.py", "zfs_large.rs")},
        volume_sha256=sha, manifesto_sha256=digest(LOAD / "files.sha256"),
        arquivos_verificados=len(sizes), conteudo_bytes=sum(sizes.values()),
        repeticoes_identicas=args.repeticoes,
        comando=f"python3 -B tools/zfs_large.py --repeticoes {args.repeticoes}",
        metodo=[
            "Compila src/zfs.rs e src/zfs/*.rs com Cargo offline em modo release. Reutiliza o alocador e o disco de zfs_bench.rs.",
            "Cada processo abre o vdev de testes/zfs/carga somente para leitura, cria o índice e libera o volume.",
            "Carrega um arquivo de cada vez com Entry::load, confere SHA-256 e libera o vetor antes do próximo.",
            "Oito ELF têm 3 MiB por preenchimento. As oito cópias de cada formato são amostras de leitura.",
            "Pico em bytes vivos solicitados ao alocador, incluindo índice e o vetor do próprio aplicativo.",
            "Temporários no pico do ELF descontam o índice e 3 MiB do destino. Os demais contadores dos ELF somam as oito aberturas.",
            "Cada realocação substitui o tamanho anterior. Leituras contam setores de 512 bytes na interface Disk.",
            "Exclui pilha, arredondamento, instrumentação, GPT e transporte da VM. Não mede RAM total, tempo ou execução dos programas.",
        ],
        antes=old, depois=new, economia_elf_3_mib=savings)
    output = Path(os.environ.get("GENESIS_OUT", ROOT / "out")) / "memoria/grandes.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("24 aplicativos verificados por execução. Pico com ELF de 3 MiB",
          old["elf_3_mib"]["pico_bytes"], "→", new["elf_3_mib"]["pico_bytes"], "bytes.")
    check(min(savings.values()) >= 0, "Regressão de recursos na leitura do ELF de 3 MiB")


if __name__ == "__main__":
    main()
