#!/usr/bin/env python3
"""Cruza os resultados do instalador e da leitura ZFS com o núcleo medido."""
from collections import Counter
import json
import os
from pathlib import Path
import re
import subprocess
from zfs_bench import ROOT, digest
import brand_checks

OUT = Path(os.environ.get('GENESIS_OUT', ROOT / 'out')).resolve()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def interaction(iso, template, installed):
    """Vincular as provas de interação ao disco produzido pela instalação simples."""
    def cases(name):
        data = json.loads((OUT/name/'resultados.json').read_text())
        require(data['iso_sha256'] == iso and data['sistema_sha256'] == template
                and not data['rede'], f'Origem divergente em {name}')
        return data['testes']

    counts = {key: Counter() for key in ('dois-discos', 'reinicio', 'reinicio_duplo',
                                          'clones', 'cliques-iniciais', 'energia', 'entrada', 'cadastro', 'sessao', 'cadastro-bloqueado', 'contas', 'pastas-visuais')}
    targets = cases('dois-discos')
    require(Counter((r['firmware'], r['cenario']) for r in targets)
            == {(f, s): 1 for f in installed for s in ('vazio', 'divergente')},
            'Combinações de dois discos incompletas')
    for row in targets:
        fw = row['firmware']
        before, after = row['antes_sha256'], row['depois_sha256']
        w0, w1 = row['bytes_gravados_desde_menu']
        require(row['resultado'] == 'OK' and row['destino'] == 1 and len(set(row['pci'])) == 2
                and before[0] == after[0] and w0 == 0, 'Destino incorreto ou disco vizinho alterado')
        counts['dois-discos'][fw] += 1
        for stage in ('voltar', 'antes_da_acao'):
            require(all(a['wr_operations'] == b['wr_operations'] for a, b in
                        zip(row['qmp']['menu'], row['qmp'][stage], strict=True)),
                    'Gravação antes da confirmação')
        if row['cenario'] == 'divergente':
            require(row['recusado'] and before == after and w1 == 0
                    and 'reinicio' not in row, 'A divergência não impediu a cópia')
            continue
        require(not row['recusado'] and after[1] == installed[fw] and w1 > 0
                and row['reinicio']['disco_sha256'] == after[1], 'Destino diferente da referência')
        for name in ('reinicio', 'reinicio_duplo', 'clones'):
            run = row[name]
            require(run['resultado'] == 'OK' and run['firmware'] == fw, name)
            if name != 'reinicio':
                expected = after if name == 'reinicio_duplo' else [after[1]] * 2
                require(run['antes_sha256'] == run['depois_sha256'] == expected
                        and run['disco_inicial'] == 1 and run['pci'] == row['pci'],
                        'Mudança de disco durante o reinício')
            counts[name][fw] += 1
    for row in cases('cliques-iniciais'):
        fw = row['firmware']
        write, power = row['qmp_bytes_gravados'], row['energia']
        require(row['resultado'] == 'OK' and row['cliques'] and row['ajustes']['nome_abnt2']
                and row['antes']['sha256'] == installed[fw]
                and write['inicio'] == write['resumo'] and write['fim'] - write['inicio'] == 1536,
                'Perfil divergente na prova por mouse')
        require(power['firmware'] == fw and power['estado_qmp'] == 'shutdown'
                and power['disco_intacto'] and power['reinicio_pelo_disco']
                and power['inicializacoes'] == 2, 'Reinício ou desligamento incompleto')
        entry = row['desbloqueio']
        require(entry['disco'] == row['disco'] and entry['resultado'] == 'OK'
                and entry['firmware'] == fw, 'Entrada pelo mouse divergente')
        counts['entrada'][fw] += 1
        counts['cliques-iniciais'][fw] += 1
        counts['energia'][fw] += power['inicializacoes']
    views = cases('pastas-visuais')
    for size in ('800x600', '1280x720'):
        pair = [row for row in views if row['resolucao'] == size]
        require(len(pair) == 2 and {r['firmware'] for r in pair} == {'BIOS', 'UEFI'}
                and all(r['resultado'] == 'OK' for r in pair)
                and pair[0]['telas'] == pair[1]['telas'] and len(set(pair[0]['telas'].values())) == 4,
                f'Capturas de Arquivos incompletas em {size}')
    counts['pastas-visuais'].update(r['firmware'] for r in views)
    for row in cases('contas'):
        require(row['resultado'] == 'OK', 'Erro de gerenciamento do perfil')
        counts['contas'][row['firmware']] += 1
    for row in cases('cadastro-bloqueado'):
        require(row['resultado'] == 'OK', 'Sessão sem cadastro liberada')
        counts['cadastro-bloqueado'][row['firmware']] += 1
    for row in cases('sessoes'):
        first, session = row['cadastro'], row['sessao']
        fw = session['firmware']
        require(first['resultado'] == session['resultado'] == 'OK' and first['firmware'] == fw
                and row['antes'] == row['depois'] == first['disco'] and session['desbloqueios'] == 3
                and session['retomada_intacta'] and session['cancelamento_intacto']
                and session['nova_sessao_sem_nota'], 'Sessão local divergente')
        counts['cadastro'][fw] += 1
        counts['sessao'][fw] += 1
    for key, count in counts.items():
        n = 2 if key in ('dois-discos', 'energia', 'contas', 'pastas-visuais') else 1
        require(count == {'BIOS': n, 'UEFI': n}, f'Firmware ausente em {key}')
    return counts


