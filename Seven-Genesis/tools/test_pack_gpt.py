"""Testes da cápsula em arquivos esparsos temporários, sem acessar dispositivos."""
import hashlib
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
import unittest
import zlib

if __package__:
    from .pack_gpt import COUNT, INDEX, LIMIT, MIB, SECTOR, pack
else:
    from pack_gpt import COUNT, INDEX, LIMIT, MIB, SECTOR, pack


class CapsuleTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory(prefix="seven-capsula-")
        self.addCleanup(temp.cleanup)
        folder = Path(temp.name)
        self.elf = folder / "nucleo.elf"
        self.v2 = folder / "antigo.bin"
        self.gpt = folder / "disco.raw"
        self.dest = folder / "instalar.bin"
        self.first = 8191  # cruza o limite de um grupo do índice.
        self.kernel = b"\x7fELF" + bytes(1020) + b"fim"
        self.elf.write_bytes(self.kernel)
        legacy = bytearray(8 * MIB)
        legacy[MIB:MIB + len(self.kernel)] = self.kernel
        header = struct.pack("<16sIIII", b"GENESIS-IMAGE-V2", len(legacy),
                             zlib.crc32(legacy), 2048, len(self.kernel))
        bitmap = bytearray(2048)
        bitmap[2050 // 8] = 1 << (2050 % 8)
        self.v2.write_bytes(header.ljust(SECTOR, b"\0") + bitmap + b"fim".ljust(SECTOR, b"\0"))
        with self.gpt.open("xb") as f:
            f.write(b"inicio")
            f.seek(self.first * SECTOR)
            f.write(self.kernel + b"depois")
            f.seek(COUNT * SECTOR - 1)
            f.write(b"!")

    def pack(self):
        return pack(self.v2, self.gpt, self.elf, self.dest)

    def test_v5_so_compacta_mapa_e_indice(self):
        self.pack()
        original = self.dest.read_bytes()
        new = self.dest.with_suffix(".v5")
        size = pack(self.v2, self.gpt, self.elf, new, compact=True)
        packet = new.read_bytes()
        self.assertEqual(packet[:16], b"GENESIS-IMAGE-V5")
        self.assertEqual(len(packet), size)
        self.assertLess(size, len(original))
        start = SECTOR + self.v2.stat().st_size
        n, = struct.unpack_from("<I", packet, start)
        tables = zlib.decompress(packet[start + 4:start + 4 + n], -15)
        end = (start + 4 + n + SECTOR - 1) // SECTOR * SECTOR
        self.assertEqual(packet[SECTOR:start] + tables + packet[end:], original[SECTOR:])
        self.assertEqual(packet[32:64], hashlib.sha256(packet[:32] + packet[64:] + self.kernel).digest())

    def test_reutiliza_elf_e_preserva_cauda(self):
        size = self.pack()
        data = self.dest.read_bytes()
        v2 = self.v2.read_bytes()
        start = SECTOR + len(v2)
        refs = start + COUNT // 8 + INDEX
        self.assertEqual(size, refs + 4 * SECTOR)
        self.assertEqual(len(data), size)
        self.assertEqual(data[SECTOR:start], v2)
        self.assertEqual(struct.unpack_from("<16sIIII", data), (
            b"GENESIS-IMAGE-V4", len(v2), COUNT, self.first, len(self.kernel)))
        self.assertEqual(struct.unpack_from("<3H", data, refs), (1, 2, 3))
        self.assertEqual(data[refs + 6:refs + SECTOR], bytes(SECTOR - 6))
        self.assertEqual(data[32:64], hashlib.sha256(data[:32] + data[64:] + self.kernel).digest())
        self.assertEqual(data[-3 * SECTOR:][:6], b"inicio")
        self.assertEqual(data[-2 * SECTOR:][:9], b"fimdepois")
        self.assertEqual(data[-1:], b"!")
        with self.assertRaises(FileExistsError):
            self.pack()
        self.assertEqual(self.dest.read_bytes(), data)

    def test_reutiliza_setores_da_v2_e_da_gpt(self):
        with self.gpt.open("r+b") as f:
            f.seek(SECTOR)
            f.write(b"fim")  # id 0 da V2
            f.seek(2 * SECTOR)
            f.write(b"inicio")  # id 1 da GPT
        self.pack()
        data = self.dest.read_bytes()
        refs = SECTOR + self.v2.stat().st_size + COUNT // 8 + INDEX
        self.assertEqual(struct.unpack_from("<5H", data, refs), (1, 0, 1, 2, 3))
        self.assertEqual(len(data), refs + 4 * SECTOR)

    def test_recusa_setor_reservado_ou_elf_invalido(self):
        for offset in (1024 * SECTOR, self.first * SECTOR + 700,
                       self.first * SECTOR + len(self.kernel) - 1):
            with self.subTest(offset=offset), self.gpt.open("r+b") as f:
                f.seek(offset)
                old = f.read(1)
                f.seek(offset)
                f.write(b"x")
                f.flush()
                with self.assertRaises(ValueError):
                    self.pack()
                self.assertFalse(self.dest.exists())
                f.seek(offset)
                f.write(old)

    def test_rejeita_v2_corrompida(self):
        module = bytearray(self.v2.read_bytes())
        module[20] ^= 1
        self.v2.write_bytes(module)
        with self.assertRaises(ValueError):
            self.pack()
        self.assertFalse(self.dest.exists())

    def test_recusa_excesso_sem_publicar(self):
        with self.gpt.open("r+b") as f:
            f.seek(10 * MIB)
            for n in range(1, LIMIT // SECTOR + 1):
                f.write(n.to_bytes(SECTOR, "little"))
        with self.assertRaisesRegex(ValueError, "3 MiB"):
            self.pack()
        self.assertFalse(self.dest.exists())

    def test_recusa_excesso_de_referencias_mesmo_com_um_unico_setor_novo(self):
        with self.gpt.open("r+b") as f:
            f.seek(10 * MIB)
            for _ in range(32):
                f.write(b"x" * MIB)
        with self.assertRaisesRegex(ValueError, "referências"):
            self.pack()
        self.assertFalse(self.dest.exists())


if __name__ == "__main__":
    unittest.main()
