#!/usr/bin/env python3
"""Mede o limite do boot UEFI com a ISO de instalação e o mesmo FAT16 de entrada."""
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import time

from check import OUT, QEMU, digest, firmware, require
from file_checks import make_disk


def boot(iso, disk, ram, target):
    with TemporaryDirectory(prefix="genesis-uefi-") as tmp:
        root = Path(tmp)
        serial = root / "serial"
        args = [QEMU, "-machine", "pc", "-accel", "tcg", "-cpu", "qemu64", "-m", str(ram),
                "-smp", "1", "-display", "none", "-no-reboot", "-nic", "none", "-vga", "none",
                "-device", "virtio-vga", "-rtc", "base=2026-12-30T10:07:00,clock=vm",
                "-cdrom", str(iso), "-boot", "order=d", "-drive",
                f"file={disk},if=ide,index=0,media=disk,format=raw,snapshot=on",
                "-device", "edu", *firmware(root), "-serial", f"file:{serial}"]
        vm = subprocess.Popen(args)
        try:
            deadline = time.monotonic() + 40
            while time.monotonic() < deadline and vm.poll() is None:
                time.sleep(.15)
                data = serial.read_bytes() if serial.exists() else b""
                clean = re.sub(rb"\x1b\[[0-9;?=]*[A-Za-z]", b"", data)
                if b"GENESIS_READY" in clean or b"System halted" in clean or b"PANIC " in clean:
                    break
        finally:
            if vm.poll() is None:
                vm.terminate()
                try:
                    vm.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    vm.kill()
                    vm.wait()
        raw = serial.read_text(encoding="utf-8", errors="replace")
    log = re.sub(r"\x1b\[[0-9;?=]*[A-Za-z]", "", raw)
    name = f"uefi-{ram}.log"
    (target / name).write_text(log, encoding="utf-8")
    if "High memory allocator: Out of memory" in log and "Seven Genesis" not in log:
        result = "Memória insuficiente no carregador"
    elif all(token in log for token in ("BOOT x86_64 UEFI", "DISCO IDE setores=32768",
                                       "MIDIA instalador=true", "GENESIS_READY")) and "PANIC" not in log:
        result = "OK"
    else:
        result = "Falha sem diagnóstico"
    print(ram, "MiB", result, flush=True)
    return dict(memoria_mib=ram, resultado=result, log=name, log_sha256=digest(log.encode()))


def main():
    iso = OUT / "seven-genesis.iso"
    target = OUT / "memoria-uefi"
    target.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(prefix="genesis-fat-") as tmp:
        disk, _ = make_disk(Path(tmp), "normal")
        before = digest(disk.read_bytes())
        rows = []
        for ram in (128, 160, 192, 256):
            rows.append(boot(iso, disk, ram, target))
            require(before == digest(disk.read_bytes()), "FAT16 alterado")
    report = dict(iso_sha256=digest(iso.read_bytes()), disco_sha256=before, testes=rows,
                  limite="Sondagem adicional em i440FX com IDE e UEFI. Só verifica a chegada à mesa.")
    (target / "resultados.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)
                                             + "\n", encoding="utf-8")
    require(all(row["resultado"] == "OK" for row in rows),
            "Um ou mais tamanhos de memória falharam. Consulte memoria-uefi/resultados.json.")


if __name__ == "__main__":
    main()
