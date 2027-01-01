"""Reconfere instalação com pouca memória e os testes de recusa da mídia V2."""
import json
import re
from tempfile import TemporaryDirectory
from pathlib import Path

from check import OUT, digest, require
from install_checks import PROFILE
from install_reject import MODULE, extract
from load_image import pack
from personal_disk import create


def verify_hashes(folder, hashes):
    for relative, checksum in hashes.items():
        path = folder / relative
        require(path.resolve().is_relative_to(folder.resolve()) and path.is_file()
                and not path.is_symlink() and digest(path.read_bytes()) == checksum, path)


def verify_log(path, firmware, *required):
    log = path.read_text(encoding="utf-8")
    for label in (f"BOOT x86_64 {firmware}\n", "GENESIS_READY\n", *required):
        require(log.count(label) == 1, f"Falha em {path} ao conferir {label}")
    require(not any(w in log for w in ("PANIC", "System halted", "TERMINAL_READY")), path)


def certify_boot(iso_hash, raw_hash, fw):
    def load(group):
        data = json.loads((OUT / group / "resultados.json").read_bytes())
        require(data["iso_sha256"] == iso_hash, group)
        return data

    iso = OUT / "seven-genesis.iso"
    raw = OUT / "sistema.raw"
    kernel = OUT / "genesis.elf"
    with TemporaryDirectory(prefix="genesis-conferencia-") as tmp:
        dest = Path(tmp) / "destino.raw"
        create(dest, install=True)
        original = dest.read_bytes()
        fixture = bytearray(raw.read_bytes())
        fixture[PROFILE] = original[PROFILE]
        expected = digest(fixture)
        copy = Path(tmp) / "carga.bin"
        pack(raw, kernel, copy)
        require(extract(iso, MODULE, Path(tmp) / "extraido.bin") == copy.read_bytes(),
                "A carga V2 da ISO diverge do sistema")
        require(extract(iso, "/Seven/Instalacao/Genesis.elf", Path(tmp) / "extraido.elf") == kernel.read_bytes(),
                "O kernel da ISO diverge do ELF")
        marker = f"MIDIA v2 modulo={copy.stat().st_size} kernel={kernel.stat().st_size}\n"

    group = "memoria-uefi"
    rows = load(group)["testes"]
    require([r["memoria_mib"] for r in rows] == [128, 160, 192, 256], group)
    for row in rows:
        name = f"uefi-{row['memoria_mib']}.log"
        require(row["resultado"] == "OK" and row["log"] == name, row)
        verify_hashes(OUT / group, {name: row["log_sha256"]})
        verify_log(OUT / group / name, "UEFI", "DISCO IDE setores=32768\n", marker,
                   "MIDIA instalador=true\n")
        fw["UEFI"] += 1

    group = "instalacao-128"
    data = load(group)
    require(data["sistema_sha256"] == raw_hash and len(data["testes"]) == 6, group)
    verify_hashes(OUT / group, data["evidencias_sha256"])
    for chipset in ("pc", "q35"):
        rows = [r for r in data["testes"] if r["chipset"] == chipset]
        require([r["etapa"] for r in rows] == ["uefi", "uefi-sem-cd", "uefi-reabrir"], chipset)
        before = digest(original)
        for index, row in enumerate(rows):
            folder = OUT / group / chipset / row["etapa"]
            require(row["resultado"] == "OK" and row["memoria_mib"] == 128
                    and row["firmware"] == "UEFI" and row["antes_sha256"] == before, folder)
            after = row["depois_sha256"]
            action = (folder / "interacao.log").read_text(encoding="utf-8")
            require("PANIC" not in action and "TERMINAL_READY" not in action, folder)
            log = folder / "uefi-virtio-gpu.log"
            if index == 0:
                verify_log(log, "UEFI", marker, "MIDIA instalador=true\n", "INSTALADOR Choose\n")
                require(after == expected and "INSTALADOR concluido\n" in action, folder)
            else:
                size = 0 if index == 1 else 13
                verify_log(log, "UEFI", "MIDIA instalador=false\n", f"PERFIL lido bytes={size} ")
                note = (folder / "notas.png").read_bytes()
                if index == 1:
                    require(after != before and "PERFIL salvo bytes=13\n" in action
                            and all(f"DUPLO {ext} retorno=42 " in action
                                    for ext in ("exe", "elf", "apk")), folder)
                else:
                    saved = folder.parent / "uefi-sem-cd" / "notas.png"
                    require(after == before and note == saved.read_bytes(), folder)
            before = after
            fw["UEFI"] += 1

    group = "instalacao-negativa"
    data = load(group)
    cases = ("ausente", "duplicado", "corrompido", "truncado")
    require(len(data["testes"]) == 8 and not data["rede"]
            and {(r["falha"], r["firmware"]) for r in data["testes"]}
            == {(c, f) for c in cases for f in ("BIOS", "UEFI")}, group)
    for row in data["testes"]:
        kind = row["firmware"]
        folder = OUT / group / row["falha"] / kind.lower()
        verify_hashes(OUT / group, row["arquivos_sha256"])
        verify_log(folder / "interacao.log", kind, "MIDIA instalador=false\n",
                   "INSTALADOR Refused\n", "INSTALADOR fechado\n")
        before = row["qmp"]["primeira_tela"]
        after = row["qmp"]["fim"]
        require(row["resultado"] == "OK" and row["disco_antes_sha256"] == digest(original)
                and row["disco_depois_sha256"] == digest(original)
                and re.fullmatch(r"[a-f0-9]{64}", row["iso_teste_sha256"])
                and row["iso_teste_sha256"] != iso_hash and before["rd_bytes"] > 0
                and before["wr_operations"] <= 1 and before["wr_bytes"] <= 4096
                and all(after[k] == v for k, v in before.items() if k != "rd_bytes"), folder)
        fw[kind] += 1
    return {"memoria-uefi": 4, "instalacao-128": 6, "instalacao-negativa": 8}
