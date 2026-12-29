#!/usr/bin/python3 -I
"""Run only in an isolated, disposable Seven QA VM or an explicitly sandboxed host fixture."""
import errno
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile

scanner = '/usr/bin/seven-scan'
home = Path('/home/seven')
guest = len(sys.argv) == 1
if guest:
    assert Path('/sys/class/dmi/id/product_name').read_text().strip() == 'SevenOS-Disposable'
    assert os.getuid() == 1000
elif sys.argv[1] == '--fixture':
    scanner = str(Path(sys.argv[2]).absolute())
    home = Path(sys.argv[3]).absolute()
    assert (home.parent / 'fixture').is_file()
else:
    raise SystemExit(2)

def cli(*args, expected=0):
    p = subprocess.run([scanner, '--json', *args], capture_output=True, timeout=110)
    assert p.returncode == expected, (args, p.returncode, p.stdout[:230], p.stderr[:400])
    return json.loads(p.stdout)

def until(predicate, timeout=40):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            result = cli('status')
            if predicate(result):
                return result
        except AssertionError:
            pass
        time.sleep(.3 if not guest else 2)
    raise AssertionError('timeout: ' + str({k:v for k,v in cli('status').items() if not isinstance(v,list)}))

def passed(name):
    print('SEVEN_AV_' + name + '_OK', flush=True)

# Standard non-executable EICAR test string. Never download or run real malware.
sample = b'X5O!P%@AP[4\\PZX54(P^)7CC)7}$' + b'EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*'
assert hashlib.sha256(sample).hexdigest() == '275a021bbfb6489e54d471899f7db9d1663fc695ec2fe2a2c4538aabf651fd0f'
status = until(lambda d: d['engine'] and d['realtime'] and d['behavior'], 1100 if guest else 35)
print({key:val for key,val in status.items() if not isinstance(val,list)}, flush=True)
assert status['signatures'] > 3000000 and status['database'] in ('stale','official')
passed('OFFICIAL')
downloads = home/'Downloads'
docs = home/'Documentos'
downloads.mkdir(exist_ok=True)
docs.mkdir(exist_ok=True)
work = Path(tempfile.mkdtemp(prefix='guard-qa-', dir=home))
clean = work/'inofensivo.txt'
clean.write_text('Arquivo de teste inofensivo\n')
assert cli('--check', clean)['ok']
link = work/'link'
link.symlink_to(clean)
cli('--check', link, expected=2)
cli('scan', '/etc', expected=2)
cli('scan', f'{home}/../', expected=2)
cli('delete', '../../invalido', expected=2)
oversized = work/'limite'
with oversized.open('wb') as f:
    f.truncate(257*1024**2)
cli('--check', oversized, expected=2)
oversized.unlink()
passed('POLICY')
bad = work/'anexo.exe'
bad.write_bytes(sample)
a = cli('--check', bad, expected=1)
assert 'eicar' in a['message'].lower() and not bad.exists(), a
row = next(i for i in cli('status')['quarantine'] if i['path']==str(bad))
cli('restore', row['id'], expected=1)
assert not bad.exists()
cli('delete', row['id'])
cli('delete', row['id'], expected=2)
passed('QUARANTINE')
until(lambda d: d['watched'] >= 2)
package = work/'zip'
with zipfile.ZipFile(package, 'w') as zf:
    zf.writestr('arquivo.txt', sample)
dest = downloads/'prova.zip'
package.rename(dest)
until(lambda d: not dest.exists() and any(i['path']==str(dest) for i in d['quarantine']),120)
nested = downloads/'recebidos'
nested.mkdir()
(nested/'historico.eml').write_bytes(sample)
until(lambda d: any(i['path']==str(nested/'historico.eml') for i in d['quarantine']),120)
passed('REALTIME_ARCHIVE')
if guest:
    until(lambda d: d['gate'], 80)
    safe = downloads/'permitido'
    shutil.copy('/usr/bin/true', safe)
    candidate = downloads/'fatura.pdf.sh'
    os.link(safe,candidate)
    time.sleep(9)
    subprocess.run([safe], check=True, timeout=90)
    n = cli('status')['blocked']
    try:
        subprocess.run([candidate], check=True, timeout=90)
        raise AssertionError('execution was permitted')
    except PermissionError as ex:
        assert ex.errno in (errno.EPERM, errno.EACCES)
    assert candidate.exists()
    until(lambda d: d['blocked']>n)
    passed('FANOTIFY_EXEC')
report = docs/'recibo.txt'
report.write_text('inicial')
def copies(d):
    return [b for b in d['backups'] if b['path']==str(report)]
d = until(lambda d: len(copies(d)) == 1)
old = copies(d)[0]['id']
report.write_text('atual')
until(lambda d: len(copies(d))==2)
cli('recover',old)
got = home/'Recuperados'/(old[:10]+'-recibo.txt')
assert got.read_text()=='inicial' and report.read_text()=='atual'
assert got.stat().st_mode & 0o777 == 0o600
cli('recover',old,expected=2)
passed('RECOVERY_NO_OVERWRITE')
for i in range(3,6):
    report.write_text('nova versão %s'%i)
    d = until(lambda d: copies(d)[0]['id'] != old and len(copies(d))==3)
    old = copies(d)[0]['id']
assert len(copies(cli('status')))==3
passed('RETENTION')
# Only mutate synthetic text files just created by this test.
test_docs = [docs/f'exemplo{i}.txt' for i in range(14)]
for path in test_docs:
    path.write_text('original')
until(lambda d: len(d['backups'])>=17, 120)
for path in test_docs:
    path.write_text('segunda edição')
d = until(lambda d: d.get('frozen'), 100)
assert any(e['kind']=='behavior' for e in d['events'])
assert any(b['id']==old for b in d['backups'])
passed('BURST_FREEZE')
for action in (('scan',str(work)), ('quick',), ('full',)):
    cli(*action)
    until(lambda d: not d['job'], 600)
passed('MANUAL')
print('SEVEN_GUARD_AV_OK',flush=True)
