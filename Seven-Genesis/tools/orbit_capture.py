#!/usr/bin/env python3
"""Grava a primeira abertura em QEMU. Sem interpolação, composição ou áudio."""
import argparse
import json
from pathlib import Path
import subprocess
import time
from check import CASES, OUT, digest, require, run
from console_checks import expect, send_key, snapshot

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--iso',type=Path,default=OUT/'configuracoes/painel-1280x720.iso')
    iso=ap.parse_args().iso.resolve()
    folder=OUT/'orbit-video'
    folder.mkdir(parents=True,exist_ok=True)
    metadata={'iso_sha256':digest(iso.read_bytes()),'resolucao':'1280x720','firmware':'BIOS'}

    def script(send,tty,record,path,png,desktop):
        del tty,png
        mark=record.stat().st_size
        send_key(send,'f9')
        expect(record,mark,'PARTICULAS inicio')
        frames=[]
        deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            p=snapshot(send,path)
            now=time.monotonic()
            if p!=desktop and (not frames or p!=frames[-1][1]):
                frames.append((now,p))
            if b'PARTICULAS fim' in record.read_bytes()[mark:]:
                break
            time.sleep(.016)
        time.sleep(.30)
        final=snapshot(send,path)
        require(b'PARTICULAS fim' in record.read_bytes()[mark:] and len(frames)>12,'Ciclo insuficiente')
        final.save(folder/'inicio.png')
        frames.append((time.monotonic(),final))
        # A espera para verificar o último quadro não muda o ritmo da gravação.
        start=frames[0][0]
        times=[round((t-start)*1000) for t,_ in frames]
        metadata['amostras_ms']=times
        metadata['quadros_rgb_sha256']=[digest(p.tobytes()) for _,p in frames]
        metadata['fps_arquivo']=30
        metadata['pausa_final_ms']=1300
        clip=folder/'Seven-Orbit.mp4'
        with subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pixel_format','rgb24',
                               '-video_size','1280x720','-framerate','30','-i','pipe:0','-an',
                               '-c:v','libx264','-crf','14','-threads','2','-pix_fmt','yuv420p',
                               '-movflags','+faststart',str(clip)],stdin=subprocess.PIPE) as process:
            index=0
            for n in range((times[-1]+1300)*30//1000):
                while index+1<len(times) and times[index+1]*30<=1000*n:
                    index+=1
                process.stdin.write(frames[index][1].tobytes())
            process.stdin.close()
            require(process.wait()==0,'Falha no codificador')
        metadata['video_sha256']=digest(clip.read_bytes())
        send_key(send,'esc')
        expect(record,mark,'FECHAR Seven Orbit')
        (folder/'interacao.log').write_bytes(record.read_bytes()[mark:])

    run(iso,CASES[0],folder,[],'normal',resolution=(1280,720),script=script,
        network=None,rtc='2026-12-30T21:48:00')
    (folder/'captura.json').write_text(json.dumps(metadata,indent=2)+'\n')
    print(len(metadata['amostras_ms']),'quadros distintos observados no QEMU')
if __name__=='__main__':
    main()
