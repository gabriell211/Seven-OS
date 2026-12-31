#!/usr/bin/env python3
"""Recalcula as medições a partir das capturas marcadas e dos registros seriais."""
import csv
import json
from pathlib import Path
import re
import hashlib
from statistics import median
import sys
from window import periods, choose

def verify(ok, what):
    if not ok:
        raise ValueError(what)

def metric(lines, name, success, expected):
    data=[s for s in lines if s.startswith(name+' rodada=')]
    if name+' OK quadros_validados='+str(expected) not in lines or success+'_RC 0' not in lines:
        return 'ND'
    verify(len(data)==3,name)
    values=[]
    for i,s in enumerate(data,1):
        fields=dict(item.split('=',1) for item in s.split()[1:])
        verify(int(fields['rodada'])==i,name)
        if name=='PARTIDA':
            verify((fields['soma'],fields['placar'],fields['defesas'],fields['bonus'])==
                   ('ccdd575b','6x5','2','1'),name)
        values.append(float(fields['ms_quadro']))
    return median(values)

def row(d):
    r=int((d/'ready').read_text())
    with (d/'frames.tsv').open() as f:
        table={int(x['frame']):x for x in csv.DictReader(f,delimiter='\t')}
    verify(all(t in table for t in [r-5,r,r+5]),'capturas')
    raw=(d/'serial.log').read_text().splitlines()
    lines=[x.split(' ',1)[1] for x in raw if ' ' in x]
    verify('FINISHED' in lines and 'VCPU 2' in lines,'coleta incompleta')
    blocks=[x.split()[3] for x in lines if x.startswith('BLOCK ')]
    block_ok=sorted(blocks)==sorted(config(d)[:2])
    first=next(periods(raw,r),None)
    idle=choose(raw,r)
    tx=all(any(s.startswith('TX OK stage='+key+' ') for s in lines)
           for key in ('install','invalid-digest','update','rollback'))
    tx=tx and 'TX_RC 0' in lines and any(s.startswith('TX PASS ') for s in lines)
    def number(w,k):
        return round(w[k],3) if w else 'ND'
    return dict(sistema=d.name,anterior_s=table[r-5]['request_s'],desktop_s=table[r]['response_s'],
                ram_60_MiB=number(first,'ram'),repouso_inicio_s=number(idle,'start'),
                repouso_fim_s=number(idle,'end'),cpu_ociosa_pct=number(idle,'cpu_idle'),
                ram_repouso_MiB=number(idle,'ram'),swap_max_MiB=number(idle,'swap'),
                partida_ms=metric(lines,'PARTIDA','PARTIDA',540),
                cena_ms=metric(lines,'GRAPH','GRAPH',61),pacote='OK' if tx else 'FALHA',discos='OK' if block_ok else 'FALHA')

def config(d):
    manifest=d/'preparo.sha'
    if not manifest.exists():
        manifest=Path(d.name+'.sha')
    hashes=[x.split()[0] for x in manifest.read_text().splitlines()]
    verify(len(hashes)==7,'hashes incompletos')
    for i,tag in enumerate(['usb','virtio']):
        block=('bench-'+tag+chr(10)).encode().ljust(4096,bytes(1))
        verify(hashes[i]==hashlib.sha256(block).hexdigest(),'hash de disco')
    a=json.loads((d/'cmd.json').read_text())
    common='rdinit=/init-wrap systemd.wants=bench.service console=tty12 systemd.show_status=false quiet loglevel=3'
    params={'seven':'rootfstype=ramfs seven.live=1', 'mint':'boot=casper username=mint hostname=mint fsck.mode=skip noprompt', 'ubuntu':'boot=casper fsck.mode=skip noprompt'}
    name=a[a.index('-kernel')+1].removesuffix('.kernel')
    verify(a[a.index('-append')+1]==params[name]+' '+common, 'parâmetros de partida')
    for key in ('-kernel','-initrd','-append','-qmp','-serial'):
        a[a.index(key)+1]='*'
    return hashes[:2]+hashes[-2:]+[re.sub('^file=[^,]+[.]iso,','file=*.iso,',v) for v in a]

if __name__=='__main__':
    folders=list(map(Path,sys.argv[1:])) or [Path('results')/name for name in ('ubuntu','mint','seven')]
    for d in folders:
        verify(config(d)==config(folders[0]),'configuração de VM divergente')
    rows=[row(d) for d in folders]
    csvout=csv.DictWriter(sys.stdout,fieldnames=list(rows[0]),lineterminator='\n')
    csvout.writeheader()
    csvout.writerows(rows)
