#!/usr/bin/env python3
"""Planeja uma GPT Seven ou cria exclusivamente um arquivo RAW novo de laboratório."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import struct
import subprocess
import tempfile
from uuid import UUID, uuid4
import zlib

if __package__:
    from .install_image import prefix as limine_prefix
else:
    from install_image import prefix as limine_prefix

ROOT = Path(__file__).resolve().parents[1]
SECTOR = 512
MIB = 1024 * 1024
ALIGN = MIB // SECTOR
ENTRIES = 128
ENTRY_SIZE = 128
TABLE_SECTORS = ENTRIES * ENTRY_SIZE // SECTOR
FIRST_USABLE = 2 + TABLE_SECTORS
LAB_MIB = 500
ZFS = "6a898cc3-1dd2-11b2-99a6-080020736631"
PARTS = (
    ("Seven Legado", "21686148-6449-6e6f-744e-656564454649"),
    ("Seven Inicio", "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"),
    ("Seven Resgate", "50f5d77e-6a2d-46fe-8e28-9fa91429b717"),
    ("Seven A", ZFS),
    ("Seven B", ZFS),
    ("Seven Dados", ZFS),
)
CONFIG = b"""timeout: 0
quiet: yes

/Seven Genesis
    protocol: limine
    path: boot():/Seven/Nucleo/Genesis.elf
    resolution: 1024x768x32
    kaslr: no
