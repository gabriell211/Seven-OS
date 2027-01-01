"""Compara todos os setores BIOS/UEFI a partir do módulo extraído da ISO."""
import json
import os
from pathlib import Path
import struct
import zlib
import subprocess
from tempfile import TemporaryDirectory

from pack_gpt import COUNT, INDEX, LIMIT, SECTOR, V2_DATA
from zfs_bench import ROOT, digest

OUT = Path(os.environ.get('GENESIS_OUT', ROOT / 'out')).resolve()


def dictionary(module):
    # A meta de 940 KiB vale para este ensaio com 128 MiB. O formato e o
    # empacotador continuam aceitando até 3 MiB.
    if not SECTOR <= module.stat().st_size <= LIMIT:
        raise ValueError('Tamanho de módulo inválido')
    packet = module.read_bytes()
    magic, length, sectors = struct.unpack_from('<16sII', packet)
    if (magic != b'GENESIS-IMAGE-V5' or sectors != COUNT or length < V2_DATA
            or length % SECTOR or len(packet) % SECTOR):
        raise ValueError('Cabeçalho da cápsula V5 inválido')
    if len(packet) > 940 * 1024:
        raise ValueError('Módulo acima da meta de 940 KiB para a VM com 128 MiB')
    mask = SECTOR + length
    length_z, = struct.unpack_from('<I', packet, mask)
    end = mask + 4 + length_z
    refs = (end + SECTOR - 1) // SECTOR * SECTOR
    decoder = zlib.decompressobj(-15)
    table = decoder.decompress(packet[mask + 4:end], COUNT // 8 + INDEX + 1)
    if (not decoder.eof or decoder.unused_data or len(table) != COUNT // 8 + INDEX
            or any(packet[end:refs])):
        raise ValueError('Mapa DEFLATE inválido')
    count = sum(value.bit_count() for value in table[:COUNT // 8])
    start = refs + (2 * count + SECTOR - 1) // SECTOR * SECTOR
    if start > len(packet) or count > 65535:
        raise ValueError('Tabela de referências inválida')
    shared = (length - V2_DATA) // SECTOR
    reused = sum(i < shared for (i,) in struct.iter_unpack('<H', packet[refs:refs + count * 2]))
    added = (len(packet) - start) // SECTOR
    return dict(versao=5, tabela_bytes=refs - mask, v2_bytes=length, referencias=count, reuso_v2=reused,
                reuso_gpt=count - reused - added, setores_novos=added,
                tamanho_equivalente_v3_bytes=mask + COUNT // 8 + INDEX + count * SECTOR)


def main():
    iso = OUT / 'seven-genesis.iso'
    gpt = OUT / 'sistema-gpt.raw'
    small = OUT / 'sistema.raw'
    with TemporaryDirectory(prefix='leitura-gpt-') as tmp:
        module, kernel = (Path(tmp) / s for s in ('instalar.bin', 'Genesis.elf'))
        subprocess.run(['xorriso', '-abort_on', 'FAILURE', '-osirrox', 'on', '-indev', iso,
                        '-extract', '/Seven/Instalacao/instalar.bin', module,
                        '-extract', '/Seven/Instalacao/Genesis.elf', kernel], check=True)
        if (digest(kernel) != digest(OUT / 'genesis.elf') or gpt.stat().st_size != COUNT * SECTOR
                or small.stat().st_size != 8 * 1024**2):
            raise ValueError('ISO e modelo de instalação divergentes')
        layout = dictionary(module)
        env = dict(os.environ, GENESIS_GPT_MODULE=str(module), GENESIS_GPT_RAW=str(gpt),
                   GENESIS_GPT_ELF=str(kernel), GENESIS_V2_RAW=str(small))
        result = subprocess.check_output(['cargo', 'test', '--offline', '--locked', '--release',
                                          'install_media::tests::packed_gpt_matches_source_when_provided',
                                          '--', '--exact'], env=env, cwd=ROOT, text=True)
        if '1 passed; 0 failed' not in result:
            raise RuntimeError(result)
        data = dict(**layout, iso_sha256=digest(iso), kernel_sha256=digest(kernel), gpt_sha256=digest(gpt),
                    v2_sha256=digest(small), setores_v2=small.stat().st_size // SECTOR,
                    modulo_sha256=digest(module), modulo_bytes=module.stat().st_size,
                    setores_por_metodo=gpt.stat().st_size // 512, sequencial=True, aleatorio=True)
        (OUT / 'capsula.json').write_text(json.dumps(data, indent=2) + '\n')
        print(result.strip())


if __name__ == '__main__':
    main()
