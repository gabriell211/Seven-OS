#!/usr/bin/python3
"""Local safety invariants, independent of the OS and a signature subscription."""
import ast
import errno
import os
from pathlib import Path
import re
import runpy
import sqlite3
import tempfile
import unicodedata
import unittest
from unittest.mock import patch

SRC = Path(__file__).resolve().parents[1]/'package/seven-system-tools/files'

class GuardTests(unittest.TestCase):
    def test_restricted_execguard_traversal(self):
        api = runpy.run_path(str(SRC/'seven-execguard'))['main'].__globals__
        (self.home/'docs').mkdir()
        (self.home/'alias').symlink_to(self.home/'docs')
        parent = os.open(self.home, api['DIRECTORY'])
        self.addCleanup(os.close, parent)
        with patch.object(api['libc'], 'syscall', side_effect=OSError(errno.ENOSYS, 'filtered')):
            fd = api['open_child'](parent, 'docs')
            self.addCleanup(os.close, fd)
            self.assertEqual(os.fstat(fd).st_ino, (self.home/'docs').stat().st_ino)
            for component in ('..', '.', 'alias', '/tmp', 'docs/..', ''):
                with self.assertRaises(OSError):
                    api['open_child'](parent, component)
            with patch.dict(api, mount_id=lambda handle: 1 if handle == parent else 2):
                with self.assertRaises(OSError) as problem:
                    api['open_child'](parent, 'docs')
                self.assertEqual(problem.exception.errno, errno.EXDEV)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        base = Path(self.temp.name)
        self.home = base/'home'
        self.home.mkdir()
        self.state = base/'state'
        self.av = runpy.run_path(str(SRC/'seven-antivirus'))['main'].__globals__
        self.av.update(HOME=self.home, USER=os.getuid(), STATE=self.state, CONTROL=str(base/'control.sock'))
        self.av['setup']()
        self.addCleanup(self.av['conn'].close)
        self.av['engine'] = lambda *args: 'fd: OK'

    def check(self, path, save=False):
        with path.open('rb') as f:
            return self.av['check'](f.fileno(), save)['code']

    def test_paste(self):
        module = ast.parse((SRC/'seven-terminal-vte').read_text())
        module.body = [item for item in module.body if getattr(item,'name','') == 'paste_risk']
        env = dict(re=re, unicodedata=unicodedata)
        exec(compile(module,'guard','exec'),env)
        classify = env['paste_risk']
        self.assertEqual(classify('texto simples'), 'plain')
        for phrase in ('texto\n', 'uma linha\routra', 'a | b', 'texto\tcom tabulação'):
            self.assertEqual(classify(phrase), 'confirm')
        for phrase in ('a\u202eb', 'zero\u200bwidth','x'*8193, '\033abc'):
            self.assertEqual(classify(phrase), 'blocked')

    def test_quarantine_error_keeps_deny(self):
        file = self.home/'exemplo'
        file.write_text('Apenas texto')
        self.av['engine'] = lambda *a: 'fd: Teste.Inerte FOUND'
        def unavailable(*a):
            raise sqlite3.OperationalError('simulated storage failure')
        self.av['isolate'] = unavailable
        self.assertEqual(self.check(file), 1)
        self.assertTrue(file.exists())
        self.assertTrue((self.home.parent/'pulse').read_text().endswith(' blocked\n'))

    def test_backup_integrity_and_no_overwrite(self):
        directory = self.home/'Documentos'
        directory.mkdir()
        file = directory/'teste.txt'
        file.write_text('primeiro')
        self.assertEqual(self.check(file, True), 0)
        item = self.av['status']()['backups'][0]['id']
        (self.state/item).write_text('alterado')
        restore = self.av['restore']
        self.assertEqual(restore('recover', item)['code'], 2)
        target = self.home/'Recuperados'
        self.assertFalse(list(target.iterdir()))
        (self.state/item).write_text('primeiro')
        with patch('os.fsync', side_effect=OSError('simulated storage failure')):
            with self.assertRaises(OSError):
                restore('recover', item)
        self.assertFalse(list(target.iterdir()))
        self.assertFalse(list(self.state.glob('restore-*')))
        self.assertEqual(restore('recover', item)['code'], 0)
        self.assertEqual(restore('recover', item)['code'], 2)
        self.assertEqual(next(target.iterdir()).read_text(), 'primeiro')
        self.assertTrue((self.state/item).exists())

    def test_quarantine_recheck(self):
        file = self.home/'exemplo'
        file.write_bytes(b'inert')
        file.chmod(0o755)
        self.av['engine'] = lambda *a: 'fd: Teste.Inerte FOUND'
        self.assertEqual(self.check(file),1)
        self.assertFalse(file.exists())
        item = self.av['status']()['quarantine'][0]['id']
        self.assertEqual(self.av['restore']('restore', item)['code'],1)
        self.av['engine'] = lambda *a: 'fd: OK'
        self.assertTrue(self.av['restore']('restore', item)['ok'])
        got = next((self.home/'Recuperados').iterdir())
        self.assertEqual(got.stat().st_mode & 0o777,0o600)
        self.assertTrue(got.name.endswith('.recuperado'))
        self.assertFalse(file.exists())
        self.assertFalse((self.state/item).exists())

    def test_inconclusive(self):
        file = self.home/'ok'
        file.write_text('texto comum')
        for msg in ['fd: Heuristics.Encrypted.Zip FOUND','fd: Heuristics.Limits.Exceeded.MaxFileSize FOUND',
                    'fd: PUA.Test FOUND','fd: ERROR']:
            self.av['engine'] = lambda *a: msg
            self.assertEqual(self.check(file),2)
            self.assertTrue(file.exists())

    def test_watch_pressure(self):
        self.av['stats']['realtime'] = True
        self.av['rescan'].set()
        self.assertFalse(self.av['status']()['realtime'])

    def test_scoped_paths(self):
        self.assertFalse(self.av['allowed'](self.home/'..'/'file'))
        (self.home/'Documents').symlink_to(self.state)
        with self.assertRaises(OSError):
            with self.av['folder'](self.home/'Documents'):
                self.fail()
        file = self.home/'copia.pdf.sh'
        file.write_text('texto')
        self.assertEqual(self.check(file),0)
        file.write_text('#!/bin/sh\n# Exemplo vazio')
        self.assertEqual(self.check(file),1)
        self.assertFalse(file.exists())

if __name__ == '__main__':
    unittest.main(verbosity=2)
