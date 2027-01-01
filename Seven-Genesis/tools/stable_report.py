#!/usr/bin/env python3
"""Consolida, sem rede, as provas da rodada compilada com ferramentas estáveis."""
from collections import Counter
import json
import tomllib

from PIL import Image

from boot_report import certify_boot
from check import ROOT, OUT, compare, digest, require
from file_checks import PROFILES
from musl_report import manifest
from network_checks import verify_evidence
from resolutions import DEFAULTS
from stable_check import DIRECT


def load(path):
    return json.loads((OUT / path).read_bytes())


def certify_rows(group, result, resolution, firmware):
    theme = group == "temas"
    rows = result["testes"]
    require(len(rows) == 2 and rows[0]["capturas"] == rows[1]["capturas"], group)
    compare(rows)
    for row in rows:
        fw = row["firmware"]
        name = row["caso"]
        require(name == fw.lower() + "-virtio-gpu" and row["resultado"] == "OK"
                and row["resolucao"] == resolution, name)
        folder = OUT / group / (resolution if theme else fw.lower())
        boot = (folder / (name + ".log")).read_text(encoding="utf-8")
        require(boot.count("BOOT x86_64 " + fw + "\n") == 1 and "GENESIS_READY\n" in boot
                and "PANIC" not in boot, folder)
        shots = row["capturas"]
        if theme:
            log = (folder / (name + ".interacao.log")).read_text(encoding="utf-8")
            required = {"espacos-escuro", "apos-espacos-escuro", "claro", "espacos-claro",
                        "apos-espacos-claro", "janelas", "restaurado", "escuro"}
            require(all(event in log for event in ("TEMA claro=true", "TEMA claro=false",
                    "JANELA Notas", "JANELA Calculadora", "FECHAR Notas")), folder)
            require(shots["escuro"] == row["pixels_rgb_sha256"] == shots["apos-espacos-escuro"]
                    and shots["claro"] == shots["restaurado"] == shots["apos-espacos-claro"]
                    and len(set(shots.values())) == 5, folder)
        else:
            required = {"inicio", "pagina", "fim"}
            if group == "rede-defesa":
                required |= {"bloqueio", "recuperada"}
        require(set(shots) == required, (folder, shots.keys()))
        expected = {name: row["pixels_rgb_sha256"]}
        expected.update({name + "-" + title if theme else title: value for title, value in shots.items()})
        for title, sha in expected.items():
            path = folder / (title + ".png")
            with Image.open(path) as img:
                require(img.format == "PNG" and f"{img.width}x{img.height}" == resolution
                        and digest(img.convert("RGB").tobytes()) == sha, path)
        firmware[fw] += 1


def check_disk(iso_hash, firmware):
    folder = OUT / "disco-duplo"
    disk = load("disco-duplo/resultados.json")
    require(disk["iso_sha256"] == iso_hash and len(disk["testes"]) == 6, folder)
    for profile, replies in PROFILES:
        rows = [r for r in disk["testes"] if r["perfil"] == profile]
        require(len(rows) == 2 and rows[0]["disco_sha256"] == rows[1]["disco_sha256"], profile)
        compare(rows)
        sample = "saida" if profile == "truncado" else profile
        exts = ("elf", "exe", "apk")
        expected = [f"DUPLO {ext} {answer}" for ext, answer in zip(exts, replies)]
        root = folder / profile
        panels = {}
        for row in rows:
            fw = row["firmware"]
            name = fw.lower() + "-virtio-gpu"
            require(row["caso"] == name and row["resultado"] == "OK"
                    and row["disco_preservado"] and row["esperado"] == expected, root)
            boot = (root / (name + ".log")).read_text(encoding="utf-8")
            log = (root / (name + "-mouse.log")).read_text(encoding="utf-8")
            require("BOOT x86_64 " + fw + "\n" in boot and "GENESIS_READY" in boot
                    and "PANIC" not in boot + log and "DISCO IDE setores=32768" in boot
                    and log.count("DUPLO ") == 3 and log.count("CLIQUE ") == 6
                    and all(marker in log for marker in expected), root)
            if profile == "truncado":
                require("USUARIO " not in log and "PROCESSO " not in log, log)
            for platform, ext in zip(("linux", "windows", "android"), exts):
                data = (ROOT / "tests" / platform / f"{sample}.{ext}").read_bytes()
                if profile == "truncado":
                    data = data[:32]
                require(row["amostras_sha256"][ext] == digest(data), ext)
                with Image.open(root / f"{name}-{ext}.png") as image:
                    pixels = digest(image.convert("RGB").tobytes())
                    require(image.size == (1024, 768) and pixels != row["pixels_rgb_sha256"]
                            and panels.setdefault(ext, pixels) == pixels, ext)
            firmware[fw] += 1


