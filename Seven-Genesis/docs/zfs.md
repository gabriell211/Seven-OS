# Discos do Seven Genesis e consumo de memória

## O que já funciona

O núcleo do Genesis lê um pool ZFS exportado e abre programas de `Seven/Aplicativos` por duplo clique. O ensaio usa um disco GPT descartável de 500 MiB. O núcleo lê a partição Seven A diretamente, através de IDE no i440FX ou VirtIO Block no Q35. Só o carregador precisa do FAT32 da partição de firmware.

O [instalador gráfico](instalacao.md) aceita destinos de teste identificados previamente. Além do modelo de 8 MiB com FAT16, há um disco virtual de 500 MiB para GPT. O gerador prepara a imagem de referência e a incorpora à mídia de instalação. Após confirmação, o núcleo verifica o destino e grava os setores necessários para reproduzir essa imagem. O pool de aplicativos permanece somente para leitura. [Seven Dados](usuarios.md) contém um segundo pool com dois arquivos pré-alocados para o catálogo pessoal.

## Organização do disco

O comando `python3 -B tools/seven_disk.py plano --gib 128` calcula o layout, sem abrir um dispositivo. Há espaço de 1 MiB em cada extremidade para as duas tabelas, alinhamento de 1 MiB e setores lógicos de 512 bytes. O plano parte de 64 GiB. Somente a disposição reduzida da VM foi testada com um sistema inicializável.

| Partição | Plano para instalação | Ensaio de 500 MiB | Estado |
| --- | --- | --- | --- |
| Seven Legado | 2 MiB | 2 MiB | Estágios BIOS do Limine |
| Seven Inicio | 512 MiB | 96 MiB | FAT32 com a aplicação UEFI e o núcleo |
| Seven Resgate | 1 GiB | 16 MiB | Reservada |
| Seven A | 12% do disco, de 12 a 32 GiB | 128 MiB | ZFS exportado, leitor nativo |
| Seven B | Mesmo tamanho de A | 128 MiB | Reservada para a próxima base |
| Seven Dados | Restante | 128 MiB | Pool pessoas, catálogo local em dois arquivos |

O caminho de firmware `EFI/BOOT/BOOTX64.EFI` permite o início sem cadastrar a VM previamente. As pastas próprias são `Seven/Nucleo`, `Seven/Servicos`, `Seven/Drivers`, `Seven/Recursos`, `Seven/Ajustes` e `Seven/Aplicativos`. O exemplo de documento está em `Pessoas/Gabriel/Documentos/nota.txt`. Na massa de teste, o documento e os aplicativos dividem Seven A. As pastas de componentes ainda vazias constam do [inventário](../tests/zfs/README.md).

O leitor compara as duas GPTs, os limites de cada partição, os GUIDs, a geometria e o MBR protetor. Aceita uma cópia íntegra se a outra falhar por leitura ou CRC. Recusa tabelas íntegras divergentes. A sessão exige que o identificador do disco e o da partição de firmware correspondam à origem registrada pelo carregador. Uma ISO com disco reconhecido continua na instalação.

Na leitura de aplicativos, o transporte VirtIO da GPT de 500 MiB recusa gravações. O [instalador](../src/store/deploy.rs) exige marcadores no destino e recusa dados incompatíveis antes de gravar. Depois da instalação, a [gravação de ajustes](../src/store/settings.rs) usa somente os setores 1.025 a 1.030, antes da primeira partição, em discos marcados e graváveis com suporte a FLUSH. Esses setores ficam fora do pool.

## Memória e leitura

O leitor é próprio. O código do OpenZFS é usado na produção e na conferência das imagens de referência, fora do Genesis. Não há ARC do OpenZFS no Genesis nem uma reserva de memória proporcional ao tamanho do pool.

- O leitor confere o SHA-256 das etiquetas setor por setor. Só conserva o prefixo necessário à lista de propriedades. Nos dois volumes de referência, esse prefixo ocupa 1 KiB. A lista pode crescer até o limite físico da etiqueta.
- A varredura lê os cabeçalhos de todos os candidatos a raiz. Verifica os setores restantes quando há uma transação candidata e recusa uma raiz anterior à exportação. O leitor também rejeita raízes divergentes na mesma transação.
- Na descompressão de blocos indiretos LZJB, uma janela de 1 KiB permite extrair um ponteiro de 128 bytes sem reservar os 128 KiB do bloco inteiro. A validação continua até o fim da entrada.
- Durante a indexação, cada metadnode guarda no máximo uma folha verificada de até 16 KiB. Ao terminar, o sistema descarta o volume e sua cache. O índice mantém nomes, tamanhos e os ponteiros necessários para abrir os arquivos.
- Ao abrir um aplicativo, o leitor confere os blocos e entrega os bytes ao carregador. Uma nova abertura confere o conteúdo de novo. O custo de reler o arquivo é a contrapartida da economia de RAM. Um arquivo inconsistente não segue para execução.
- O leitor tenta as réplicas internas disponíveis quando há erro de leitura ou checksum. Um único disco continua sujeito a perda do dispositivo. Nenhuma cópia é reparada automaticamente.

