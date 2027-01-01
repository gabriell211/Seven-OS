#!/usr/bin/env python3
"""Reconfere as provas das duas variantes BusyBox e a bateria da mesma compilação."""
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import sys

from PIL import Image

from check import OUT, ROOT, compare, digest, require
from get_busybox import BUILDS, KEY_SHA256
from musl_checks import COMMANDS, DATE, FILES, RTC, check_process
from win_checks import verify_text


def manifest(path):
    """Lê um manifesto local, sem permitir duplicatas ou caminhos externos."""
    files = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        row = re.fullmatch(r"([a-f0-9]{64})  ([\w./-]+)", line)
        require(row, f"Entrada inválida em {path}")
        value, name = row.groups()
        file = path.parent / name
        require(name not in files and name != path.name and name == str(Path(name))
                and not Path(name).is_absolute() and ".." not in Path(name).parts
                and file.resolve().is_relative_to(path.parent.resolve()), name)
        require(digest(file.read_bytes()) == value, f"SHA-256 divergente em {file}")
        files[name] = value
    return files


def baseline():
    sums = manifest(OUT / "windows.sha256")
    report = json.loads((OUT / "windows.json").read_bytes())
    groups = {"win64": 2, "win64-heap": 2, "win64-abi": 2, "win64-drivers": 8,
              "win64-ambiente": 2, "win64-argumentos": 2,
              "win64-recusas": 2, "perfis": 2, "processos": 8, "instalacao": 8, "base": 4}
    require({"windows.json", "testes.log", "SHA256SUMS"} <= sums.keys()
            and report["grupos"] == groups, "Relatório Windows incompleto")
    for name, field in (("genesis.elf", "kernel"), ("sistema.raw", "sistema"), ("seven-genesis.iso", "iso")):
        require(sums[name] == report[field + "_sha256"], name)
    rust = re.search(r"test result: ok\. (\d+) passed; 0 failed; 0 ignored;", (OUT / "testes.log").read_text())
    require(rust and int(rust[1]) == report["testes_rust"], "Contagem de testes Rust inválida")
    boots, firmware = Counter(), Counter()
    for name in sums:
        if not name.endswith(".log"):
            continue
        log = (OUT / name).read_text(encoding="utf-8")
        if not log.startswith("Seven Genesis\n"):
            continue
        fw = re.findall(r"^BOOT x86_64 (BIOS|UEFI)$", log, re.M)
        require(len(fw) == 1 and log.count("GENESIS_READY\n") == 1 and "PANIC" not in log, name)
        boots[name.split("/", 1)[0] if "/" in name else "base"] += 1
        firmware[fw[0]] += 1
    require(boots == groups and sum(boots.values()) == report["inicializacoes"] == 42
            and firmware == report["firmware"] == {"BIOS": 22, "UEFI": 20}, "Boots de regressão divergentes")
    require("resultados.json" in sums and all(g + "/resultados.json" in sums for g in groups if g != "base"),
            "Faltam relatórios de regressão")
    return report, sums


def picture(path):
    with Image.open(path) as img:
        require(img.format == "PNG" and img.size == (1024, 768), path)
        return img.convert("RGB")


def verify_actions(folder):
    """Reconstrói a sequência de processos pela serial e confere os glifos no painel."""
    text = (folder / "execucao.log").read_text(encoding="utf-8")
    require(not any(s in text for s in ("PANIC", "ERRO", "REJEITADO", "PROCESSO falha"))
            and text.count("USUARIO ") == text.count("PROCESSO ") == 7, folder)
    parts = text.split("PAINEL_FECHADO\n")
    require(len(parts) == 3 and text.count("CLIQUE ") == 4 and text.count("DUPLO ") == 2, folder)
    calls = []
    for i, (expected, shot) in enumerate(((DATE, "date.png"), ("Seven Genesis", "uname.png"))):
        header = ("PAGINA 2/3\n" if i else "") + "CLIQUE 940 233\n" * 2
        require(parts[i].startswith(header), parts[i])
        item = check_process(parts[i][len(header):], FILES[i], expected)
        item["pixels_conferidos"] = verify_text(picture(folder / shot), item["texto"])
        calls.append(item)
    start, *commands = parts[2].split("seven > ")
    require(start.startswith("PAGINA 3/3\n") and "TERMINAL_READY\n" in start
            and len(commands) == len(COMMANDS), parts[2])
    for trace, (action, expected) in zip(commands, COMMANDS):
        calls.append(check_process("seven > " + trace, action, expected, terminal=True))
    require(len({item["pid"] for item in calls}) == 7, "Repetição de PID em " + str(folder))
    return calls


