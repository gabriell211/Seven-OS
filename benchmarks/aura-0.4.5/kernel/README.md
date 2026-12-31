# Qual kernel está na prévia 0.4.5?

A VM informou **7.3.0-rc5-seven**. O Seven OS Aura usa Linux com configuração própria, módulos e integração de aplicativos e serviços. O código compartilhado com o Linux inclui NTSYNC, Binder, os drivers de vídeo e os mecanismos de integridade. A identificação do sistema, a escolha das opções e sua integração são trabalhos distintos da autoria desses recursos.

[Configuração da imagem](config-seven) · [Padrão x86-64 do Linux 7.3](config-linux-7.3) · [Diferenças de configuração](opcoes.diff) · [Módulos](modulos.tsv) · [Mudanças após a importação](apos-importacao.tsv)

## O que mudou

| Recurso | Padrão x86-64 do Linux 7.3 | Seven 0.4.5 |
| --- | --- | --- |
| Emulação de 32 bits e despacho de chamadas pelo aplicativo | Integrados | Integrados |
| [NTSYNC](https://github.com/torvalds/linux/blob/v7.3/drivers/misc/ntsync.c) | Disponível, desligado | Integrado |
| Android Binder | Desligado | Integrado |
| VBoxVideo e VMware SVGA | Desligados | Integrados, com VBoxGuest como módulo |
| dm-verity, dm-crypt, EROFS e Btrfs | Desligados | Integrados |
| Assinatura obrigatória dos módulos | Desligada | Ativa na configuração |
| USB serial e CDC ACM | Desligados | Desligados na configuração principal, seis módulos entregues separadamente |

O padrão da tabela é o alvo de desenvolvimento `x86_64_defconfig`. Cada distribuição pode configurar o kernel de outra maneira. Essa tabela não mede a configuração do Ubuntu ou do Mint. O Seven também habilita `LOCK_DOWN_KERNEL_FORCE_INTEGRITY`. A presença dessas opções, por si só, não demonstra segurança superior. A comparação não inclui auditoria independente de segurança.

**Módulos.** A árvore de montagem contém 109 módulos, 103 em Zstandard e seis sem compressão. O `modinfo` informa a versão esperada e o algoritmo SHA-512 para os 109. O [inventário](modulos.tsv) traz o SHA-256 de cada arquivo como distribuído. A leitura dos metadados não autentica as assinaturas. Os seis adicionais são `usbserial`, `ftdi_sio`, `cp210x`, `ch341`, `pl2303` e `cdc-acm`. O [relatório anterior da prévia](https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/RESULTADOS.md) descreve o carregamento desses seis em outra execução. O script de compilação presente no patch da versão já solicita os módulos. Para reproduzir a imagem existente, considere também a configuração arquivada.

## Origem e patches

A [revisão do Seven](https://github.com/gabriell211/Seven-OS/tree/fe04e2fd9022ad359d848c607d5f891469f7f22f) tem histórico próprio. Pela comparação dos objetos Git, a correspondência mais próxima é [Linux ce1e022](https://github.com/torvalds/linux/commit/ce1e0223d8ad4211275c82a17ed6d43ab81e13d9), entre as versões 7.3-rc5 e 7.3-rc6. A árvore contém a atualização de `drivers/of` e ainda não inclui a alteração seguinte em `drivers/char/tpm`. A identificação é por conteúdo. O histórico do Seven começa com uma [importação](https://github.com/gabriell211/Seven-OS/commit/073b365c34b61c722f580addea33ae32af3fe725).

- **Trabalho após a importação.** Excluindo `seven/` e `.github/`, [29 caminhos mudaram](apos-importacao.tsv). Desses, 24 restauram fontes Assembly idênticas às da base. O [patch dos outros cinco arquivos](identidade.patch) mostra o nome e o sufixo em `Makefile`, a identificação do menu em `Kconfig`, o texto de inicialização, o README histórico e um espaço removido de um comentário. `UTS_SYSNAME` permanece Linux. Não encontramos nesses cinco arquivos uma implementação nova do NTSYNC ou de drivers.
- **Diferenças herdadas.** Dos 96.049 arquivos da base identificada, 93.253 coincidem em bytes e modo. O [inventário por caminho](delta-base.tsv) distingue 1.342 alterações de permissão, 93 links convertidos em arquivos regulares, 1.319 fontes `.S` ausentes, 11 outras ausências e 13 colisões entre grafias em maiúsculas e minúsculas. Doze dessas colisões atingem Netfilter. Há 18 arquivos com alteração de conteúdo, incluindo as 13 cópias de nomes colididos e os cinco arquivos descritos acima.
- **Efeito na compilação.** O repositório precisa de preparação em sistema de arquivos que diferencie maiúsculas de minúsculas. O [script de montagem](https://github.com/gabriell211/Seven-OS/blob/fe04e2fd9022ad359d848c607d5f891469f7f22f/seven/build.sh#L23-L63) busca [v7.3-rc5](https://github.com/torvalds/linux/tree/v7.3-rc5). Os [154 caminhos de recuperação x86-64](rc5-sources.tsv) conferem entre essa tag e ce1e022. Restaurar só arquivos ausentes deixa as variantes sobrescritas sem correção. Essa diferença limita a reprodução da compilação a partir de um clone bruto.
- **Comparação com a versão final.** Contra [Linux v7.3](https://github.com/torvalds/linux/tree/v7.3), 92.404 arquivos coincidem, 871 diferem em conteúdo, 1.431 diferem só no modo e 1.374 existem apenas na referência. A [lista completa](delta-7.3.tsv) inclui mudanças do Linux entre a base e a versão final. Contar todos esses caminhos como patches próprios inflaria a contribuição.
- **Integração do sistema.** O [patch de distribuição da 0.4.5](https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/Seven-Aura-0.4.5.patch) altera arquivos sob `seven/`, incluindo opções de compilação, testes e componentes de usuário. SHA-256 `bd4918c524c9f2dd9b5db021c56b3bc55b0336f646b70cf0c66d4269560575cf`.

## Como conferir

O SHA-256 do kernel extraído da ISO e o do kernel na árvore de montagem foram `4c72ee55e81d79007962dc852a6c05eed0170860c60576abbc559aaaa0dddca1`. A cópia em `/boot/config-7.3.0-rc5-seven` da árvore e a configuração salva na preparação coincidiram em `f93b9a37546457038f3730dbbed6337e803ee25ea7e7f826ce2b857ec7f17af0`. Como `IKCONFIG` está desligada, a configuração foi identificada pelos artefatos da montagem. Este levantamento não produziu uma recompilação idêntica byte a byte.

Para repetir, trabalhe em uma pasta nova. Use um clone do Seven que contenha a revisão fe04e2f e, para a análise histórica, a importação inicial. Para comparar com a versão estável, extraia o [arquivo oficial](https://cdn.kernel.org/pub/linux/kernel/v7.x/linux-7.3.tar.xz) e confira seu [manifesto](https://cdn.kernel.org/pub/linux/kernel/v7.x/sha256sums.asc). Use GCC 14.2.0, binutils, Make, Bison, Flex e pahole 1.30. O compilador e as ferramentas disponíveis podem mudar os símbolos gerados.

```bash
echo '87363c24f10e06321eb362765521094e94471f6bff8bce2d6b3e40f39f004953  linux-7.3.tar.xz' | sha256sum -c -
tar xf linux-7.3.tar.xz
python3 "$RELATORIO/kernel/auditar.py" "$SEVEN" linux-7.3
make -C linux-7.3 O="$PWD/saida" ARCH=x86_64 x86_64_defconfig
python3 linux-7.3/scripts/diffconfig saida/.config "$RELATORIO/kernel/config-seven" > opcoes.diff
```

Defina `RELATORIO` como o diretório absoluto do comparativo e `SEVEN` como o clone do Seven. O script recalcula o identificador da árvore completa do Linux, incluindo permissões e links, e exige o valor `30fd2ef82912c26cf3a58ad0ba6afc375fa851ac` da versão 7.3. Em `opcoes.diff`, `+` indica símbolo que só aparece na configuração de destino, inclusive dependências desligadas. A seta indica mudança de valor. Há também o [padrão recomposto na árvore de preparação do Seven](config-base-seven).

Para conferir a origem com clones completos, execute `python3 "$RELATORIO/kernel/origem.py" "$SEVEN" "$LINUX"`, com `LINUX` apontando para o clone de torvalds/linux que contenha ce1e022. A coleta original conferiu os identificadores das árvores pela API pública e via `git ls-tree`. O script reproduz a comparação diretamente nos dois clones.
