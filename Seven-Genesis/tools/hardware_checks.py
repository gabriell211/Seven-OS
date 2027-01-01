"""Testes no QEMU sem saída para a internet. Requer a imagem de laboratório."""
import argparse
import json
from concurrent.futures import ThreadPoolExecutor

from check import CASES, NICS, OUT, compare, digest, require, run
from console_checks import click, expect, move, send_key
from icon_checks import steady
from network_checks import exercise


def ethernet(nic):
    iso = OUT / 'seven-genesis.iso'
    dest = OUT / 'hardware' / nic
    rows = [exercise(iso, case, dest, False, '2026-12-30T10:07:00', nic) for case in CASES[:2]]
    compare(rows)
    require(rows[0]['capturas'] == rows[1]['capturas'], 'Conteúdo divergente')
    report = dict(iso_sha256=digest(iso.read_bytes()), placa=nic, testes=rows)
    (dest / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')
    print('BIOS e UEFI OK', nic, flush=True)


def peripherals(model):
    iso = OUT / 'seven-genesis.iso'
    dest = OUT / 'hardware' / model
    rows = []
    for fw, machine, gpu, edu, ram in CASES[:2]:
        folder = dest / fw.lower()
        folder.mkdir(parents=True, exist_ok=True)

        def script(send, tty, record, path, png, desktop):
            mark = record.stat().st_size
            try:
                send_key(send, "f6")
                expect(record, mark, "USB teclado ativo")
                expect(record, mark, "JANELA Ajustes")
                send_key(send, "3")
                expect(record, mark, "CONFIG pagina=3")
                devices = steady(send, path, lambda im: im.tobytes() != desktop.tobytes(), "Dispositivos")
                devices.save(folder / 'dispositivos.png')
                send_key(send, "i")
                expect(record, mark, "CONFIG pagina=13")
                report = steady(send, path, lambda im: im.tobytes() != devices.tobytes(), "Relatório")
                report.save(folder / 'relatorio.png')
                move(send, "x", 20)
                click(send)
                expect(record, mark, "USB mouse ativo")
                expect(record, mark, "CLIQUE 532 384")
                back = record.stat().st_size
                send_key(send, "esc")
                expect(record, back, "CONFIG pagina=3")
                steady(send, path, lambda im: im.tobytes() == devices.tobytes(), "Retorno")
            finally:
                log = record.read_bytes()[mark:].decode(errors="replace").replace("\r", "")
                (folder / "entrada.log").write_text(log)
            require("PANIC" not in log and log.count("CLIQUE ") == 1, log)

        if model == "rv100":
            gpu = "ati-vga,model=rv100"
        case = fw, machine, gpu, edu, ram
        rows.append(run(iso, case, folder, [], 'normal', usb="piix3" if model == "rv100" else model,
                        script=script))
    compare(rows)
    report = dict(iso_sha256=digest(iso.read_bytes()), modelo=model, testes=rows)
    (dest / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')
    print('BIOS e UEFI OK', model, flush=True)


def double_click(size):
    # Imagens com a resolução selecionada no Limine, mesmo kernel de laboratório.
    profile = OUT / "hardware" / ("duplo-" + size)
    profile.mkdir(parents=True, exist_ok=True)
    iso = OUT / 'seven-genesis.iso'
    rows = []
    resolution = tuple(map(int, size.split("x")))
    for case in CASES[:2]:
        expected = [f'DUPLO {fmt} retorno=42 texto=Ola do {fmt.upper()}' for fmt in ('elf','exe','apk')]
        row = run(iso, case, profile, expected, 'normal', usb='piix3', resolution=resolution)
        interaction = (profile / (row['caso'] + '-mouse.log')).read_text()
        require('USB mouse ativo' in interaction and 'USB teclado ativo' in interaction, interaction)
        rows.append(row)
    compare(rows)
    report = dict(iso_sha256=digest(iso.read_bytes()), testes=rows)
    (profile / 'resultados.json').write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')
    print("BIOS e UEFI OK duplo clique USB", size, flush=True)


def exercise_model(model):
    if model in NICS:
        ethernet(model)
    else:
        peripherals(model)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    models = [*NICS, "piix3", "piix4", "rv100"]
    parser.add_argument('modelos', nargs='*')
    parser.add_argument('--duplo', choices=['800x600','1024x768','1280x720'])
    args = parser.parse_args()
    if args.duplo:
        double_click(args.duplo)
    else:
        if set(args.modelos) - set(models):
            parser.error("Modelo ausente da matriz de hardware")
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(exercise_model, dict.fromkeys(args.modelos or models)))