def main():
    sums = manifest(OUT / "elf.sha256")
    require("elf.json" in sums, "Falta o resultado da prova ELF")
    elf = load("elf.json")
    require(elf["inicializacoes"] == 46 and elf["firmware"] == {"BIOS": 24, "UEFI": 22}
            and sums["genesis.elf"] == elf["kernel_sha256"]
            and sums["seven-genesis.iso"] == elf["iso_sha256"], "Base da rodada divergente")
    versions = load("stable.json")
    pin = (ROOT / "rust-toolchain.toml").read_bytes()
    require(versions["rust"]["versao"] == tomllib.loads(pin.decode())["toolchain"]["channel"]
            and digest(pin) == versions["rust"]["toolchain_sha256"], "Compilador diferente da referência")
    cargo = versions["cargo"]
    lock = (ROOT / "Cargo.lock").read_bytes()
    direct = cargo["dependencias_diretas"]
    require(cargo["cargo_lock_sha256"] == digest(lock)
            and cargo["cargo_toml_sha256"] == digest((ROOT / "Cargo.toml").read_bytes())
            and set(direct) == DIRECT, "Referências do Cargo divergentes")
    versions_in_lock = tomllib.loads(lock.decode())["package"]
    for name, info in direct.items():
        matches = [item for item in versions_in_lock if item["name"] == name]
        require(len(matches) == 1 and matches[0]["version"] == info["versao"]
                and matches[0]["checksum"] == info["pacote_sha256"], name)
    primary = elf["busybox"]["variantes"]["pie"]
    require(all(versions["busybox"][k] == primary[k] for k in ("ramo", "versao", "pacote_sha256")),
            "A amostra diverge do canal estável")
    firmware = Counter(elf["firmware"])
    folders = ["rede-local", "rede-defesa", "temas"]
    for group in folders[:2]:
        data = load(group + "/resultados.json")
        require(data["iso_sha256"] == elf["iso_sha256"], group)
        verify_evidence(group, data)
        certify_rows(group, data, "1024x768", firmware)
    themes = load("temas/resultados.json")["modos"]
    require([m["resolucao"] for m in themes] == ["1024x768", *DEFAULTS], "Resoluções incompletas")
    for mode in themes:
        resolution = mode["resolucao"]
        require(mode["kernel_sha256"] == elf["kernel_sha256"] and
                (resolution != "1024x768" or mode["iso_sha256"] == elf["iso_sha256"]), resolution)
        certify_rows("temas", mode, resolution, firmware)
    check_disk(elf["iso_sha256"], firmware)
    folders.append("disco-duplo")
    extra = certify_boot(elf["iso_sha256"], elf["sistema_sha256"], firmware)
    folders.extend(extra)
    require(firmware == {"BIOS": 37, "UEFI": 45}, firmware)

    def include(path):
        require(path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(OUT.resolve()),
                path)
        sums[str(path.relative_to(OUT))] = digest(path.read_bytes())

    for folder in folders:
        for path in (OUT / folder).rglob("*"):
            if path.is_file():
                include(path)
    include(OUT / "elf.sha256")
    include(OUT / "stable.json")
    result = {k: elf[k] for k in ("kernel_sha256", "iso_sha256", "sistema_sha256", "testes_rust")}
    result.update(inicializacoes=sum(firmware.values()), firmware=firmware, versoes=versions,
                  grupos={**elf["grupos"], "rede-local": 2, "rede-defesa": 2, "temas": 8, "disco-duplo": 6, **extra},
                  resolucoes=[m["resolucao"] for m in themes], temas=["claro", "escuro"],
                  execucoes_busybox=elf["busybox"]["execucoes"],
                  duplos_cliques_busybox=elf["busybox"]["duplos_cliques"],
                  limites="Testes em QEMU com uma CPU. Quatro boots com rede virtual restrita. "
                          "Os outros 78 ocorreram sem rede. Oito inicializações exercitam mídias adulteradas ou incompletas. "
                          "As ISOs auxiliares de processos, perfis "
                          "e vídeo usam o mesmo kernel. A cobertura de BusyBox é de dois binários "
                          "estáticos do mesmo programa. Não atesta compatibilidade universal.")
    report = OUT / "validacao.json"
    report.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    include(report)
    (OUT / "validacao.sha256").write_text("".join(f"{sums[n]}  {n}\n" for n in sorted(sums)),
                                         encoding="utf-8")
    print(f"{result['inicializacoes']} inicializações. {len(sums)} itens verificados.")


if __name__ == "__main__":
    main()
