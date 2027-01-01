# Disco pessoal opcional do Genesis

As instruções abaixo descrevem o volume legado. Para contas e pastas da instalação GPT, consulte [Seven Dados](usuarios.md).

O Genesis pode manter as preferências e o bloco de notas entre sessões de uma mesma VM. A imagem é separada da ISO e do volume FAT16 de entrada. Sem o disco pessoal, os dados ficam em memória durante a sessão.

## Criar e usar uma imagem de teste

Na raiz do projeto, gere uma imagem RAW vazia de 8 MiB em uma pasta existente. O criador abre um arquivo novo com permissões de leitura e escrita para o proprietário. Ele recusa caminhos em `/dev`, arquivos já existentes e links no destino.

```sh
mkdir -p .local/storage
python3 tools/personal_disk.py .local/storage/pessoal.raw
```

Para um teste no QEMU em uma máquina com vídeo, use a ISO gerada pelo projeto.

```sh
qemu-system-x86_64 -machine pc -accel tcg -m 256 -smp 1 -nic none \
  -vga none -device virtio-vga -cdrom out/seven-genesis.iso -boot order=d \
  -drive file=.local/storage/pessoal.raw,format=raw,if=none,id=personal,cache=writeback \
  -device virtio-blk-pci,disable-legacy=on,drive=personal -serial stdio
```

Salve uma nota e confira a linha `PERFIL salvo` na serial. Encerre a VM e repita apenas o comando do QEMU, com o mesmo arquivo. A mensagem `PERFIL lido` informa o tamanho do registro. Verifique a nota e as preferências na interface.

Use somente uma VM por arquivo e deixe o QEMU respeitar as solicitações de sincronização. As opções `-snapshot` e `cache=unsafe` comprometem a persistência esperada. Os dados ficam em **texto simples**. O CRC detecta corrupção acidental e não oferece autenticação. Guarde informações sensíveis fora da imagem de teste.

## Como o driver limita as gravações

O [driver](../src/store.rs) aceita a função PCI VirtIO Block moderna `1af4:1042`. Ele negocia a versão moderna e a operação FLUSH com uma fila de quatro descritores, um pedido por vez e consulta direta das conclusões. Exige mídia gravável, capacidade de 16.384 setores de 512 bytes e o marcador completo criado pela [ferramenta](../tools/personal_disk.py). A cada salvamento, confere o setor 0 e identifica onde o perfil está armazenado. No disco pessoal comum, o driver só pode escrever nos setores 1 a 6. Um disco pessoal comum nunca habilita a instalação.

| Setor | Uso |
| --- | --- |
| 0 | Identificação e autorização explícita da imagem |
| 1 | Cabeçalho da cópia A, gerações ímpares |
| 2–3 | Dados da cópia A |
| 4 | Cabeçalho da cópia B, gerações pares |
| 5–6 | Dados da cópia B |
| 7–16.383 | Espaço reservado, sem uso pelo driver |

Todos os inteiros usam a ordem little-endian. O setor 0 contém os 16 bytes `SEVEN-GENESIS-V1`, quatro inteiros de 32 bits com os valores 1, 512, 16.384 e 1.024, o marcador `ALLOW-SAVE-ONLY!`, preenchimento com zeros e CRC-32/ISO-HDLC dos primeiros 508 bytes.

Cada cabeçalho de cópia usa estes campos.

| Deslocamento | Tamanho em bytes | Conteúdo |
| --- | ---: | --- |
| 0 | 16 | `GENESIS-STATE-V1` |
| 16 | 8 | Geração positiva, sem reutilização por estouro |
| 24 | 4 | Comprimento dos dados, de 0 a 1.024 |
| 28 | 4 | CRC-32 dos 1.024 bytes, incluindo o preenchimento com zeros |
| 32 | 476 | Zeros |
| 508 | 4 | CRC-32 dos primeiros 508 bytes do cabeçalho |

### Conta da instalação FAT16

Após o cadastro, a instalação usa `S7PREF03` com 136 bytes de preferências, nome, sal e verificador. O byte seguinte contém o número de sites e antecede a lista de URLs e a nota. Sem sites, sobram 887 bytes para o texto. Um perfil anterior que não caiba no novo formato permanece bloqueado, sem truncamento. A entrada exige o PIN mesmo com o perfil em modo somente leitura. O PIN não cifra o disco.

