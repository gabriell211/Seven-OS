#!/usr/bin/env python3
"""Confere BIOS, UEFI, as duas GPTs e a cópia opaca do dispositivo de teste."""
import hashlib
import os
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from uuid import UUID
import zlib

from seven_disk import ALIGN, CONFIG, LAB_MIB, MIB, PARTS, ROOT, SECTOR, build, layout


class PlanTest(unittest.TestCase):
    def test_limites_de_capacidade(self):
        for mib in (0, -1, 64 * 1024 - 1, 1 << 53, 64.5 * 1024):
            with self.subTest(mib=mib), self.assertRaises(ValueError):
                layout(mib)
        with self.assertRaises(ValueError):
            layout(1024, lab=True)

    def test_alinhamento_e_folgas(self):
        for total, slot in [(64, 12288), (160, 19660), (256, 31457), (512, 32768), (4096, 32768)]:
            rows = layout(total * 1024)["particoes"]
            self.assertEqual([p["tamanho_mib"] for p in rows[:5]], [2, 512, 1024, slot, slot])
            self.assertEqual([p["nome"] for p in rows],
                             ["Seven Legado", "Seven Inicio", "Seven Resgate",
                              "Seven A", "Seven B", "Seven Dados"])
            start = ALIGN
            for row in rows:
                self.assertEqual(start, row["inicio_lba"])
                start = row["fim_lba"] + 1
                self.assertEqual(start % ALIGN, 0)
            self.assertEqual(start, (total * 1024 - 1) * ALIGN)
            self.assertGreater(rows[5]["tamanho_mib"], 32768)


class ImageTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory(prefix="seven-gpt-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.dest = self.root / "seven.raw"
        self.kernel = self.root / "nucleo.elf"
        self.kernel.write_bytes(b"\x7fELF\x02\x01" + bytes(1024))
        self.disk = self.root / "simulado.raw"
        # Apenas a geometria e a cópia são testadas. Estes bytes não formam um pool ZFS.
        with self.disk.open("xb") as f:
            f.write(b"inicio")
            f.seek(128 * MIB - 3)
            f.write(b"fim")

    def test_protecao_das_entradas(self):
        for delta in (-1, 1):
            with self.disk.open("r+b") as f:
                f.truncate(128 * MIB + delta)
            with self.assertRaises(ValueError):
                build(self.kernel, self.disk, self.dest)
        with self.assertRaises(ValueError):
            build(Path("/dev/null"), self.disk, self.dest)
        with self.assertRaises(ValueError):
            build(self.kernel, self.disk, "/dev/seven-teste.raw")
        self.assertFalse(self.dest.exists())

    def test_recusa_arquivo_ou_link(self):
        self.dest.write_bytes(b"preservar")
        dangling = self.root / "link.raw"
        dangling.symlink_to("inexistente")
        for name in (self.dest, dangling, self.kernel, self.disk):
            with self.assertRaises(FileExistsError):
                build(self.kernel, self.disk, name)
        self.assertTrue(dangling.is_symlink())
        self.assertEqual(self.dest.read_bytes(), b"preservar")

    def test_falha_na_esp_nao_publica(self):
        with patch("seven_disk.esp", side_effect=ValueError("Erro simulado")):
            with self.assertRaises(ValueError):
                build(self.kernel, self.disk, self.dest)
        self.assertEqual(set(self.root.iterdir()), {self.disk, self.kernel})

    def test_rejeita_estagios_bios_incoerentes(self):
        prefix = bytearray((ROOT / "boot/limine-mbr.bin").read_bytes())
        for offset in (0x1a4, 0x1a6, 0x1a8, 0x1b0):
            with self.subTest(offset=offset):
                corrupted = prefix.copy()
                corrupted[offset] ^= 1
                with patch("seven_disk.limine_prefix", return_value=corrupted):
                    with self.assertRaises(ValueError):
                        build(self.kernel, self.disk, self.dest)
                self.assertFalse(self.dest.exists())

    def check_header(self, stream, here, other, entries, guid):
        stream.seek(here * SECTOR)
        raw = bytearray(stream.read(SECTOR))
        self.assertEqual(struct.unpack_from("<8sII", raw), (b"EFI PART", 0x10000, 92))
        expected, reserved = struct.unpack_from("<II", raw, 16)
        self.assertEqual(reserved, 0)
        raw[16:20] = bytes(4)
        self.assertEqual(zlib.crc32(raw[:92]), expected)
        self.assertFalse(any(raw[92:]))
        self.assertEqual(struct.unpack_from("<QQQQ", raw, 24), (here, other, 34, 1023966))
        self.assertEqual(raw[56:72], guid.bytes_le)
        self.assertEqual(struct.unpack_from("<QII", raw, 72), (entries, 128, 128))
        stream.seek(entries * SECTOR)
        table = stream.read(16384)
        self.assertEqual(zlib.crc32(table), struct.unpack_from("<I", raw, 88)[0])
        return table

    def test_seven_dados(self):
        homes = self.root / "pessoas.raw"
        with homes.open("xb") as f:
            f.write(b"contas")
        with self.assertRaises(ValueError):
            build(self.kernel, self.disk, self.dest, homes)
        self.assertFalse(self.dest.exists())
        with homes.open("r+b") as f:
            f.seek(128 * MIB - 4)
            f.write(b"fim!")
        result = build(self.kernel, self.disk, self.dest, homes)
        part = result["particoes"][5]
        self.assertEqual(part["inicio_lba"], 371 * 2048)
        with self.dest.open("rb") as f, homes.open("rb") as source:
            f.seek(371 * MIB)
            for _ in range(128):
                self.assertEqual(f.read(MIB), source.read(MIB))
            source.seek(0)
            self.assertEqual(hashlib.file_digest(source, "sha256").hexdigest(), part["sha256"])

    def test_gpt_esp_e_copia(self):
        data = build(self.kernel, self.disk, self.dest)
        self.assertEqual(self.dest.stat().st_size, LAB_MIB * MIB)
        with self.dest.open("rb") as f:
            mbr = f.read(SECTOR)
            # Valores medidos com o Limine v8.7.0 em GPT, partição de BIOS nº 1.
            self.assertEqual(hashlib.sha256(mbr[:440]).hexdigest(),
                             "2f50c4c3280f4cbcefbc912af58b742a1102b631cb4e1569b972c0ad814a64df")
            self.assertEqual(struct.unpack_from("<HHQQ", mbr, 0x1a4),
                             (10752, 10752, 1048576, 1059328))
            self.assertEqual(mbr[440:450], bytes(8) + b"\x02\x00")
            self.assertEqual(mbr[510:], b"\x55\xaa")
            self.assertEqual(mbr[450], 0xee)
            self.assertEqual(struct.unpack_from("<II", mbr, 454), (1, 1023999))
            self.assertFalse(any(mbr[462:510]))
            disk = UUID(data["guid"])
            table = self.check_header(f, 1, 1023999, 2, disk)
            self.assertEqual(table, self.check_header(f, 1023999, 1, 1023967, disk))
            self.assertFalse(any(table[6 * 128:]))
            self.assertEqual(len({disk, *(UUID(p["guid"]) for p in data["particoes"])}), 7)
            for i, row in enumerate(data["particoes"]):
                kind, guid, first, last, attrs, name = struct.unpack_from("<16s16sQQQ72s", table, i * 128)
                self.assertEqual(name.decode("utf-16-le").rstrip("\0"), PARTS[i][0])
                self.assertEqual(UUID(bytes_le=kind), UUID(PARTS[i][1]))
                self.assertEqual(UUID(bytes_le=guid), UUID(row["guid"]))
                self.assertEqual(attrs, 0)
                self.assertEqual(first, [2048, 6144, 202752, 235520, 497664, 759808][i])
                self.assertEqual(last, [6143, 202751, 235519, 497663, 759807, 1021951][i])
                f.seek(first * SECTOR)
                if i == 0:
                    payload = f.read(2 * MIB)
                    self.assertEqual(hashlib.sha256(payload).hexdigest(), row["sha256"])
                    self.assertEqual(row["sha256"],
                                     "eb12b5a1eb6ab743a312cb3b99effe2f3b78fa7fa095bb1513928f44e9793726")
                elif i == 1:
                    bpb = f.read(SECTOR)
                    self.assertEqual(bpb[82:90], b"FAT32   ")
                    self.assertEqual(struct.unpack_from("<II", bpb, 28), (6144, 196608))
                    self.assertIn(b"boot():/Seven/Nucleo/Genesis.elf", CONFIG)
                    self.assertNotIn(b"module_path", CONFIG)
                    loader = ROOT / "boot/limine"
                    for path, expected in (
                            ("limine.conf", CONFIG),
                            ("limine-bios.sys", (loader / "limine-bios.sys").read_bytes()),
                            ("EFI/BOOT/BOOTX64.EFI", (loader / "BOOTX64.EFI").read_bytes()),
                            ("LICENSE", (loader / "LICENSE").read_bytes()),
                            ("Seven/Nucleo/Genesis.elf", self.kernel.read_bytes())):
                        actual = subprocess.check_output(
                            ["mcopy", "-i", f"seven.raw@@{first * SECTOR}", "::/" + path, "-"],
                            cwd=self.root)
                        self.assertEqual(actual, expected)
                else:
                    zero = bytes(MIB)
                    with self.disk.open("rb") as source:
                        for _ in range(row["tamanho_mib"]):
                            self.assertEqual(f.read(MIB), source.read(MIB) if i == 3 else zero)
            f.seek(0)
            self.assertEqual(hashlib.file_digest(f, "sha256").hexdigest(), data["sha256"])

    def test_publicacao_exclusiva_apos_concorrencia(self):
        link = os.link

        def competitor(source, path):
            self.dest.write_bytes(b"outro processo")
            link(source, path)

        with patch("seven_disk.os.link", side_effect=competitor):
            with self.assertRaises(FileExistsError):
                build(self.kernel, self.disk, self.dest)
        self.assertEqual(self.dest.read_bytes(), b"outro processo")


if __name__ == "__main__":
    unittest.main()