"""


def layout(total_mib, lab=False):
    """Todos os limites em LBA são inclusivos. Reserva 1 MiB em cada extremidade."""
    if type(total_mib) is not int or not 0 < total_mib < (1 << 64) // ALIGN:
        raise ValueError("Capacidade inválida para a geometria GPT.")
    if lab:
        if total_mib != LAB_MIB:
            raise ValueError("A imagem de laboratório exige exatamente 500 MiB.")
        sizes = (2, 96, 16, 128, 128, 128)
    else:
        if total_mib < 64 * 1024:
            raise ValueError("O plano exige no mínimo 64 GiB.")
        system = min(32 * 1024, max(12 * 1024, total_mib * 12 // 100))
        fixed = (2, 512, 1024, system, system)
        sizes = (*fixed, total_mib - sum(fixed) - 2)
    start = ALIGN
    parts = []
    for (name, kind), length in zip(PARTS, sizes, strict=True):
        stop = start + length * ALIGN
        parts.append(dict(nome=name, tipo=kind, inicio_lba=start, fim_lba=stop - 1,
                          tamanho_mib=length, atributos=0))
        start = stop
    if start + ALIGN != total_mib * ALIGN:
        raise ValueError("O particionamento não corresponde à capacidade informada.")
    return dict(modo="laboratório" if lab else "planejamento", setor_bytes=SECTOR,
                capacidade_mib=total_mib, alinhamento_bytes=MIB, particoes=parts)


def legacy(part):
    """Equivalente a 'limine bios-install imagem.raw 1' na geometria Seven."""
    # Reutiliza os estágios já autenticados por SHA-256 pelo gerador de
    # instalação. Na GPT os setores 1 a 33 são ocupados pela própria tabela.
    template = limine_prefix()
    code = bytearray(template[:440])
    body = template[SECTOR:]
    size_a, size_b, old_a, old_b = struct.unpack_from("<HHQQ", code, 0x1a4)
    length = part["tamanho_mib"] * MIB
    if (part["tipo"] != PARTS[0][1] or part["inicio_lba"] != ALIGN
            or not size_a or not size_b or size_a % SECTOR or size_b % SECTOR
            or old_a != SECTOR or old_b != SECTOR + size_a
            or size_a + size_b != len(body) or len(body) > length):
        raise ValueError("O carregador BIOS não cabe na partição Seven Legado.")
    start = part["inicio_lba"] * SECTOR
    struct.pack_into("<QQ", code, 0x1a8, start, start + size_a)
    return code, body.ljust(length, b"\0")


def tables(plan):
    count = plan["capacidade_mib"] * ALIGN
    # O código ocupa somente os 440 bytes iniciais. Preserva a entrada
    # protetora 0xee e não cria partições híbridas nem reduz o tamanho da GPT.
    part_bios = plan["particoes"][0]
    code, stage = legacy(part_bios)
    protective = bytearray(SECTOR)
    protective[:440] = code
    struct.pack_into("<B3sB3sII", protective, 446, 0, b"\0\x02\0", 0xee, b"\xff\xff\xff",
                     1, min(count - 1, 0xffffffff))
    protective[510:] = b"\x55\xaa"
    table = bytearray(ENTRIES * ENTRY_SIZE)
    for index, part in enumerate(plan["particoes"]):
        part["guid"] = str(uuid4())
        struct.pack_into("<16s16sQQQ72s", table, index * ENTRY_SIZE, UUID(part["tipo"]).bytes_le,
                         UUID(part["guid"]).bytes_le, part["inicio_lba"], part["fim_lba"],
                         part["atributos"], part["nome"].encode("utf-16-le"))
    disk = uuid4()
    plan["guid"] = str(disk)

    def header(here, other, entries):
        data = bytearray(SECTOR)
        struct.pack_into("<8sIIIIQQQQ16sQIII", data, 0, b"EFI PART", 0x10000, 92, 0, 0, here,
                         other, FIRST_USABLE, count - FIRST_USABLE, disk.bytes_le, entries,
                         ENTRIES, ENTRY_SIZE, zlib.crc32(table))
        struct.pack_into("<I", data, 16, zlib.crc32(data[:92]))
        return data

    backup = count - TABLE_SECTORS - 1
    part_bios["sha256"] = hashlib.sha256(stage).hexdigest()
    return ((0, protective + header(1, count - 1, 2) + table),
            (backup, table + header(count - 1, 1, backup)),
            (part_bios["inicio_lba"], stage))


def regular(path):
    # Nem as entradas admitem dispositivos. Os utilitários FAT só recebem
    # arquivos de trabalho com nomes definidos aqui, sem sintaxe de offsets.
    source = Path(path).resolve(strict=True)
    if source.is_relative_to("/dev") or not source.is_file():
        raise ValueError(f"Entrada deve ser um arquivo regular fora de /dev: {path}")
    stream = os.fdopen(os.open(source, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb")
    if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
        stream.close()
        raise ValueError("A entrada mudou durante a abertura.")
    return stream


def esp(tmp, part, kernel):
    loader = ROOT / "boot/limine"
    hashes = dict(reversed(line.split()) for line in (loader / "SHA256SUMS").read_text().splitlines())

    def verified(name):
        with regular(loader / name) as source:
            payload = source.read()
        if hashlib.sha256(payload).hexdigest() != hashes.get(name):
            raise ValueError("Arquivo do carregador divergente do manifesto: " + name)
        return payload

    env = dict(os.environ, TZ="UTC", LC_ALL="C", SOURCE_DATE_EPOCH="946684800")
    image = tmp / "inicio.fat"

    def run(cmd, *args):
        return subprocess.run([cmd, "-i", image.name, *args], cwd=tmp, env=env,
                              check=True, stdout=subprocess.PIPE).stdout

    count = part["tamanho_mib"] * ALIGN
    run("mformat", "-C", "-F", "-T", str(count), "-c", "1", "-H", str(part["inicio_lba"]),
        "-N", "0x534e4547", "-v", "SEVEN", "::")
    run("mmd", "::/EFI", "::/EFI/BOOT", "::/Seven", "::/Seven/Nucleo")
    for index, (name, payload) in enumerate((("EFI/BOOT/BOOTX64.EFI", verified("BOOTX64.EFI")),
                                              ("limine-bios.sys", verified("limine-bios.sys")),
                                              ("LICENSE", verified("LICENSE")),
                                              ("limine.conf", CONFIG),
                                              ("Seven/Nucleo/Genesis.elf", kernel))):
        source = tmp / f"conteudo-{index}"
        with source.open("xb") as output:
            output.write(payload)
        run("mcopy", source.name, "::/" + name)
        if run("mcopy", "::/" + name, "-") != payload:
            raise ValueError("A verificação FAT32 falhou em " + name)
    with image.open("rb") as stream:
        bpb = stream.read(SECTOR)
    if (image.stat().st_size != count * SECTOR or bpb[82:90] != b"FAT32   "
            or bpb[11:14] != b"\0\x02\x01" or bpb[510:] != b"\x55\xaa"
            or struct.unpack_from("<II", bpb, 28) != (part["inicio_lba"], count)):
        raise ValueError("Geometria inesperada na partição de inicialização.")
    return image


def copy_partition(image, part, source):
    length = part["tamanho_mib"] * MIB
    if os.fstat(source.fileno()).st_size != length:
        raise ValueError("Tamanho de entrada divergente para " + part["nome"])
    start = part["inicio_lba"] * SECTOR
    image.seek(start)
    checksum = hashlib.sha256()
    zero = bytes(MIB)
    for _ in range(part["tamanho_mib"]):
        chunk = source.read(MIB)
        if len(chunk) != MIB:
            raise ValueError("Leitura incompleta da partição.")
        checksum.update(chunk)
        if chunk == zero:
            image.seek(MIB, os.SEEK_CUR)
        else:
            image.write(chunk)
    if source.read(1):
        raise ValueError("A origem mudou durante a cópia.")
    image.seek(start)
    check = hashlib.sha256()
    for _ in range(part["tamanho_mib"]):
        check.update(image.read(MIB))
    if check.digest() != checksum.digest():
        raise ValueError("Cópia divergente da partição " + part["nome"])
    part["sha256"] = checksum.hexdigest()


def build(kernel, zfs, output, homes=None):
    """Publica o arquivo completo por link exclusivo. Nunca abre o destino para escrita."""
    output = Path(output)
    parent = output.parent.resolve(strict=True)
    if (output.absolute().is_relative_to("/dev") or parent.is_relative_to("/dev")
            or not parent.is_dir() or output.name in ("", ".", "..")):
        raise ValueError("Escolha uma pasta de arquivos fora de /dev.")
    dest = parent / output.name
    if os.path.lexists(dest):
        raise FileExistsError(dest)
    with regular(kernel) as src:
        elf = src.read(32 * MIB + 1)
        if not elf.startswith(b"\x7fELF\x02\x01") or not 64 <= len(elf) <= 32 * MIB:
            raise ValueError("O kernel precisa ser ELF64 little endian de até 32 MiB.")
    plan = layout(LAB_MIB, lab=True)
    metadata = tables(plan)
    parts = plan["particoes"]
    with regular(zfs) as pool, tempfile.TemporaryDirectory(prefix=".seven-", dir=parent) as tmp:
        if os.fstat(pool.fileno()).st_size != parts[3]["tamanho_mib"] * MIB:
            raise ValueError("O arquivo do pool de laboratório precisa ter exatamente 128 MiB.")
        temp = Path(tmp)
        raw = temp / "laboratorio.raw"
        firmware = esp(temp, parts[1], elf)
        with raw.open("x+b") as stream, firmware.open("rb") as fat:
            stream.truncate(LAB_MIB * MIB)
            for lba, data in metadata:
                stream.seek(lba * SECTOR)
                stream.write(data)
            copy_partition(stream, parts[1], fat)
            copy_partition(stream, parts[3], pool)
            if homes is not None:
                with regular(homes) as data:
                    if os.fstat(data.fileno()).st_size != parts[5]["tamanho_mib"] * MIB:
                        raise ValueError("Tamanho inválido para Seven Dados.")
                    copy_partition(stream, parts[5], data)
            stream.flush()
            os.fsync(stream.fileno())
            for lba, data in metadata:
                stream.seek(lba * SECTOR)
                if stream.read(len(data)) != data:
                    raise ValueError("A conferência das tabelas ou do carregador BIOS falhou.")
            stream.seek(0)
            plan.update(sha256=hashlib.file_digest(stream, "sha256").hexdigest(),
                        kernel_sha256=hashlib.sha256(elf).hexdigest())
        os.link(raw, dest)
    return plan


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="acao", required=True)
    preview = actions.add_parser("plano", help="Simular sem criar arquivo")
    preview.add_argument("--gib", type=int, required=True)
    lab = actions.add_parser("laboratorio", help="Criar uma imagem RAW de 500 MiB com dados de teste")
    for name in ("kernel", "zfs", "saida"):
        lab.add_argument("--" + name, type=Path, required=True)
    lab.add_argument("--dados", type=Path)
    args = parser.parse_args()
    try:
        result = (layout(args.gib * 1024) if args.acao == "plano"
                  else build(args.kernel, args.zfs, args.saida, args.dados))
    except FileExistsError:
        parser.error("O destino já existe. Escolha um nome novo.")
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