### Formatos anteriores e perfil do laboratório

O [perfil da interface](../src/personal.rs) começa com oito bytes de assinatura e um byte de preferências. Os bits 0 a 3 indicam tema claro, contraste, teclado BR e relógio oculto. Os demais bits devem ser zero. A nota em UTF-8 ocupa até 960 bytes no fim do registro.

| Assinatura | Quando é gravada | Início da nota, em bytes a partir de zero | Tamanho máximo do perfil |
| --- | --- | ---: | ---: |
| `GNS-UI01` | Aparência padrão e volume sem ajuste explícito | 9 | 969 bytes |
| `GNS-UI02` | Algum espaço personalizado e volume sem ajuste explícito | 39 | 999 bytes |
| `GNS-UI03` | Volume definido pelo usuário, inclusive ao escolher 40 | 40 | 1.000 bytes |
| `GNS-UI04` | Um a quatro aplicativos de site | 41 + soma dos comprimentos e prefixos | 1.024 bytes |

Os formatos 02, 03 e 04 guardam cinco grupos de seis bytes entre as posições 9 e 38, um por espaço. Cada grupo registra modo de tema de 0 a 3, índice de cor de 0 a 6, fundo de 0 a 3, transparência de 0 a 100, posição do Dock de 0 a 1 e brilho de 20 a 100.

O volume vale 40 em um perfil novo e nos formatos 01 e 02. Enquanto o usuário não escolher um volume, esses formatos mantêm a disposição de bytes anterior. No formato 03, o byte na posição 39 guarda o volume de 0 a 100 para todos os espaços, imediatamente antes da nota. O valor zero representa silêncio. A interface recusa valores fora da faixa, cabeçalhos incompletos e assinaturas desconhecidas. Versões anteriores à 03 não leem perfis com o ajuste de volume.

O formato 04 guarda o volume na posição 39, com 255 indicando o padrão implícito. O byte 40 contém a quantidade de sites. Cada URL tem um byte de comprimento seguido de até 128 bytes ASCII. São permitidos HTTP e HTTPS, sem credenciais, consulta ou fragmento. O espaço disponível para a nota é o menor entre 960 bytes e o que sobrar dos 1.024 bytes. Se a instalação não couber, o aplicativo é recusado e a nota é preservada. Com disco, cada alteração na lista grava o perfil inteiro, inclusive a nota. Ao remover o último site, o formato volta a 01, 02 ou 03. A cópia de recuperação pode conservar a URL anterior. O conteúdo do perfil fica em texto claro.

A nota admite caracteres ASCII imprimíveis, quebras de linha e os caracteres de U+00A0 a U+00FF, incluindo acentos do português. O driver somente armazena e recupera bytes. A interface valida o conteúdo do perfil.

Cada salvamento usa o espaço oposto ao da geração válida mais recente. O driver escreve os dois setores de conteúdo, solicita FLUSH, grava o cabeçalho, solicita novo FLUSH e relê o registro antes de confirmar. Uma falha na sincronização final deixa incerto se o novo estado persistiu. A cópia anterior permanece disponível após uma atualização interrompida.

Ao abrir, o driver escolhe a geração íntegra mais alta. Se os dois cabeçalhos estão zerados, considera o disco novo. Se existem cabeçalhos e nenhum registro passa na validação, recusa o salvamento. Um erro de comunicação interrompe a operação. Duas cópias no mesmo arquivo ainda podem ser perdidas juntas. Para manter um backup, copie a imagem com a VM encerrada.

## Destino do instalador gráfico da VM

Use exclusivamente uma **nova imagem de laboratório** para testar a instalação. Não conecte discos físicos. O comando abaixo cria um arquivo de destino de 8 MiB, preservando qualquer arquivo existente de mesmo nome.

```sh
mkdir -p .local/storage
python3 tools/personal_disk.py --instalacao .local/storage/destino.raw
```

No comando do QEMU acima, use `file=.local/storage/destino.raw` no lugar do caminho do disco pessoal. A instalação é uma ação separada na interface. O destino, o disco pessoal comum e um sistema já instalado têm permissões diferentes.