def variant(mode, sums, qemu):
    group = "musl-" + mode
    root = OUT / group
    hashes = manifest(root / "SHA256SUMS")
    report = json.loads((root / "resultados.json").read_bytes())
    branch, version, _, package, binary, size, kind = BUILDS[mode]
    samples = {name: binary for name in FILES}
    samples.update({"TESTE.EXE": digest((ROOT / "tests/windows/saida.exe").read_bytes()),
                    "TESTE.APK": digest((ROOT / "tests/android/saida.apk").read_bytes())})
    expected = dict(qemu=qemu, cpu="qemu64", vcpus=1, acelerador="TCG", rtc_utc=RTC, rede=False,
                    iso_sha256=sums["seven-genesis.iso"], pacote_sha256=package, ramo=branch,
                    versao=version, elf="ET_EXEC" if kind == 2 else "ET_DYN", amostras_sha256=samples)
    for key, value in expected.items():
        require(report[key] == value, f"{group} divergente no campo {key}")
    require(re.fullmatch("[0-9a-f]{64}", report["disco_sha256"]), group)
    tests = report["testes"]
    require(len(tests) == 2, group)
    compare(tests)
    names, actions = set(), {}
    for test in tests:
        fw = test["firmware"]
        case = fw.lower() + "-virtio-gpu"
        folder = root / fw.lower()
        criteria = dict(caso=case, resultado="OK", gpu="virtio-vga", video="virtio-gpu", memoria_mib=256,
                        chipset="pc", edu=False, resolucao="1024x768", duplos_cliques=2, disco_preservado=True)
        require(all(test[k] == v for k, v in criteria.items()), folder)
        names.update(fw.lower() + "/" + name for name in
                     (case + ".log", case + ".png", "date.png", "uname.png", "terminal.png", "execucao.log"))
        boot = (folder / (case + ".log")).read_text(encoding="utf-8")
        require(boot.startswith(f"Seven Genesis\nBOOT x86_64 {fw}\n")
                and all(token in boot for token in ("DISCO IDE setores=32768\n", "GENESIS_READY\n",
                         "PROBE virtio-gpu OK\n", "RELOGIO 10:07 ", "VIDEO virtio-gpu 1024x768\n"))
                and not any(token in boot for token in ("PANIC", "REJEITADO", "ERRO", "USUARIO ", "DUPLO ")), boot)
        require([s for s in boot.splitlines() if s.startswith("MODULO Linux ")] ==
                [f"MODULO Linux bytes={size} arquivo={name}" for name in FILES], boot)
        desktop = picture(folder / (case + ".png")).tobytes()
        require(digest(desktop) == test["pixels_rgb_sha256"]
                and desktop != picture(folder / "terminal.png").tobytes(), folder)
        actions[fw] = verify_actions(folder)
        require(test["execucoes"] == actions[fw], f"Execuções divergentes em {folder}")
    require(set(hashes) == names | {"resultados.json"} and
            report["evidencias_sha256"] == {name: hashes[name] for name in names}, group)
    sums.update({group + "/" + name: value for name, value in hashes.items()})
    sums[group + "/SHA256SUMS"] = digest((root / "SHA256SUMS").read_bytes())
    counts = Counter("duplo" if r["acao"] in FILES else "terminal" for run in actions.values() for r in run)
    require(counts == {"duplo": 4, "terminal": 10}, group)
    return dict(ramo=branch, versao=version, elf=report["elf"], bytes=size, elf_sha256=binary,
                pacote_sha256=package, disco_sha256=report["disco_sha256"], inicializacoes=len(actions),
                execucoes=sum(counts.values()), duplos_cliques=counts["duplo"], terminal=counts["terminal"],
                finalidade="Referência estável em 31/12/2026" if mode == "pie" else "Regressão",
                resultados=actions)


def main():
    base, sums = baseline()
    subprocess.run([sys.executable, "-B", ROOT / "tools/get_busybox.py", "--check"], check=True)
    qemu = json.loads((OUT / "resultados.json").read_bytes())["qemu"]
    variants = {mode: variant(mode, sums, qemu) for mode in ("pie", "exec")}
    groups = dict(base["grupos"])
    firmware = Counter(base["firmware"])
    for mode, data in variants.items():
        groups["musl-" + mode] = data["inicializacoes"]
        firmware.update(data["resultados"].keys())
    counts = {key: sum(d[key] for d in variants.values()) for key in ("execucoes", "duplos_cliques", "terminal")}
    require(counts == {"execucoes": 28, "duplos_cliques": 8, "terminal": 20}
            and sum(groups.values()) == sum(firmware.values()) == 46, "Bateria incompleta")
    sums["windows.sha256"] = digest((OUT / "windows.sha256").read_bytes())
    result = {k: base[k] for k in ("kernel_sha256", "iso_sha256", "sistema_sha256", "testes_rust")}
    result.update(inicializacoes=sum(groups.values()), firmware=firmware, grupos=groups,
                  windows_json_sha256=sums["windows.json"], windows_manifesto_sha256=sums["windows.sha256"],
                  busybox=dict(**counts, variantes=variants, chave_alpine_sha256=KEY_SHA256,
                               qemu=qemu, rtc_utc=RTC, rede=False, cpl=3),
                  limites="Quatro inicializações testam dois binários estáticos x86_64 de um único programa "
                          "em QEMU sem rede. Os aliases no disco têm bytes idênticos. Os textos dos dois "
                          "painéis foram conferidos nos pixels e na serial. Os comandos foram conferidos na "
                          "serial. As outras 42 inicializações são de regressão. Não há prova de suporte "
                          "geral a bibliotecas dinâmicas, aplicativos gráficos externos ou outras plataformas.")
    summary = OUT / "elf.json"
    summary.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    sums[summary.name] = digest(summary.read_bytes())
    (OUT / "elf.sha256").write_text("".join(f"{sums[n]}  {n}\n" for n in sorted(sums)), encoding="utf-8")
    print(result["inicializacoes"], "inicializações,", counts["execucoes"], "execuções BusyBox e",
          len(sums), "arquivos verificados")


if __name__ == "__main__":
    main()
