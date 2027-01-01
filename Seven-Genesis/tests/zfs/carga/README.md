# Ensaio de memória com 24 arquivos

O volume exportado tem 128 MiB e contém oito cópias das três amostras do Genesis. Os nomes vão de `app0` a `app7`, com as extensões `.elf`, `.exe` e `.apk` em `Seven/Aplicativos`. Os oito ELF conservam os bytes de `tests/linux/saida.elf` e recebem o byte `0x41` até completar exatamente 3 MiB por arquivo. Esse preenchimento evita que blocos de zeros virem trechos esparsos. Os outros arquivos preservam os bytes originais.

O conjunto ocupa 25.193.072 bytes de conteúdo nos aplicativos. O produtor confirmou com `zdb` 192 blocos de dados de 128 KiB em posições distintas para os ELF, além dos dados de EXE e APK. A compressão e a deduplicação ficam desligadas no conjunto ZFS. A compactação externa com Zstandard serve para armazenar a imagem. A prova mede o custo de listar e carregar os arquivos. As cópias repetem os mesmos três programas.

## Extrair a imagem pronta

Na raiz do Genesis, use uma pasta temporária com 128 MiB livres.

```sh
origem="$PWD/tests/zfs/carga"
trabalho=$(mktemp -d)
(cd "$origem" && sha256sum -c SHA256SUMS)
zstd -dq "$origem/genesis.raw.zst" -o "$trabalho/genesis.raw"
(cd "$trabalho" && sha256sum -c "$origem/raw.sha256")
```

## Gerar outra amostra

Complete primeiro a [produção do volume de referência](../README.md). O script reutiliza a pasta gerada, incluindo o kernel da VM produtora, o diretório `guest`, os módulos e as ferramentas do OpenZFS. Com o QEMU no PATH, execute na raiz do projeto, como usuário comum, indicando o diretório da produção anterior e uma pasta nova.

```sh
bash tests/zfs/carga/criar.sh /caminho/producao-anterior "$trabalho/nova"
cmp tests/zfs/carga/files.sha256 "$trabalho/nova/guest/files.sha256"
```

A produção ocorre em VM sem rede e grava apenas um arquivo novo de teste. O script confere os hashes no convidado e os arquivos recuperados por `zdb`. Compare o manifesto dos arquivos. Os horários, identificadores e setores de uma nova produção podem alterar o hash do volume.