| Formato | Setor 0 | Setor do marcador pessoal | Escrita normal do perfil | Instalação |
| --- | --- | ---: | --- | --- |
| Pessoal comum | Marcador pessoal | 0 | 1–6 | Desativada |
| Destino de laboratório | Autorização de instalação | 1.024 | 1.025–1.030 | Disponível após as verificações |
| Instalado | MBR reconhecido | 1.024 | 1.025–1.030 | Desativada |

A autorização de instalação usa a estrutura do marcador pessoal, com `GENESIS-DEST-V01` nos primeiros 16 bytes e `ALLOW-VM-INSTALL` nos bytes 32 a 47, seguida do CRC recalculado. O marcador pessoal comum precisa estar íntegro no setor 1.024. O MBR esperado termina em `55 aa`, com uma entrada ativa de tipo `0xef` iniciada no setor 2.048, de comprimento 14.336 setores. As demais entradas ficam vazias.

### Cópia, verificação e retomada

1. O driver exige uma imagem completa de 8 MiB com o MBR previsto. Confere os dois marcadores do destino e percorre o restante da mídia sem escrever. Preserva integralmente a região do perfil, setores 1.024 a 1.030 inclusive.
2. Cada setor fora da região preservada e do setor inicial precisa estar zerado ou já coincidir com a imagem. Qualquer conteúdo diferente impede a cópia, inclusive no último setor.
3. O driver reconfere a autorização. Ao copiar, ignora os setores já iguais e só escreve sobre setores zerados. Depois solicita FLUSH e compara todo o conteúdo copiado com a imagem.
4. O driver confere novamente os marcadores e só então troca o setor 0 pelo MBR. Solicita outro FLUSH e relê o MBR e o marcador do perfil. Uma instalação concluída não é elegível para nova instalação.

Se a VM parar antes da publicação do MBR, tente novamente com **a mesma imagem de instalação**. Somente uma cópia parcial com setores íntegros e compatíveis pode ser retomada. Uma gravação incompleta, alteração externa ou perda de um marcador pode exigir uma nova imagem de laboratório. Falha na sincronização final deixa o resultado incerto. Não há garantia de recuperação de um setor 0 parcialmente gravado.

Os testes unitários em memória simulam recusa de dados alheios, interrupção e retomada, uma escrita perdida, preservação do perfil, contagem circular dos índices de 16 bits da fila e recusa de reinstalação. O CRC fornece uma verificação de integridade acidental. Os marcadores são públicos e dependem de uma VM isolada e de uso exclusivo da imagem.

## Testar a recuperação em uma cópia

Em uma imagem criada para esta prova, conclua dois salvamentos com textos distintos e encerre a VM. O exemplo abaixo cria outro arquivo com um bit alterado nos dados da geração mais recente. O original permanece intacto. O exemplo interrompe a operação se as duas gerações não estiverem presentes.

```sh
python3 - <<'PY'
from pathlib import Path
import struct
import zlib

pasta = Path(".local/storage")
disco = bytearray((pasta / "pessoal.raw").read_bytes())
assert len(disco) == 8 * 1024 * 1024 and disco[:16] == b"SEVEN-GENESIS-V1"
copias = []
for setor in (1, 4):
    inicio = setor * 512
    cab = disco[inicio:inicio + 512]
    dados = disco[inicio + 512:inicio + 1536]
    assert cab[:16] == b"GENESIS-STATE-V1"
    geracao, tam, crc = struct.unpack_from("<QII", cab, 16)
    assert 0 < geracao and 0 < tam <= 1024 and crc == zlib.crc32(dados)
    assert zlib.crc32(cab[:508]) == struct.unpack_from("<I", cab, 508)[0]
    copias.append((geracao, inicio))
_, inicio = max(copias)
disco[inicio + 512] ^= 1
with (pasta / "copia-teste.raw").open("xb") as saida:
    saida.write(disco)
print("Geração esperada após recuperação", min(copias)[0])
PY
```

Inicie a VM com `file=.local/storage/copia-teste.raw` no lugar do caminho original. A interface deve exibir a nota da geração anterior. Testes adicionais do algoritmo em memória podem ser executados com `cargo test --locked --offline store::tests`.