### Leitura direta e limites por pedido

A revisão `4849ce3` mudou o caminho de leitura dos aplicativos.

- [O leitor de arquivos](../src/zfs/dmu.rs) agrupa até 32 ponteiros de 128 bytes na pilha por abertura. Isso evita reler um bloco indireto para cada bloco de dados vizinho. A janela de 4 KiB é liberada com a chamada.
- [O leitor de blocos](../src/zfs/block.rs) transfere setores completos sem compressão diretamente ao vetor do arquivo. Em leituras parciais, usa outra janela de 4 KiB na pilha para as extremidades e os bytes descartados. A soma Fletcher4 ou SHA-256 cobre o bloco físico inteiro, inclusive a parte descartada. Se uma cópia falhar, a leitura da próxima começa do zero.
- [A interface de disco](../src/zfs.rs) valida o intervalo completo de 1 a 256 setores de 512 bytes antes de ler. [O transporte VirtIO](../src/store.rs) divide o pedido em grupos de até sete setores, usando a página de DMA de 4 KiB da própria fila. O lote de até 64 setores usado pelo instalador pertence a outro caminho de E/S.
- LZJB usa a janela de 1 KiB também ao copiar dados para o destino. O bloco comprimido ainda ocupa memória. LZ4 ainda expande o bloco lógico inteiro antes da cópia.

### Resultados das duas imagens pequenas

O [ensaio isolado](../tools/zfs_bench.py) mede os pedidos ao alocador do processo de teste durante abertura, enumeração e leitura dos três arquivos. A mesma instrumentação compara a [referência inicial](../tests/zfs/memoria/medida-fonte-base.tar.zst) com o leitor da etapa 15. As medições abaixo são históricas. Cada nova execução identifica as fontes medidas por SHA-256. Cada medição foi repetida três vezes em processo novo, com resultados idênticos. Os dois pools foram produzidos independentemente. A conferência do conteúdo é byte a byte.

| Leitura integral | Antes, volume 1 | Depois, volume 1 | Antes, volume 2 | Depois, volume 2 |
| --- | ---: | ---: | ---: | ---: |
| Pico de bytes alocados simultaneamente | 136.402 | 35.840 | 136.402 | 35.840 |
| Bytes solicitados ao longo do ensaio | 6.226.993 | 226.915 | 5.819.953 | 217.699 |
| Leituras de setores | 2.379 | 1.613 | 2.352 | 1.595 |
| Leituras repetidas | 361 | 103 | 343 | 94 |
| Bytes retidos após descarte | 0 | 0 | 0 | 0 |

O pico caiu **73,7%** nos dois volumes. Na leitura integral, os 7.513 bytes destinados aos aplicativos ficam fora do contador. O método exclui pilha, arredondamento do alocador, transporte da VM e GPT. A medida não representa a RAM total do sistema ou seu tempo de inicialização.

No modo sob demanda, os buffers de cada aplicativo entram no contador. O pico continuou em 35.840 bytes. O índice residente de três entradas ficou em 2.675 bytes após cada abertura e foi liberado no encerramento do ensaio. O primeiro volume teve 1.597 leituras até o índice e mais 9, 4 e 3 setores para os arquivos ELF, EXE e APK. A serial da VM confirmou a mesma sequência.

### Catálogo de 24 arquivos e leitura sob demanda

O [teste de carga](../tools/zfs_stress.py) usa um terceiro [volume de 24 arquivos](../tests/zfs/carga/README.md). São oito cópias das três amostras. Cada ELF tem 3 MiB por preenchimento com o byte 0x41. O conteúdo total dos aplicativos é de 25.193.072 bytes, sem compressão ou deduplicação pelo ZFS. O preenchimento aumenta a leitura, sem aumentar o tamanho do código executado.

O [ensaio no hospedeiro](../tools/zfs_large.py) compara a [referência da etapa 14](../tests/zfs/memoria/etapa14-leitor.tar.zst), revisão `0ea4e76`, com as fontes locais. Essa referência já contém otimizações anteriores e difere da usada para os dois volumes pequenos. Nas medições da etapa 15, cada versão produziu os mesmos números em três processos separados com Rust 1.101.0. Cada processo conferiu os 24 hashes e liberou cada arquivo antes de abrir o próximo. O índice ocupou 21.376 bytes. Após descartar o índice, o saldo de alocações foi zero.

