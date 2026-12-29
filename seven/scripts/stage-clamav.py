#!/usr/bin/env python3
"""Stage Seven AV on an amd64 Debian sysroot without apt, postinst, policy or data.
The selected binary versions and SHA-256 values are pinned from the Debian
trixie and forky indices authenticated by the Debian 13 automatic archive key.
Keep the 1.4 LTS patch level current. This is a reproducible release snapshot,
not a rolling installer. The optional --proof directory permits rechecking
the original signed indices from a release bundle without network access.
"""
from pathlib import Path
from hashlib import sha256
from tempfile import TemporaryDirectory
import argparse, os, shutil, subprocess

ARCHIVE = 'https://deb.debian.org/debian/'
KEYRING = '/usr/share/keyrings/debian-archive-keyring.pgp'
TRUSTED = '04B54C3CDCA79751B16BC6B5225629DF75B188BD'
PACKAGES = {
  "clamav": [
    "1.4.7+dfsg-3",
    "pool/main/c/clamav/clamav_1.4.7+dfsg-3_amd64.deb",
    "d5bf9583a7606837d6dc5e3d3e6426de53a9467143496e9762a6eb89f0a35b2e",
    "forky"
  ],
  "clamav-daemon": [
    "1.4.7+dfsg-3",
    "pool/main/c/clamav/clamav-daemon_1.4.7+dfsg-3_amd64.deb",
    "cfdd70365d4a923f240e66bb6d53ce60d477e1273ad7e58bbec7498941811b9b",
    "forky"
  ],
  "clamav-freshclam": [
    "1.4.7+dfsg-3",
    "pool/main/c/clamav/clamav-freshclam_1.4.7+dfsg-3_amd64.deb",
    "a4b5f841e909b643934e92c36d947831341dd40815529e58a6f87ae84adc21f3",
    "forky"
  ],
  "clamdscan": [
    "1.4.7+dfsg-3",
    "pool/main/c/clamav/clamdscan_1.4.7+dfsg-3_amd64.deb",
    "fd5a70a79dd23a3224089d936d177105f729c10be7f1dca65265dddc0c2d3694",
    "forky"
  ],
  "libclamav12": [
    "1.4.7+dfsg-3",
    "pool/main/c/clamav/libclamav12_1.4.7+dfsg-3_amd64.deb",
    "61633725dc64d6ed60bcb9b69d98d2609e51db203b78b16f8822f6202896a0f1",
    "forky"
  ],
  "libjson-c5": [
    "0.18+ds-1",
    "pool/main/j/json-c/libjson-c5_0.18+ds-1_amd64.deb",
    "4fbd5fb4d54c626f05d68abf38a31533fbf1bf4a87068696abe041ee9c974fe0",
    "trixie"
  ],
  "libmspack0t64": [
    "0.11-1.1+b1",
    "pool/main/libm/libmspack/libmspack0t64_0.11-1.1+b1_amd64.deb",
    "b6039006e2758fa91a0e02ea1cbeded53ae0a5955298e1b0dddbe5a91784b510",
    "trixie"
  ],
  "libpcre2-8-0": [
    "10.49-1",
    "pool/main/p/pcre2/libpcre2-8-0_10.49-1_amd64.deb",
    "854da48a72f55b3f6f20389b58a3e94bddd06dc02b2a9fadd006ccd0048d14ab",
    "forky"
  ],
  "libxml2-16": [
    "2.15.4+dfsg-1+b1",
    "pool/main/libx/libxml2/libxml2-16_2.15.4+dfsg-1+b1_amd64.deb",
    "f2b4d9acff743ff71f5409ae301452ebbb37d0d8709cf46fc9ec755d7df803ff",
    "forky"
  ]
}
COMMANDS = {
    'clamscan':'clamav', 'sigtool':'clamav', 'clamdscan':'clamdscan',
    'clamconf':'clamav-daemon', 'clamd':'clamav-daemon',
    'clamonacc':'clamav-daemon', 'freshclam':'clamav-freshclam',
}
PRIVATE = 'usr/lib/seven-av'
LIBS = 'usr/lib/x86_64-linux-gnu'

def digest(path):
    with path.open('rb') as f: return sha256(f.read()).hexdigest()

def require(ok, msg):
    if not ok: raise SystemExit(str(msg))

def check_indices(proof, tmp):
    import lzma
    for suite in sorted(set(p[3] for p in PACKAGES.values())):
        signed = proof/(suite+'.InRelease')
        verified = tmp/(suite+'.Release')
        index = proof/(suite+'.Packages.xz')
        signers = subprocess.check_output(['sqv','--keyring',KEYRING,'--cleartext',signed,'--output',verified], text=True)
        require(TRUSTED in signers.splitlines(), 'Debian 13 signature missing')
        text = verified.read_text()
        require('Codename: '+suite+'\n' in text, 'Unexpected codename')
        item = 'main/binary-amd64/Packages.xz'
        expected = [digest(index), str(index.stat().st_size), item]
        require(any(line.split()==expected for line in text.splitlines()),'Unverified '+str(index))
        wanted = {k for k,v in PACKAGES.items() if v[3]==suite}
        with lzma.open(index,'rt',encoding='utf-8') as f:
            key = ''
            fields = {}
            for line in f:
                if line.startswith('Package: '):
                    key = line[9:].strip()
                    fields = {}
                if key in wanted and not line.startswith(' ') and ': ' in line:
                    k,v = line.rstrip().split(': ',1)
                    fields[k] = v
                    if k=='SHA256':
                        require([fields[name] for name in ('Version','Filename','SHA256')]==PACKAGES[key][:3], 'Unexpected metadata for '+key)
                        wanted.remove(key)
                        if not wanted: break
        require(not wanted, 'Missing signed record for '+str(wanted))

