#!/usr/bin/env python3
"""Materialize a full ISO. Require byte ranges, correct lengths and a pinned whole-file SHA-256."""
import concurrent.futures as cf, os,sys,hashlib,time,urllib.request as u
from pathlib import Path
images={
 "mint":(3091660800,"a081ab202cfda17f6924128dbd2de8b63518ac0531bcfe3f1a1b88097c459bd4",[
 "https://pub.linuxmint.io/stable/22.3/linuxmint-22.3-cinnamon-64bit.iso",
 "https://mirror.csclub.uwaterloo.ca/linuxmint/stable/22.3/linuxmint-22.3-cinnamon-64bit.iso",
 "https://mirrors.kernel.org/linuxmint/stable/22.3/linuxmint-22.3-cinnamon-64bit.iso"]),
 "ubuntu":(6250332160,"4da4a0c9035da8e68a59a838674f403f0a54472c78a83b4fb7f78d03588f85a7",[
 "https://releases.ubuntu.com/24.04/ubuntu-24.04.5.1-desktop-amd64.iso",
 "https://mirror.math.princeton.edu/pub/ubuntu-iso/24.04/ubuntu-24.04.5.1-desktop-amd64.iso",
 "https://mirrors.edge.kernel.org/ubuntu-releases/24.04/ubuntu-24.04.5.1-desktop-amd64.iso"])}
name=sys.argv[1]
size,digest,urls=images[name]
out=Path(name+'.iso')
tmp=Path(name+'.part')
assert not out.exists()
chunk=8*1024*1024
f=os.open(tmp,os.O_RDWR|os.O_CREAT,0o600)
os.ftruncate(f,size)
donefile=Path(name+'.pieces')
complete={int(x) for x in donefile.read_text().split()} if donefile.exists() else set()
def load(start):
 end=min(size,start+chunk)-1
 for i in range(10):
  try:
   req=u.Request(urls[(start//chunk+i)%len(urls)],headers={'Range':f'bytes={start}-{end}','Accept-Encoding':'identity'})
   with u.urlopen(req,timeout=70) as r:
    if r.status!=206 or r.headers['Content-Range']!=f'bytes {start}-{end}/{size}':raise OSError(str((r.status,r.headers['Content-Range'])))
    b=r.read(chunk+1)
    if len(b)!=end-start+1:raise OSError(len(b))
    if os.pwrite(f,b,start)!=len(b):raise IOError('short write')
    return start
  except Exception as e:
   if i==1 or i>=6:print('retry',start,i,str(e)[:85],flush=True)
   time.sleep(1+i)
 raise OSError(start)
n=0;t=time.monotonic()
with cf.ThreadPoolExecutor(int(sys.argv[2])) as pool,donefile.open('a') as rec:
 jobs=[pool.submit(load,s) for s in range(0,size,chunk) if s not in complete]
 for job in cf.as_completed(jobs):
  print(job.result(),file=rec,flush=True)
  n+=1
  if n%12==0 or n==1:print(n,len(jobs),round(time.monotonic()-t,1),flush=True)
os.close(f)
with tmp.open('rb') as fp:
 h=hashlib.file_digest(fp,'sha256').hexdigest()
print(name,h,flush=True)
assert h==digest
tmp.rename(out)

