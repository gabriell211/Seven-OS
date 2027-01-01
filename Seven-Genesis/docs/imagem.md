# Imagem de disco de 8 MiB do laboratório

Esta página descreve a imagem FAT16 usada no teste legado. O procedimento para a GPT de 500 MiB está em [Instalação e primeiro início](instalacao.md).

O [gerador](../tools/install_image.py) recebe uma árvore de arquivos já
preparada pelo processo de montagem e o nome de um arquivo RAW novo.
Ele não precisa de acesso privilegiado. Use uma pasta de trabalho local
e arquivos de teste para VMs descartáveis.

```sh
python3 -B tools/install_image.py "$raiz" "$destino/disco.raw"
```

A pasta de destino deve existir, aceitar links físicos e estar fora de
`/dev`. O programa recusa um destino existente, inclusive links
simbólicos. O mtools formata somente o arquivo FAT temporário. A imagem
final é publicada por link físico exclusivo após a verificação das cópias
e do tamanho. Uma falha antes da publicação mantém o destino livre.

## Geometria

O arquivo ocupa 8.388.608 bytes, distribuídos em 16.384 setores de
512 bytes. A única partição está ativa na tabela MBR e tem tipo 0xEF.

| LBA | Uso na imagem nova |
| --- | --- |
| 0 | Assinatura de disco GENS, carregador BIOS e tabela MBR |
| 1 a 42 | Estágios do Limine para BIOS |
| 43 a 1023 | Preenchimento zerado |
| 1024 a 1030 | Sete setores zerados reservados para o perfil do instalador |
| 1031 a 2047 | Preenchimento zerado |
| 2048 a 16383 | Partição FAT16, 14.336 setores, um setor por cluster |

O gerador cria sempre uma imagem nova. A preservação dos setores do
perfil existente durante uma instalação cabe ao instalador na VM.

A partição contém os onze arquivos abaixo. O carregador UEFI encontra
`BOOTX64.EFI` no caminho de inicialização removível da arquitetura x86-64.

```text
/Seven/Nucleo/Genesis.elf
/limine.conf
/limine-bios.sys
/Seven/Inicio/LICENSE
/EFI/BOOT/BOOTX64.EFI
/Seven/Aplicativos/teste.elf
/Seven/Aplicativos/teste.exe
/Seven/Aplicativos/teste.apk
/FONT-LICENSE
/COPYING-MIT
/AVISOS.txt
```

O gerador usa `mformat`, `mmd` e `mcopy` com número de série fixo, fuso
UTC e `SOURCE_DATE_EPOCH=946684800`. Os dois testes de montagem com a
mesma árvore e mtools 4.0.48 produziram imagens idênticas. Com outras
versões das ferramentas, o setor de inicialização FAT pode variar.

## Como reproduzir o prefixo BIOS

O arquivo [limine-mbr.bin](../boot/limine-mbr.bin) inclui 22.016 bytes
extraídos de um disco temporário com a tabela de partições acima. O
Limine v8.7.0 é distribuído sob [licença BSD de duas cláusulas](../Seven/Inicio/LICENSE),
copyright de mintsuki e colaboradores. A licença acompanha também a
imagem final em `/Seven/Inicio/LICENSE`.

Use uma cópia local do [código e binários de origem](https://github.com/limine-bootloader/limine/tree/aad3edd370955449717a334f0289dee10e2c5f01)
com os dois arquivos na pasta `.local/limine/`. Verifique seus hashes
antes de compilar. Os comandos abaixo executam o instalador BIOS
exclusivamente sobre um arquivo novo em diretório temporário e comparam
o resultado ao prefixo distribuído no repositório.

```sh
set -eu
mkdir -p .local/mbr
sha256sum -c <<'CHECK'
bf95953c35a342d9c5b83a88a8c18933a662b6af5c00a3edc131daefe748dc47  .local/limine/limine.c
2b58563f9f274b5abc49637f3e70d798fbe4dd03ec5974fa2733a33e320ca2b0  .local/limine/limine-bios-hdd.h
e756ccf81469fe31b041028b009344df90db688fab8435ff46b31451518909b3  boot/limine-mbr.bin
CHECK
gcc -O2 -o .local/mbr/limine .local/limine/limine.c
python3 -B - <<'PY'
from pathlib import Path
import struct
import subprocess
import tempfile

base = Path('.local/mbr')
with tempfile.TemporaryDirectory(dir=base) as folder:
    image = Path(folder) / 'stage.raw'
    mbr = bytearray(512)
    mbr[440:444] = b'GENS'
    mbr[446:454] = bytes.fromhex('80 20 21 00 ef 05 04 01')
    struct.pack_into('<II', mbr, 454, 2048, 14336)
    mbr[510:] = bytes.fromhex('55 aa')
    with image.open('xb') as stream:
        stream.truncate(8 * 1024 * 1024)
        stream.write(mbr)
    subprocess.run([base / 'limine', 'bios-install', image], check=True)
    raw = image.read_bytes()
    end = (len(raw.rstrip(bytes(1))) + 511) // 512 * 512
    assert raw[446:512] == mbr[446:512] and end <= 1024 * 512
    assert raw[:end] == Path('boot/limine-mbr.bin').read_bytes()
PY
```

## Verificação do boot

Em QEMU TCG, teste uma cópia temporária com `-machine pc` e outra
com `-machine q35` e OVMF, usando uma cópia privada das variáveis UEFI.
Retire o CD virtual. Para conectar a imagem como dispositivo de sistema,
use os dois argumentos abaixo.

```sh
-drive "file=$copia,if=none,id=system,format=raw" \
-device virtio-blk-pci,disable-legacy=on,drive=system
```

A validação inicial observou o firmware correspondente, os três módulos,
VirtIO GPU em 1024 × 768 e `GENESIS_READY` pela serial nos dois boots.
O teste cobre somente o hardware virtual descrito.