| Por abertura de um ELF de 3 MiB | Etapa 14 | Etapa 15 |
| --- | ---: | ---: |
| Pico do leitor, em bytes no heap | 3.298.176 | 3.171.712 |
| Temporários no pico, em bytes | 131.072 | 4.608 |
| Pedidos ao alocador | 49 | 2 |
| Setores lidos, incluindo metadados | 6.360 | 6.153 |
| Setores relidos durante a abertura | 207 | 0 |

O cálculo dos temporários desconta o índice e os 3.145.728 bytes do próprio arquivo. A queda foi de **96,5% nos temporários** e **3,8% no pico do leitor**. A pilha, incluindo as duas janelas de 4 KiB, fica fora da medição. A reserva de memória dinâmica do núcleo continua em 6 MiB.

### Leituras observadas na VM

Em Q35 com VirtIO, o ensaio percorreu oito páginas e abriu os 24 arquivos em sequência em cada sessão, com BIOS e 64 MiB ou UEFI e 128 MiB. A enumeração leu 1.648 setores do pool. Um clique selecionou cada item sem iniciar a leitura. O duplo clique abriu a amostra e a resposta esperada apareceu na serial.

O programa consultou `query-blockstats` no QEMU antes e depois de cada abertura. A execução preliminar com o leitor anterior registrou 6.360 operações de leitura por ELF. Na etapa 15, foram **890 operações para 6.153 setores** por ELF, nos dois firmwares. Os identificadores SHA-256 dos núcleos medidos começam por `5f7b21eb3fd0` e `f6432de11855`, respectivamente. A redução de 86% nas operações resulta principalmente do agrupamento de setores. Os contadores representam o dispositivo virtual e não medem latência ou acessos físicos ao armazenamento do hospedeiro.

### Como repetir

Use as dependências do [método de testes](metodo.md), Python 3.12 ou superior e zstd. Reserve espaço em um diretório temporário. Os programas criam arquivos novos em pastas de ensaio. As VMs ficam sem rede.

```sh
export GENESIS_OUT="$(mktemp -d)"
make estrutura
(cd "$GENESIS_OUT" && sha256sum -c SHA256SUMS && sha256sum -c estrutura.sha256)
```

Para medir só o leitor no hospedeiro, execute na raiz do projeto com uma pasta de saída nova.

```sh
export GENESIS_OUT="$(mktemp -d)"
python3 -B tools/zfs_regression.py
python3 -B tools/zfs_large.py --repeticoes 3
```

- `memoria/antes.json` e `memoria/depois.json` identificam as fontes, o compilador e as fases das duas imagens pequenas. O teste limita o pico sob demanda a 48 KiB e o índice a 4 KiB.
- `memoria/grandes.json` registra as duas versões do leitor na carga de 24 arquivos. O campo `elf_3_mib` informa o maior pico e soma os pedidos e setores das oito aberturas. A tabela acima usa as linhas individuais de `etapas`, de `app0.elf` até `app7.elf`.
- A bateria completa grava `carga/resultados.json`. Para repetir apenas a parte de E/S, execute `make iso` e depois `python3 -B tools/zfs_stress.py` na mesma pasta de saída. Para comparar núcleos, repita o script com um `genesis.elf` por pasta e consulte `leituras_qmp` de cada firmware. O script mede um núcleo por vez. O [relatório da bateria](../tools/structure_report.py) limita os temporários de cada ELF a 8 KiB no hospedeiro e as leituras a 1.024 operações e menos de 6.360 setores na VM.
- O [ensaio de inicialização](../tools/zfs_checks.py) usa BIOS com 64 MiB e UEFI com 128 MiB, em IDE e VirtIO. Valida os duplos cliques no disco sem CD, repete o início pela ISO com o disco conectado e corrompe as quatro etiquetas somente na cópia temporária. Nas duas últimas situações, a sessão permanece fechada. Os registros ficam em `zfs/resultados.json`.

Os limites pertencem às massas de teste. As aberturas sequenciais dessas amostras não demonstram suporte a aplicações comerciais ou a várias instâncias simultâneas.

## Limites

O perfil aceita um único dispositivo exportado, versão de formato 28, diretórios MicroZAP e um subconjunto de FatZAP, dnodes de 512 bytes, Fletcher4 ou SHA-256 e blocos sem compressão, LZJB ou LZ4. O cache de folha não cobre todo tipo de bloco. Blocos de dados e outros caminhos de descompressão ainda podem usar buffers de até 128 KiB por bloco. O catálogo aceita até oito arquivos por formato, ELF de até 3 MiB e EXE ou APK de até 128 KiB. Os limites pertencem a este protótipo.

Ainda faltam criação e escrita nativas do pool, criptografia, snapshots, recuperação completa, atualização A/B, testes de perda de energia e benchmarks de desgaste, fragmentação e latência em uso diário. Verificações de integridade detectam corrupção. Um atacante capaz de substituir o disco e o carregador exige autenticação independente da cadeia de inicialização. Não há promessa de sistema selado ou proteção contra esse cenário.
