#!/usr/bin/env python3
"""Testes sem rede, instalação ou execução de binários do projeto."""
from hashlib import sha256
import json
import tomllib
import unittest
from unittest.mock import patch

if __package__:
    from . import stable_check as stable
else:
    import stable_check as stable


class CargoTests(unittest.TestCase):
    def setUp(self):
        self.manifest = (stable.ROOT / "Cargo.toml").read_bytes()
        self.lock = (stable.ROOT / "Cargo.lock").read_bytes()
        packages = tomllib.loads(self.lock.decode())["package"]
        self.index = {p["name"]: dict(name=p["name"], vers=p["version"], cksum=p["checksum"], yanked=False)
                      for p in packages if p["name"] in stable.DIRECT}
        self.index["ring"].update(deps=[dict(name="getrandom", kind="normal", req="^0.2.10")],
                                  features={"less-safe-getrandom-custom-or-rdrand": []})
        self.index["getrandom"]["features"] = {"rdrand": []}

    def download(self, url, limit):
        name = url.rsplit("/", 1)[1]
        self.assertEqual(url, f"https://index.crates.io/{name[:2]}/{name[2:4]}/{name}")
        row = self.index[name]
        entries = [row, dict(row, vers="99.0.0-rc.1"), dict(row, vers="99.0.0", yanked=True)]
        if name == "getrandom":
            entries.extend((dict(row, vers="0.4.4"), dict(row, vers="0.2.9")))
        return b"\n".join(json.dumps(r).encode() for r in entries)

    def check(self):
        return stable.check_cargo(self.manifest, self.lock, self.download)

    def test_seven_and_exception(self):
        deps = self.check()["dependencias_diretas"]
        self.assertEqual(len(deps), 7)
        self.assertEqual(deps["getrandom"]["estavel_geral"], "0.4.4")
        self.assertTrue(deps["getrandom"]["versao"].startswith("0.2."))
        self.assertIn("rdrand", deps["getrandom"]["ressalva"])

    def test_new_version_or_wrong_checksum(self):
        for name, key, value, error in (("getrandom", "vers", "0.2.999", "divergente"),
                                        ("smoltcp", "vers", "2.0.0", "divergente"),
                                        ("ring", "cksum", "0" * 64, "SHA-256"),
                                        ("rustls", "yanked", True, "sem versão estável")):
            with self.subTest(name=name), patch.dict(self.index[name], {key: value}):
                with self.assertRaisesRegex(ValueError, error):
                    self.check()

    def test_incomplete_lock(self):
        self.lock = self.lock.replace(b'\n "encoding_rs",', b"")
        with self.assertRaisesRegex(ValueError, "sete dependências"):
            self.check()

    def test_missing_rdrand(self):
        self.index["getrandom"]["features"] = {}
        with self.assertRaisesRegex(ValueError, "rdrand"):
            self.check()

    def test_offline(self):
        def down(url, limit):
            raise TimeoutError("tempo esgotado")
        with self.assertRaisesRegex(ValueError, "indisponível.*tempo esgotado"):
            stable.check_cargo(self.manifest, self.lock, down)


class RustTests(unittest.TestCase):
    def test_release_and_checksums(self):
        commit = "a" * 40
        raw = (f'manifest-version="2"\ndate="2026-12-24"\n[pkg.rustc]\n'
               f'version="1.101.0 (aaaaaaaaa 2026-12-22)"\ngit_commit_hash="{commit}"\n'
               'target.pc.available=true\n').encode()
        checksum = (sha256(raw).hexdigest() + "  channel-rust-stable.toml\n").encode()
        pin = b'[toolchain]\nchannel="1.101.0"\n'
        verbose = f"rustc 1.101.0 (aaaaaaaaa 2026-12-22)\nrelease: 1.101.0\nhost: pc\ncommit-hash: {commit}\n"
        self.assertEqual(stable.check_rust(raw, checksum, pin, verbose)["commit"], commit)
        for data, log in ((raw + b"\n", verbose), (raw, verbose.replace(commit, "f" * 40)),
                          (raw, verbose.replace("1.101.0", "1.101.0-beta"))):
            with self.assertRaises(ValueError):
                stable.check_rust(data, checksum, pin, log)


if __name__ == "__main__":
    unittest.main()