def main():
    subprocess.run(['sha256sum', '--quiet', '-c', 'SHA256SUMS'], cwd=OUT, check=True)
    hashes = {name: digest(OUT / name) for name in ['seven-genesis.iso','genesis.elf','sistema.raw','sistema-gpt.raw','plano-gpt.json']}
    kernel = hashes['genesis.elf']
    iso = hashes['seven-genesis.iso']
    output = subprocess.check_output(['xorriso', '-indev', OUT / 'seven-genesis.iso',
                                      '-find', '/', '-type', 'f'], text=True, stderr=subprocess.DEVNULL)
    paths = sorted(line.strip("'") for line in output.splitlines())
    for name in ['/Seven/Instalacao/Genesis.elf', '/Seven/Instalacao/instalar.bin',
                 '/limine.conf', '/EFI/BOOT/BOOTX64.EFI']:
        require(name in paths, f'Caminho ausente {name}')
    require(not any(p.lower().startswith(('/boot/', '/etc/', '/provas/')) for p in paths),
            'Caminho obsoleto na imagem')
    plan = json.loads((OUT/'plano-gpt.json').read_text())
    module = json.loads((OUT/'capsula.json').read_text())
    require(plan['kernel_sha256'] == kernel and plan['sha256'] == hashes['sistema-gpt.raw']
            and module['gpt_sha256'] == plan['sha256'] and module['iso_sha256'] == iso
            and module['kernel_sha256'] == kernel and module['setores_por_metodo'] == 1024000
            and module['sequencial'] and module['aleatorio'] and module['versao'] == 5
            and module['v2_sha256'] == hashes['sistema.raw'] and module['setores_v2'] == 16384
            and module['modulo_bytes'] <= 940 * 1024
            and module['referencias'] == sum(module[key] for key in ('reuso_v2', 'reuso_gpt', 'setores_novos')), 'Divergência na cápsula')
    installed = {}
    verified = {}
    boot = Counter()
    for name, expected in [('instalador',10), ('telas',8), ('instalacao-negativa',8),
                           ('instalacao-gpt',8), ('zfs',12), ('carga',2)]:
        folder = OUT / name
        data = json.loads((folder / 'resultados.json').read_text())
        if name in ['instalador', 'instalacao-negativa', 'instalacao-gpt', 'zfs']:
            require(data['iso_sha256'] == iso, f'ISO diferente em {name}')
        if name == 'instalador':
            require(data['sistema_sha256'] == hashes['sistema.raw'], name)
        if name == 'instalacao-negativa':
            require(not data['laboratorio'] and not data['rede'], name)
            subprocess.run(['sha256sum','--quiet','-c','SHA256SUMS'], cwd=folder, check=True)
        if name in ['zfs','carga']:
            require(data['disco']['kernel_sha256'] == kernel, name)
        if name == 'telas':
            require(data['nucleo_sha256'] == kernel, name)
        rows = data['testes']
        require(len(rows) == expected and all(x['resultado'] == 'OK' for x in rows), name)
        count = Counter(x['firmware'] for x in rows)
        require(count == {'BIOS': expected//2, 'UEFI': expected//2}, name)
        if name == 'telas':
            for fw in ('BIOS','UEFI'):
                for size in ('800x600', '1280x720'):
                    pair = [x for x in rows if x['firmware']==fw and x['resolucao']==size]
                    require(len(pair) == 2 and len({x['iso_sha256'] for x in pair}) == 1
                            and sum(x.get('destino_intacto', False) and x['destinos_verificados'] == 2
                                    for x in pair) == 1
                            and sum(x.get('reinicio', False) for x in pair) == 1, 'Telas incompletas')
        if name == 'instalacao-gpt':
            require(data['sistema_sha256'] == plan['sha256'] and not data['rede'], name)
            require({(r['firmware'],r['cenario']) for r in rows} ==
                    {(fw,scenario) for fw in ('BIOS','UEFI')
                     for scenario in ('vazio','ocupado','retomada','divergente')}, name)
            restarted = Counter()
            for r in rows:
                if r['cenario'] in ('ocupado', 'divergente'):
                    require(r['recusado'] and r['antes_sha256'] == r['depois_sha256']
                            and not r['bytes_gravados'] and 'reinicio' not in r, name)
                else:
                    check = r['reinicio']
                    require(not r['recusado'] and r['bytes_gravados'] > 0
                            and check['resultado'] == 'OK' and r['firmware'] == check['firmware']
                            and check['disco_sha256'] == r['depois_sha256'], name)
                    restarted[r['firmware']] += 1
                    if r['cenario'] == 'vazio':
                        installed[r['firmware']] = r['depois_sha256']
            require(restarted == {'BIOS':2,'UEFI':2}, name)
            verified['reinicio-gpt'] = restarted
            boot.update(restarted)
        if name == 'carga':
            for row in rows:
                ops = [x for x in row['leituras_qmp'] if x['arquivo'].endswith('.elf')]
                require(len(ops) == 8 and all(0 < x['operacoes'] <= 1024
                        and 6144 <= x['setores'] < 6360 for x in ops), 'Regressão de E/S')
        verified[name] = count
        boot.update(count)
    welcome = json.loads((OUT/'primeiro-acesso/resultados.json').read_text())
    require(welcome['sistema_sha256'] == plan['sha256'] and not welcome['rede']
            and welcome['iso_sha256'] == iso and not welcome['iso_apos_instalar'], 'Origem do primeiro início divergente')
    installs = Counter()
    for item in welcome['testes']:
        first, second = item['primeiro'], item['reinicio']
        setup = item['instalacao']
        installs[setup['firmware']] += 1
        require(setup['resultado'] == 'OK' and setup['bytes_gravados'] > 0
                and setup['firmware'] == first['firmware']
                and setup['depois_sha256'] == installed[first['firmware']] == item['antes']['sha256']
                and second['duplos_cliques'] == 3
                and item['leitura']['disco'] == second['disco']
                and item['recuperado']['disco'] == item['interrupcao']
                and item['interrupcao']['setores_alterados'] == [1025, 1026, 1029]
                and first['firmware'] == second['firmware'] and first['disco'] == second['disco']
                and first['disco']['setores_alterados'] == [1025, 1026],
                'A cópia usada no primeiro acesso difere da instalação')
    require(installs == {'BIOS':1,'UEFI':1}, 'Instalação anterior ao primeiro início incompleta')
    verified['assistente-instalacao'] = installs
    boot.update(installs)
    for stage in ('primeiro', 'reinicio', 'leitura', 'recuperado'):
        rows = [r[stage] for r in welcome['testes']]
        count = Counter(r['firmware'] for r in rows)
        require(count == {'BIOS':1,'UEFI':1}, 'Falta firmware no primeiro acesso')
        for row in rows:
            writes = row['qmp_bytes_gravados']
            require(row['resultado'] == 'OK' and row['ajustes']['br'] and row['ajustes']['tema'] == 1
                    and row['somente_leitura'] == (stage in ('leitura', 'recuperado'))
                    and (stage != 'primeiro' or writes['resumo'] == writes['inicio'])
                    and writes['fim'] - writes['inicio'] == (1536 if stage == 'primeiro' else 0),
                    'Preferências do primeiro acesso divergentes')
        boot.update(count)
        verified['assistente-' + stage] = count
    stats = json.loads((OUT/'memoria/depois.json').read_text())
    for path, sha in stats['fontes_sha256'].items():
        if path.startswith('src/zfs') or path in ('Cargo.lock','Cargo.toml'):
            require(digest(ROOT/path)==sha, f'Fonte medida divergente {path}')
    large = json.loads((OUT/'memoria/grandes.json').read_text())
    for path, sha in large['depois']['fontes_sha256'].items():
        if path.startswith('src/zfs'):
            require(digest(ROOT/path)==sha, f'Leitor diferente na prova de carga {path}')
    require(large['depois']['elf_3_mib']['temporarios_no_pico_bytes'] <= 8192,
            'Orçamento de temporários excedido')
    result = re.search(r'test result: ok\. (\d+) passed; 0 failed; 0 ignored;',
                       (OUT/'testes.log').read_text())
    require(result, 'Resultado Rust incompleto')
    require(boot == {'BIOS':31, 'UEFI':31}, 'Contagem de inicializações divergente')
    for key, count in interaction(iso, plan['sha256'], installed).items():
        boot.update(count)
        verified[key] = count
    require(boot == {'BIOS':47, 'UEFI':47}, 'Contagem final divergente')
    marks = brand_checks.verify(OUT)
    (OUT/'marca.json').write_text(json.dumps(marks, ensure_ascii=False, indent=2)+'\n')
    summary = dict(marcas_verificadas=len(marks), arquivos=hashes, arquivos_na_iso=paths,
                   qemu=subprocess.check_output([os.environ.get('QEMU','qemu-system-x86_64'),
                                                 '--version'], text=True).splitlines()[0],
                   inicializacoes=boot, por_bateria=verified,
                   testes_rust=int(result[1]), capturas=len(list(OUT.rglob('*.png'))))
    (OUT/'estrutura.json').write_text(json.dumps(summary, ensure_ascii=False, indent=2)+'\n')
    manifest = OUT / 'estrutura.sha256'
    files = sorted(p for p in OUT.rglob('*') if p.is_file() and p != manifest)
    manifest.write_text(''.join(f'{digest(p)}  {p.relative_to(OUT)}\n' for p in files))
    print(boot.total(), 'inicializações e', summary['capturas'], 'capturas verificadas.')


if __name__=='__main__':
    main()
