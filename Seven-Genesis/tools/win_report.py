#!/usr/bin/env python3
"""Consolida as provas Win64 e Native da mesma compilação e confere seus artefatos."""
from collections import Counter
import json
from pathlib import Path
import re
from check import OUT, ROOT, digest, require
from win_driver_checks import verify
from win_args_checks import COMMANDS, SOURCE

def sha(path):
    return digest(path.read_bytes())

def load(group):
    return json.loads((OUT / group / "resultados.json").read_text(encoding="utf-8"))

def main():
    files = {p for p in ("genesis.elf", "sistema.raw", "seven-genesis.iso", "testes.log", "SHA256SUMS")}
    sums = {name: sha(OUT / name) for name in files}
    for row in (OUT / "SHA256SUMS").read_text().splitlines():
        value, name = row.split("  ")
        require(sums.get(name) == value, name)
    rust = re.search(r"test result: ok\. (\d+) passed; 0 failed; 0 ignored;", (OUT / "testes.log").read_text())
    require(rust, "Testes de host incompletos")
    groups = {}
    calls = []
    runs = []
    boots = 0
    for group, count in [("win64", 2), ("win64-heap", 2), ("win64-abi", 2),
                         ("win64-ambiente", 2), ("win64-argumentos", 2), ("win64-drivers", 8), ("win64-recusas", 2),
                         ("perfis", 2), ("processos", 8), ("instalacao", 8), ("", 4)]:
        d = load(group)
        if group == "processos":
            tests = []
            for mode in d["modos"]:
                require(mode["kernel_sha256"] == sums["genesis.elf"], "Kernel de processos diferente")
                tests.extend(mode["testes"])
        else:
            tests = d["testes"]
            if group == "perfis":
                require(d["kernel_sha256"] == sums["genesis.elf"], "Kernel de perfis diferente")
            else:
                require(d["iso_sha256"] == sums["seven-genesis.iso"], group)
        require(len(tests) == count and {r["firmware"] for r in tests} == {"BIOS", "UEFI"}
                and all(r["resultado"] == "OK" for r in tests), "Conjunto incompleto " + group)
        if group == "win64-argumentos":
            require(d["fonte_sha256"] == sha(SOURCE), group)
            for row in tests:
                apps = row["execucoes"]
                require(row["disco_preservado"] and row["memoria_mib"] == 128
                        and [(a["comando"], a["texto"]) for a in apps] == list(COMMANDS)
                        and [a["entrada"] for a in apps] == ["ABNT2", "UART", "UART"]
                        and len({a["pid"] for a in apps}) == 3, row)
                for app in apps:
                    require(app["cpl"] == 3 and app["retorno"] == 42 and app["chamadas"] == 6, app)
                    calls.append(dict(firmware=row["firmware"], arquivo="args.exe", **app))
        if group == "win64-ambiente":
            require(d["amostras_sha256"]["AMBIENTE.EXE"] == sha(SOURCE.parent / "ambiente.exe"), group)
            for row in tests:
                require(row["duplos_cliques"] == len(row["execucoes"]) == 1, group)
                launch = row["execucoes"][0]
                require(launch["chamadas"] == 16 and launch["retorno"] == 42
                        and launch["texto"] == "Ambiente Win64 válido", launch)
        if group in ("win64", "win64-abi", "win64-heap", "win64-ambiente"):
            for test in tests:
                require(test["disco_preservado"], group)
                for app in test["execucoes"]:
                    require(app["cpl"] == 3 and app["pixels_conferidos"]["saida"] > 0, app)
                    calls.append(dict(firmware=test["firmware"], **app))
        if group == "win64-drivers":
            require(d["modulos"] == {p.name: sha(p) for p in (ROOT / "drivers/windows").glob("Seven*.sys")},
                    "Binário .sys alterado após o teste")
            for r in tests:
                log = (OUT / group / r["pasta"] / "diagnostico.log").read_text()
                require(log.count("seven > lspci windows\n") == 2, log)
                for part in log.split("seven > lspci windows\n")[1:]:
                    verify(part.split("TERMINAL_DONE")[0], r["edu"], r["gpu"] == "virtio-vga", False)
        if group == "instalacao":
            require(d["sistema_sha256"] == sums["sistema.raw"], group)
            require({r["etapa"] for r in tests} ==
                    {"bios", "uefi", "bios-sem-cd", "uefi-sem-cd", "bios-reabrir", "uefi-reabrir",
                     "cancelar", "ocupado"}, group)
        for name, value in d.get("evidencias_sha256", {}).items():
            require(value == sha(OUT / group / name), name)
        groups[group or "base"] = count
        runs.extend(tests)
        paths = (OUT / group).rglob("*") if group else OUT.glob("*")
        logs = 0
        for path in paths:
            if not path.is_file() or (not group and path.name in ("windows.json", "windows.sha256")):
                continue
            if not group and path.name not in files and not path.name.startswith(("bios-", "uefi-", "resultados.json")):
                continue
            files.add(str(path.relative_to(OUT)))
            if path.suffix != ".log":
                continue
            log = path.read_text(encoding="utf-8")
            if not log.startswith("Seven Genesis\n"):
                continue
            require("GENESIS_READY\n" in log and "PANIC" not in log, path)
            verify(log, "PROBE edu OK" in log, "PROBE virtio-gpu OK" in log, True)
            logs += 1
        require(logs == count, f"{group} tem {logs} logs de boot para {count} testes")
        boots += logs
    require(len(calls) == 16, "Esperadas oito execuções de EXE por firmware")
    result = dict(kernel_sha256=sums["genesis.elf"], iso_sha256=sums["seven-genesis.iso"],
                  sistema_sha256=sums["sistema.raw"], testes_rust=int(rust[1]),
                  inicializacoes=boots, firmware=dict(Counter(t["firmware"] for t in runs)),
                  grupos=groups, amostras_win64=calls, drivers=load("win64-drivers")["modulos"],
                  entradas_native_no_ensaio_de_drivers=48,
                  recusas_de_sys_renomeado=sum(t["recusas"] for t in load("win64-recusas")["testes"]),
                  limites="Ensaios em QEMU sem rede, só aplicativos de prova e dois diagnósticos PCI próprios.")
    (OUT / "windows.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    files.add("windows.json")
    (OUT / "windows.sha256").write_text("".join(f"{sha(OUT / n)}  {n}\n" for n in sorted(files)), encoding="utf-8")
    print(boots, "inicializações e", len(files), "arquivos verificados")

if __name__ == "__main__":
    main()
