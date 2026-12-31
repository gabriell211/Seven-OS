"""Organiza as evidências publicáveis de uma execução para cada imagem."""
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import shutil
import hashlib
import subprocess
import sys
from resumo import row

def compactar(d,p):
    r=int((d/'ready').read_text())
    first=r-5
    last=int((d/'frames.tsv').read_text().splitlines()[-1].split()[0])
    for n,title in [(first,'antes'),(r,'painel'),(r+5,'confirmacao'),(last,'sessao')]:
        shutil.copyfile(d/'frames'/f'{n:04d}.jpg',p/(title+'.jpg'))
    # Índice visual de todas as amostras até a segunda captura do painel.
    images=sorted((d/'frames').glob('*.jpg'))
    images=[f for f in images if int(f.stem)<=r+5]
    cols=8
    tile=112
    h=88
    sheet=Image.new('RGB',(cols*tile,h*((len(images)+cols-1)//cols)),'#161e2b')
    pen=ImageDraw.Draw(sheet)
    for i,f in enumerate(images):
        x=tile*(i%cols)
        y=h*(i//cols)
        n=int(f.stem)
        with Image.open(f) as im:
            im.thumbnail((tile-4,h-21))
            sheet.paste(im,(x+2,y+1))
        pen.text((x+2,y+h-18),f'{n} s',fill='#5ae7c4' if n in [r,r+5] else '#e3e8ed')
    sheet.save(p/'indice.jpg',quality=83,optimize=True)

def export(os,base):
    d=Path('results')/os
    print(row(d))
    p=base/os
    p.mkdir(parents=True,exist_ok=True)
    for name in ['cmd.json','frames.tsv','ready','go','serial.log','utc','qemu.log']:
        shutil.copyfile(d/name,p/name)
    shutil.copyfile(os+'.sha',p/'preparo.sha')
    compactar(d,p)

if __name__=='__main__':
    dest=Path('dados')
    for name in ('ubuntu','mint','seven'):
        export(name,dest)
    shutil.copyfile('ab.log',dest/'ab.log')
    with open('resumo.csv','w') as f:
        subprocess.run([sys.executable,'resumo.py','dados/ubuntu','dados/mint','dados/seven'],stdout=f,check=True)
