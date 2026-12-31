"""Registra o tempo nominal da primeira captura com o painel visível."""
from pathlib import Path
import sys
from PIL import Image
from hashlib import sha256
d=Path('results')/sys.argv[1]
r=int(sys.argv[2])
for n in [r-5,r,r+5]:
    f=d/'frames'/f'{n:04d}.jpg'
    with Image.open(f) as im:
        im.verify()
    print(f, sha256(f.read_bytes()).hexdigest())
tmp=d/'ready.tmp'
tmp.write_text(str(r)+'\n')
tmp.replace(d/'ready')
