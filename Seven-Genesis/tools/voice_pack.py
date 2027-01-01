#!/usr/bin/env python3
"""Gera espectros de referência e sinais de ensaio. Nenhuma entrada física."""
import argparse
import ctypes as C
from pathlib import Path
import subprocess
import tempfile
import espeakng_loader

root=Path(__file__).resolve().parents[1]
terms=['ajuda','privacidade','documentação','atalhos','notícias','previsão do tempo',
       'música','vídeos','YouTube','GitHub','Gmail','Google Drive','Figma','Seven OS']
samples=bytearray()
lib=espeakng_loader.load_library()

@C.CFUNCTYPE(C.c_int, C.c_void_p,C.c_int,C.c_void_p)
def sink(p,n,_):
    if p and n>0:
        samples.extend(C.string_at(p,n*2))
    return 0

def start():
    rate=lib.espeak_Initialize(2,0,str(Path(espeakng_loader.get_data_path()).parent).encode(),0)
    if rate!=22050:
        raise RuntimeError(rate)
    lib.espeak_SetSynthCallback(sink)
    if lib.espeak_SetVoiceByName(b'pt-br'):
        raise RuntimeError('Falta a voz em português brasileiro')

def sound(text,speed,pitch,frequency=8000):
    data=text.encode()
    samples.clear()
    lib.espeak_SetParameter(1,speed,0)
    lib.espeak_SetParameter(3,pitch,0)
    if lib.espeak_Synth(data,len(data)+1,0,1,0,1,0,0):
        raise RuntimeError(text)
    raw=subprocess.run(['ffmpeg','-loglevel','error','-f','s16le','-ar','22050','-ac','1',
                        '-i','pipe:0','-f','s16le','-ar',str(frequency),'-ac','1','pipe:1'],
                       check=True,input=bytes(samples),stdout=subprocess.PIPE).stdout
    if len(raw)<frequency//4:
        raise RuntimeError('Sem fala')
    return raw

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--check',action='store_true')
    args=ap.parse_args()
    start()
    with tempfile.TemporaryDirectory() as d:
        exe=Path(d)/'voice-pack'
        subprocess.run(['rustc','-O','--edition=2021','tools/voice_pack.rs','-o',exe],check=True,cwd=root)
        raw=bytearray()
        for speed,pitch in [(160,50),(135,33),(190,64),(160,78)]:
            for i,term in enumerate(terms):
                raw.append(i)
                raw.extend(sound(term,speed,pitch)[:40000].ljust(40000,bytes(1)))
        out=subprocess.run([exe],input=raw,stdout=subprocess.PIPE,check=True).stdout
        dest=root/'assets/orbit/voz.bin'
        if args.check:
            if dest.read_bytes()!=out: raise RuntimeError('Banco de voz divergente')
        else:
            dest.write_bytes(out)
        print(len(out),'bytes de referências acústicas')
if __name__=='__main__':
    main()
