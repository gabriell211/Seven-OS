#!/usr/bin/env python3
"""Mede o repouso do QEMU em Linux e a resposta da serial a F3 e Esc."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import time

from check import CASES, OUT, QEMU, digest, require, run
from console_checks import changed, snapshot

DEST = OUT / 'repouso'
PIT = b'TEMPORIZADOR PIT hz=250'
HZ = os.sysconf('SC_CLK_TCK')
INTERVAL = 2.5


def ticks(path):
    # O nome da tarefa (campo 2) admite espaços e parênteses. A parte
    # posterior começa em state (campo 3). utime e stime são os campos 14 e 15.
    fields = path.read_bytes().rsplit(b')', 1)[1].split()
    return int(fields[11]) + int(fields[12])


def idle(send, folder):
    cpus = send('query-cpus-fast')
    require(len(cpus) == 1, 'Este ensaio requer uma única vCPU')
    tid = cpus[0]['thread-id']
    status = Path(f'/proc/{tid}/status').read_text()
    pid = int(re.search(r'^Tgid:\s+(\d+)$', status, re.M)[1])
    process = Path(f'/proc/{pid}/stat')
    vcpu = Path(f'/proc/{pid}/task/{tid}/stat')

    # Sem capturas, consultas QMP ou eventos de entrada no intervalo medido.
    require(send('query-status')['running'], 'VM parada antes da medição')
    t0 = time.monotonic_ns()
    p0, v0 = ticks(process), ticks(vcpu)
    time.sleep(INTERVAL)
    dp, dv = ticks(process) - p0, ticks(vcpu) - v0
    elapsed = (time.monotonic_ns() - t0) / 1e9
    require(elapsed >= 2 and dp >= 0 and dv >= 0, 'Amostra de CPU inválida')
    require(send('query-status')['running'], 'VM parada após a medição')

    # Amostrar diretamente o estado do processador, fora da janela de CPU.
    # O espaçamento entre amostras não é múltiplo do período de 4 ms do PIT.
    samples = []
    lines = []
    for _ in range(9):
        time.sleep(.027)
        regs = send('human-monitor-command', **{'command-line': 'info registers', 'cpu-index': 0})
        match = re.search(r'^.*\bHLT=([01])\b.*$', regs, re.M)
        require(match, 'QEMU não informou o estado HLT')
        samples.append(int(match[1]))
        lines.append(match[0].strip())
    (folder / 'registradores.log').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return dict(intervalo_s=round(elapsed, 6), ticks_qemu=dp, ticks_vcpu=dv,
                cpu_qemu_pct=round(100 * dp / (HZ * elapsed), 3),
                cpu_vcpu_pct=round(100 * dv / (HZ * elapsed), 3),
                amostras_hlt=samples, em_hlt=sum(samples))


def key_latency(send, serial, key, marker):
    # O auxiliar send_key inclui uma pausa fixa. Aqui o cronômetro abrange
    # somente a solicitação QMP até observar a linha completa recebida na UART.
    with serial.open('rb') as stream:
        stream.seek(0, os.SEEK_END)
        start = time.monotonic_ns()
        send('send-key', keys=[dict(type='qcode', data=key)], **{'hold-time': 35})
        received = b''
        while True:
            received += stream.read()
            elapsed = time.monotonic_ns() - start
            require(b'PANIC' not in received and b'ERRO' not in received, repr(received))
            if marker + b'\r\n' in received:
                return round(elapsed / 1e6, 3)
            require(elapsed < 6_000_000_000, f'Sem resposta a {key}: {received[-300:]!r}')
            time.sleep(.0005)


def exercise(iso, case, baseline=False):
    label = case[0].lower() + ('/antes' if baseline else '')
    folder = DEST / label
    folder.mkdir(parents=True, exist_ok=True)
    results = {}
    captures = {}

    def script(send, tty, serial, path, png, original):
        start = serial.stat().st_size
        boot = serial.read_bytes().splitlines()
        timers = [line for line in boot if line.startswith(b'TEMPORIZADOR PIT ')]
        require(timers == ([] if baseline else [PIT]), f'Marcador PIT inesperado em {label}: {timers}')
        results.update(pit_hz=None if baseline else 250, **idle(send, folder))
        if not baseline:
            require(results['em_hlt'] > 0, f'Nenhuma amostra em HLT em {label}')

        pixels = original.tobytes()

        def capture(name, restored):
            last = None
            deadline = time.monotonic() + 6
            while time.monotonic() < deadline:
                time.sleep(.1)
                frame = snapshot(send, path)
                raw = frame.tobytes()
                if frame.size == original.size and raw == last:
                    ready = raw == pixels if restored else changed(frame, pixels) > frame.width * frame.height // 10
                    if ready:
                        frame.save(folder / f'{name}.png')
                        captures[name] = digest(raw)
                        return
                last = raw
            raise RuntimeError(f'Quadro não confirmado em {label}/{name}')

        results['latencia_f3_ms'] = key_latency(send, serial, 'f3', b'JANELA Terminal')
        capture('terminal', False)
        results['latencia_esc_ms'] = key_latency(send, serial, 'esc', b'FECHAR Terminal')
        capture('restaurada', True)
        log = serial.read_bytes()[start:].decode().replace('\r', '')
        (folder / 'interacao.log').write_text(log, encoding='utf-8')
        require('TERMINAL_READY\n' in log and not any(t in log for t in ('PANIC', 'ERRO')), log)

    report = run(iso, case, folder, [], 'normal', script=script)
    report.update(ensaio=label, capturas=captures, **results)
    print(f"{label}  CPU QEMU {report['cpu_qemu_pct']}%  vCPU {report['cpu_vcpu_pct']}%  "
          f"HLT {report['em_hlt']}/9  F3 {report['latencia_f3_ms']} ms  "
          f"Esc {report['latencia_esc_ms']} ms", flush=True)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--iso', type=Path, default=OUT / 'seven-genesis.iso')
    parser.add_argument('--baseline', type=Path, help='ISO anterior sem PIT para comparação local')
    args = parser.parse_args()
    data = dict(iso_sha256=digest(args.iso.read_bytes()), acelerador='TCG', cpu='qemu64', vcpus=1,
                qemu=subprocess.check_output([QEMU, '--version'], text=True).splitlines()[0],
                ticks_host_por_segundo=HZ,
                uso_cpu='Tempo de CPU do QEMU e da thread vCPU, cada um em % de um núcleo lógico.',
                latencia='Do envio da tecla via QMP até a linha JANELA ou FECHAR na serial, em ms.',
                testes=[])
    if args.baseline:
        data['baseline_iso_sha256'] = digest(args.baseline.read_bytes())
    # Uma VM por vez, com a mesma máquina, firmware, GPU e RAM de cada par.
    for case in CASES[:2]:
        before = exercise(args.baseline.resolve(), case, True) if args.baseline else None
        row = exercise(args.iso.resolve(), case)
        if before:
            row['antes'] = before
            row['queda_cpu_qemu_pp'] = round(before['cpu_qemu_pct'] - row['cpu_qemu_pct'], 3)
            row['capturas']['antes/' + before['caso']] = before['pixels_rgb_sha256']
            for name, value in before['capturas'].items():
                row['capturas']['antes/' + name] = value
        data['testes'].append(row)
    (DEST / 'resultados.json').write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n',
                                          encoding='utf-8')


if __name__ == '__main__':
    main()
