#!/usr/bin/env python3
"""Use dois clones com as revisões indicadas. Não modifica os clones."""
import sys
import difflib
import subprocess
from auditar import listing,seven
up='ce1e0223d8ad4211275c82a17ed6d43ab81e13d9'
initial='073b365c34b61c722f580addea33ae32af3fe725'

def delta(a,b,name):
    names={n.lower() for n in b}
    changes=[]
    for p in sorted(set(a)|set(b)):
        if p.startswith(('seven/','.github/')) or a.get(p)==b.get(p):
            continue
        if p not in a:
            kind='added'
        elif p not in b:
            kind='missing-S' if p.endswith('.S') else 'missing-case' if p.lower() in names else 'missing'
        elif a[p][1]!=b[p][1]:
            kind='changed'
        elif a[p][0]=='120000':
            kind='symlink'
        else:
            kind='mode'
        changes.append((kind,p))
    with open(name,'w') as out:
        print('classe','caminho',sep='\t',file=out)
        for kind,p in changes:
            print(kind,p,sep='\t',file=out)
    return changes

def show(repo,ref,p):
    return subprocess.check_output(['git','-C',repo,'show',ref+':'+p]).decode().splitlines(True)

if __name__=='__main__':
    seven_repo,linux_repo=sys.argv[1:]
    a=listing(linux_repo,up)
    b=listing(seven_repo,initial)
    c=listing(seven_repo,seven)
    delta(a,c,'delta-base.tsv')
    own=delta(b,c,'apos-importacao.tsv')
    with open('identidade.patch','w') as f:
        for kind,p in own:
            if kind=='added' and a[p]==c[p]:
                continue
            f.writelines(difflib.unified_diff(show(linux_repo,up,p),show(seven_repo,seven,p),
                                              fromfile='a/'+p,tofile='b/'+p))
