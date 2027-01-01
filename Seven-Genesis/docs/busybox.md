# Aplicativo ELF externo no Genesis

O ensaio usa o [BusyBox](https://busybox.net/) oficial do Alpine Linux para x86-64. Os dois programas são binários originais com musl estática. O procedimento mantém os bytes do distribuidor e escolhe a função do BusyBox pelo nome do arquivo ou pelos argumentos. A extensão `.apk` do pacote do Alpine identifica o formato de distribuição do Alpine. O arquivo submetido ao Genesis é o ELF que fica dentro dele.

## Versão e origem

Na consulta de 31 de dezembro de 2026 às 05h11 UTC no Cloud, o [manifesto oficial de latest-stable x86-64](https://dl-cdn.alpinelinux.org/alpine/latest-stable/releases/x86_64/latest-releases.yaml) indicou o ramo v3.25, versão 3.25.1. A [tabela de versões do Alpine](https://alpinelinux.org/releases/) aponta para a linha 3.25-stable. O [índice de pacotes da versão estável](https://dl-cdn.alpinelinux.org/alpine/latest-stable/main/x86_64/) listou `busybox-static-1.38.0-r13.apk`. Os downloads desse pacote pelo endereço do ramo e pelo alias latest-stable tinham o mesmo SHA-256. O Alpine pode atualizar esses endereços.

| Finalidade | Ramo e pacote | Arquivo local em `.local/elf12` | Bytes | Tipo ELF | Entrada |
| --- | --- | --- | ---: | --- | --- |
| Referência estável na data da consulta | [v3.25 · 1.38.0-r13](https://dl-cdn.alpinelinux.org/alpine/v3.25/main/x86_64/busybox-static-1.38.0-r13.apk) | `busybox-pie` | 1.046.880 | ET_DYN, PIE estático | `0x1bc79` |
| Apenas regressão de endereços fixos | [v3.22 · 1.37.0-r24](https://dl-cdn.alpinelinux.org/alpine/v3.22/main/x86_64/busybox-static-1.37.0-r24.apk) | `busybox` | 1.034.152 | ET_EXEC estático | `0x41a8b1` |

Cada imagem tem quatro segmentos PT_LOAD, dados GNU_PROPERTY e GNU_RELRO, sem PT_INTERP. A versão PIE também contém PT_DYNAMIC e realocações relativas RELR. Os hashes abaixo identificam precisamente o que se testou na etapa de obtenção.

| Objeto | SHA-256 |
| --- | --- |
| [Chave pública do Alpine](https://alpinelinux.org/keys/alpine-devel@lists.alpinelinux.org-6165ee59.rsa.pub) | `207e4696d3c05f7cb05966aee557307151f1f00217af4143c1bcaf33b8df733f` |
| Pacote da v3.25 | `5822fd18865b838db1b7a803084e9c54c72055d6d471d2482ac2444315a6a41d` |
| ELF da v3.25 | `d8183ca90f7fa4baec8cdb03f1922fd4926d618c56748a68f956ec56d74e0342` |
| Pacote da v3.22 | `df999906665ef6e59baf870715fc8a19bd350788ba016747f726f29ed3040f22` |
| ELF da v3.22 | `5493562116f854d59f948e56c16f747a57dd9c8f6382e02015dfb79b0f5f86a9` |

## Verificar antes de testar

Na raiz do Genesis, com Python 3, curl, OpenSSL e binutils disponíveis, rode o [script de obtenção](../tools/get_busybox.py). A primeira linha consulta a versão estável atual além de conferir os objetos fixados. As demais funcionam sem rede.

```sh
python3 -B tools/get_busybox.py --verify-current
python3 -B tools/get_busybox.py --check
readelf -h -l -d -W .local/elf12/busybox-pie
readelf -h -l -W .local/elf12/busybox
```

Se a versão do ramo mudar, a verificação de atualidade para e exige nova revisão. A execução sem `--verify-current` permanece vinculada às versões da tabela. Para repetir com o cache quando o espelho substituir uma revisão, conserve a chave e os pacotes com os nomes originais em `.local/elf12` e use `--offline`. A opção `--check` exige também os dois ELF extraídos. A opção `--variant pie` seleciona apenas a referência estável e `--variant exec` seleciona apenas a regressão.

O script confere o SHA-256 do pacote e da chave baixada por HTTPS. O OpenSSL valida a assinatura RSA/SHA-1 original do APK v2 sobre o membro gzip de controle. O campo `datahash` de `.PKGINFO` autentica o SHA-256 do membro gzip de dados. O script confere nome, arquitetura, versão e licença e lê somente `bin/busybox.static` do conteúdo. Confira também o SHA-256, o tamanho e o cabeçalho ELF. Os arquivos de destino ficam sem permissão de execução. O processo de obtenção não inicia os programas no hospedeiro.

## Testar no QEMU

Siga a [preparação do ambiente](metodo.md). Além dos requisitos de compilação, o ensaio usa mtools, Pillow, QEMU e OVMF.

```sh
export GENESIS_OUT="$PWD/out/prova-musl"
make iso
python3 -B tools/musl_checks.py
(cd "$GENESIS_OUT/musl-pie" && sha256sum --quiet -c SHA256SUMS)
(cd "$GENESIS_OUT/musl-exec" && sha256sum --quiet -c SHA256SUMS)
```

O [roteiro](../tools/musl_checks.py) exige o cache verificado e aceita as mesmas opções de variante. Para cada versão, monta um FAT16 temporário de 16 MiB com três cópias idênticas do ELF e as provas auxiliares de EXE e APK. Lê os cinco arquivos de volta com mtype e compara cada byte. O QEMU inicia a mesma ISO em BIOS e UEFI, com i440FX, disco IDE protegido por snapshot, vídeo VirtIO, 256 MiB, uma CPU virtual, TCG e rede desligada. O RTC parte de 30 de dezembro de 2026 às 10h07 UTC. A data da VM é fixa e independente da data de consulta ao repositório.

Nas duas primeiras páginas do catálogo, o duplo clique executa `DATE.ELF` e `UNAME.ELF`. O roteiro compara data, hora, nome do sistema e pixels dos textos. Na terceira página, o terminal recebe cinco chamadas de `BUSYBOX.ELF`.

| Comando no Genesis | Saída esperada |
| --- | --- |
| `run elf expr 7 * 6` | `42` |
| `run elf uname -m` | `x86_64` |
| `run elf id -u` | `1000` |
| `run elf date +%Y-%m-%d` | `2026-12-30` |
| `run elf printf %s sete` | `sete` |

A validação exige uma entrada em CPL 3 e uma saída com o mesmo PID, quantidade positiva de chamadas e retorno zero para cada execução. Também exige sete PIDs diferentes e preservação da imagem FAT16. Os registros de console, capturas e `resultados.json` ficam no diretório de cada variante. A prova de procedência é independente da prova de execução. Mesmo um ensaio aprovado só cobre os caminhos testados desse utilitário. Carregadores dinâmicos, bibliotecas compartilhadas, interfaces gráficas e os demais comandos do BusyBox exigem provas próprias.

## Licença e fontes

Os dois pacotes declaram [GPL-2.0-only](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html). Os executáveis de ensaio e os pacotes ficam em cache local ignorado pelo Git e fora da ISO. As receitas do Alpine informam configuração, correções e dependências usadas nas compilações.

- Para a referência, consulte [BusyBox 1.38.0](https://distfiles.alpinelinux.org/distfiles/v3.25/busybox-1.38.0.tar.bz2) e a [receita e correções do Alpine no commit 4d62dac8](https://gitlab.alpinelinux.org/alpine/aports/-/tree/4d62dac8d4f41291a4424ce7bc29773a53d72336/main/busybox).
- Para a regressão, consulte [BusyBox 1.37.0](https://distfiles.alpinelinux.org/distfiles/v3.22/busybox-1.37.0.tar.bz2) e a [receita e correções do Alpine no commit e5808491](https://gitlab.alpinelinux.org/alpine/aports/-/tree/e5808491252be4fa64843c0390813fd8d33edb40/main/busybox).