def populate(pkgroot, stage):
    def cp(pkg,src,dst=None):
        p = pkgroot/pkg/src
        rel = dst or src
        target = stage/rel
        target.parent.mkdir(parents=True,exist_ok=True)
        require(p.is_file(), 'Missing '+str(p))
        if p.is_symlink():
            link = os.readlink(p)
            require(Path(link).name==link, 'Unexpected library link')
            target.symlink_to(link)
        else: shutil.copyfile(p,target)
        if not p.is_symlink(): target.chmod(0o755 if p.stat().st_mode & 0o111 else 0o644)
    for name, pkg in COMMANDS.items():
        sbin = name in ('clamd','clamonacc')
        rel = ('usr/sbin/' if sbin else 'usr/bin/')+name
        cp(pkg,rel,PRIVATE+'/bin/'+name)
        section = '8' if sbin else '1'
        cp(pkg,'usr/share/man/man'+section+'/'+name+'.'+section+'.gz')
        # Isolate PCRE2, XML and ClamAV without changing global library paths.
        script = stage/rel
        script.parent.mkdir(parents=True,exist_ok=True)
        script.write_text('#!/bin/sh\nexport LD_LIBRARY_PATH=/'+PRIVATE+'/lib\nexec /'+PRIVATE+'/bin/'+name+' "$@"\n',encoding='ascii')
        script.chmod(0o755)
    cp('clamav-daemon','usr/share/man/man5/clamd.conf.5.gz')
    cp('clamav-freshclam','usr/share/man/man5/freshclam.conf.5.gz')
    for pkg in sorted(PACKAGES):
        cp(pkg,'usr/share/doc/'+pkg+'/copyright')
        if not pkg.startswith('lib'): continue
        for path in sorted((pkgroot/pkg/LIBS).glob('lib*.so.*')):
            cp(pkg,LIBS+'/'+path.name,PRIVATE+'/lib/'+path.name)

def merge(stage,target):
    entries = sorted(stage.rglob('*'))
    for src in entries:
        dst = target/src.relative_to(stage)
        if not dst.is_symlink() and not dst.exists(): continue
        if src.is_symlink():
            same = dst.is_symlink() and os.readlink(src)==os.readlink(dst)
        elif dst.is_symlink(): same=False
        elif src.is_dir(): same=dst.is_dir()
        else: same = dst.is_file() and digest(src)==digest(dst) and (dst.stat().st_mode & 0o7777)==(src.stat().st_mode & 0o7777)
        require(same,'Refusing to overwrite '+str(dst))
    for src in entries:
        dst = target/src.relative_to(stage)
        if dst.is_symlink() or dst.exists(): continue
        if src.is_dir(): dst.mkdir(mode=0o755)
        elif src.is_symlink(): dst.symlink_to(os.readlink(src))
        else: shutil.copy2(src,dst)

def main():
    arg=argparse.ArgumentParser(description=__doc__)
    arg.add_argument('--sysroot',type=Path,required=True,help='Existing staging directory, never the running system')
    arg.add_argument('--packages',type=Path,help='Use only already downloaded Debian packages')
    arg.add_argument('--proof',type=Path,help='Optional release-time signed indices')
    args=arg.parse_args()
    root=args.sysroot.resolve()
    require(root.is_dir() and root!=Path('/'), 'Use an existing staging directory')
    os.umask(0o022)
    with TemporaryDirectory(prefix='seven-av-') as tmp:
        tmp=Path(tmp)
        pkgroot=tmp/'unpack'
        pkgroot.mkdir()
        if args.proof: check_indices(args.proof,tmp)
        for pkg, (version,name,sha,suite) in sorted(PACKAGES.items()):
            deb=(args.packages or tmp)/Path(name).name
            if not args.packages:
                subprocess.run(['curl','--proto','=https','--proto-redir','=https','--max-time','150','--retry','2','--fail','--silent','--show-error','--location',ARCHIVE+name,'-o',deb],check=True)
            require(deb.is_file() and digest(deb)==sha,'Invalid package '+str(deb))
            control=subprocess.check_output(['dpkg-deb','-f',deb,'Package','Version','Architecture']).decode().splitlines()
            require('Package: '+pkg in control and 'Version: '+version in control and 'Architecture: amd64' in control,'Unexpected architecture or version')
            subprocess.run(['dpkg-deb','-x',deb,pkgroot/pkg], check=True)
            print('Verified',suite,pkg,version,sha)
        stage=tmp/'stage'
        populate(pkgroot,stage)
        merge(stage,root)
        print('Seven AV staged, no service, account, configuration or signature database installed.')

if __name__=='__main__': main()
