#!/usr/bin/env python3
"""Compara conteúdo e modos da árvore oficial com a revisão da prévia, sem checkout."""
import hashlib
from pathlib import Path
import os
import subprocess
import sys
from collections import Counter

seven='fe04e2fd9022ad359d848c607d5f891469f7f22f'
linux='30fd2ef82912c26cf3a58ad0ba6afc375fa851ac'
def oid(kind,data):
    return hashlib.sha1(kind+b' '+str(len(data)).encode()+b'\0'+data).digest()

def tree(dirpath,prefix,files):
    objects=[]
    for entry in os.scandir(dirpath):
        name=entry.name
        full=prefix+name
        if entry.is_dir(follow_symlinks=False):
            item=tree(entry.path,full+'/',files)
            if item is None:
                continue
            mode='40000'
        else:
            if entry.is_symlink():
                data=os.fsencode(os.readlink(entry.path))
                mode='120000'
            else:
                data=Path(entry.path).read_bytes()
                mode='100755' if entry.stat().st_mode & 0o100 else '100644'
            item=oid(b'blob',data)
            files[full]=(mode,item.hex())
        label=os.fsencode(name)
        key=label+b'/' if mode=='40000' else label
        objects.append((key,mode.encode()+b' '+label+b'\0'+item))
    if objects:
        return oid(b'tree',b''.join(b for _,b in sorted(objects)))

def listing(repo,ref):
    data=subprocess.check_output(['git','-C',repo,'ls-tree','-rz',ref])
    result={}
    for entry in data.split(b'\0')[:-1]:
        info,name=entry.split(b'\t',1)
        m,t,h=info.decode().split()
        if t!='blob':
            raise ValueError(name)
        result[os.fsdecode(name)]=(m,h)
    return result

def compare(a,b,path):
    tally=Counter()
    with open(path,'w') as f:
        print('classe','caminho',sep='\t',file=f)
        for name in sorted(set(a)|set(b)):
            if name.startswith(('seven/','.github/')):
                continue
            if name not in a:
                kind='so_seven'
            elif name not in b:
                kind='so_referencia'
            elif a[name][1]!=b[name][1]:
                kind='conteudo'
            elif a[name][0]!=b[name][0]:
                kind='modo'
            else:
                tally['iguais']+=1
                continue
            tally[kind]+=1
            print(kind,name,sep='\t',file=f)
    print(path,dict(tally))

if __name__=='__main__':
    repo,official=sys.argv[1:]
    a={}
    root=tree(official,'',a).hex()
    print('Linux 7.3',root)
    if root!=linux:
        raise ValueError('Confira o conteúdo e os modos do diretório extraído.')
    b=listing(repo,seven)
    compare(a,b,'delta-7.3.tsv')
