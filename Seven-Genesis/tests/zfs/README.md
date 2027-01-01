# Disco ZFS de referência do Genesis

A imagem [genesis.raw.zst](genesis.raw.zst) contém um pool ZFS real exportado. Ela permite conferir o leitor do Genesis com dados escritos e relidos pelo OpenZFS. O disco contém apenas arquivos de teste, sem carregador de inicialização. Use uma cópia em uma VM descartável.

## Verificar a imagem

Partindo da raiz do Genesis, use um diretório temporário com pelo menos 128 MiB livres.

```sh
origem="$PWD/tests/zfs"
ensaio=$(mktemp -d)
(cd "$origem" && sha256sum --quiet -c SHA256SUMS)
zstd -qd "$origem/genesis.raw.zst" -o "$ensaio/genesis.raw"
(cd "$ensaio" && sha256sum -c "$origem/raw.sha256")
```

O arquivo descompactado tem 134.217.728 bytes. O pool `genesis` usa um único dispositivo do tipo arquivo, com os rótulos diretamente no volume, sem partição intermediária. O produtor usa OpenZFS 2.4.5 com o formato de disco 28 para obter metadados compatíveis com o perfil de leitura em teste. O setor tem 512 bytes, com `ashift=9`. Os arquivos usam Fletcher4 e compressão desligada. Os metadados podem usar LZJB.

| Caminho | Conteúdo |
| --- | --- |
| `/Pessoas/Gabriel/Documentos/nota.txt` | Texto UTF-8 de 21 bytes contendo “Olá, Seven Genesis!” e uma quebra de linha LF |
| `/Seven/Aplicativos/teste.elf` | Amostra [saida.elf](../linux/saida.elf) |
| `/Seven/Aplicativos/teste.exe` | Amostra [saida.exe](../windows/saida.exe) |
| `/Seven/Aplicativos/teste.apk` | Amostra [saida.apk](../android/saida.apk) |

As pastas `Ajustes`, `Drivers`, `Nucleo`, `Recursos` e `Servicos` sob `/Seven` estão vazias. Os nomes em disco usam caracteres ASCII nesta massa de teste. Os hashes de cada arquivo constam em [files.sha256](files.sha256). As amostras permitem conferir o transporte dos bytes e não demonstram compatibilidade geral com os três tipos de aplicativo.

## Como a referência foi criada

O [gerador](producer/create.py) roda sem privilégios administrativos em um hospedeiro x86-64. Ele prepara uma VM auxiliar QEMU com duas CPUs virtuais em TCG, 1 GiB de memória, rede desligada e um único disco virtual novo. A VM usa um núcleo auxiliar com os módulos OpenZFS para produzir a massa. Esses módulos só são carregados na VM auxiliar. O kernel do Genesis e sua ISO não dependem dessa VM para ler o disco.

1. O hospedeiro confere o SHA-256 de cada pacote antes de extrair em uma pasta privada. Nenhum pacote é instalado no hospedeiro. Os arquivos de compilação ficam nessa pasta.
2. O [programa inicial da VM](producer/init.guest) cria o pool sobre um arquivo temporário dentro da VM. Monta o sistema, copia as amostras, verifica seus hashes, sincroniza, desmonta e exporta o pool.
3. A VM copia o arquivo exportado para o disco virtual. O [verificador](producer/verify) exige igualdade dos hashes do arquivo de origem na VM, do disco virtual na VM e do arquivo no hospedeiro.
4. O utilitário `zdb` lê rótulos, descreve objetos e verifica as somas dos blocos. Ele extrai os quatro arquivos por caminho e compara cada hash com o original. A leitura no hospedeiro é feita sem montar um pool.

O [registro da geração](provas/geracao.log), os [rótulos](provas/labels.txt), a [seção do conjunto de dados](provas/dataset.txt), a [travessia dos blocos](provas/blocos.txt) e o [registro da extração](provas/extracao.log) são da imagem de referência. Foram normalizados os finais de linha e os espaços em branco no fim de cada linha. O registro foi produzido na VM antes da inclusão da guarda de execução que exige PID 1 e a variável específica do gerador.

## Gerar outro disco com o mesmo conteúdo

O ambiente usado foi Debian 13 amd64 com Python 3.12, curl, dpkg-deb, GCC 14, Make, binutils, Perl, utilitários GNU, gzip, xz e QEMU 10.0.13. São usadas também bibliotecas dinâmicas comuns do hospedeiro, incluindo glibc, libcrypto e libtirpc. Reserve cerca de 2 GiB de disco temporário. Execute da raiz do projeto em uma pasta nova sem espaços. Nunca rode o arquivo `init.guest` no sistema hospedeiro.

```sh
origem="$PWD/tests/zfs"
ensaio=$(mktemp -d)
python3 -B "$origem/producer/create.py" "$ensaio/gerador"
(cd "$ensaio/gerador/recovered" && sha256sum -c "$origem/files.sha256")
```

O arquivo gerado fica em `$ensaio/gerador/genesis.raw`. O gerador consulta o repositório oficial do Debian para baixar os pacotes listados em [packages.lock](producer/packages.lock). Para repetir sem rede, acrescente `--cache /pasta/dos/pacotes` com os vinte arquivos originais. Se um pacote sair do espelho, use o cache verificado. Não substitua pacotes sem renovar o manifesto e validar a imagem. Cada execução gera identificadores e datas diferentes. Compare os arquivos extraídos e as propriedades do volume entre execuções. O hash completo em [raw.sha256](raw.sha256) identifica apenas o disco distribuído aqui.

### Procedência dos pacotes

Os índices consultados em 31 de dezembro de 2026 foram validados com `sqv` e o chaveiro de arquivo do Debian, antes de compilar o produtor. Em cada caso conferimos a assinatura de `InRelease`, o SHA-256 de `Packages.xz` e os hashes dos pacotes usados. A revisão do produtor está fixada para reproduzir esta referência. Os nomes de canais em uso podem mudar.

| Canal | Índice | SHA-256 do índice comprimido |
| --- | --- | --- |
| trixie | [main amd64](https://deb.debian.org/debian/dists/trixie/main/binary-amd64/Packages.xz) | `be3d7d96a040eda0505c1808cccc67f183bbc05dff0842c50f88e6c396557412` |
| trixie-backports | [contrib amd64](https://deb.debian.org/debian/dists/trixie-backports/contrib/binary-amd64/Packages.xz) | `455ae10b59b1acf5e60fc3b6e07dbe4fb8cd64dce8c446a0efc5ccdb13298167` |
