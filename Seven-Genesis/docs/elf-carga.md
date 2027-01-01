# Carregamento de ELF no Seven Genesis

O [analisador ELF](../src/elf_loader.rs) lê um arquivo completo e devolve um [plano de carga](../src/image.rs) para uma imagem de usuário. O plano contém referências aos bytes originais. A validação acontece antes de alocar páginas ou executar instruções do programa.

## Formatos e limites

Aceitamos ELF64 little-endian para x86-64, versão 1, ABI System V ou GNU. Há dois perfis de executáveis estáticos.

| Perfil | Endereço de carga | Proteção dos dados RELRO |
| --- | --- | --- |
| `ET_EXEC` | Endereços virtuais do arquivo | Antes da entrada no programa |
| `ET_DYN` com `DF_1_PIE` | Soma de `0x400000` aos endereços virtuais | Após a autorrealocação no perfil da musl |

A base do PIE é fixa. Essa escolha permite reproduzir o mapeamento, sem aleatorização de endereços. Os dois perfis recusam intérprete externo, dependências de bibliotecas compartilhadas e pilha executável.

- A tabela de segmentos admite até 64 cabeçalhos. A tabela de seções é opcional e admite até 4.096 entradas, sem numeração estendida.
- Somente os segmentos `PT_LOAD` definem o conteúdo e as permissões das páginas. A imagem pode ocupar até 16 desses segmentos e 768 páginas de 4 KiB no intervalo de `0x10000` a `0x4_0000_0000`, com o limite superior excluído.
- Os segmentos carregáveis devem estar em ordem de endereço virtual crescente. Cada página pertence a um único segmento, com permissões de leitura, leitura e escrita ou leitura e execução. A entrada precisa estar nos bytes de arquivo de um segmento executável.
- O endereço físico declarado deve ser zero ou igual ao virtual. O deslocamento no arquivo e o endereço virtual precisam ter o mesmo resto na divisão pelo alinhamento declarado e, para `PT_LOAD`, pelo tamanho de página. O alinhamento pode ser zero, um ou potência de dois.
- O [mapeador](../src/address.rs) zera as páginas e copia os primeiros `p_filesz` bytes de cada segmento para o endereço indicado. O restante dos `p_memsz` bytes permanece zerado, inclusive em segmentos de BSS puro. O segmento pode começar no meio de uma página.

## Inicialização do processo

Se um `PT_LOAD` contém a tabela inteira de cabeçalhos de programa no arquivo, `Plan.phdr` registra o endereço virtual dessa tabela e a quantidade de entradas. A [ABI de inicialização](../src/linux_abi.rs) entrega esses valores em `AT_PHDR` e `AT_PHNUM`, com `AT_PHENT` de 56 bytes. Um `PT_PHDR` declarado precisa preceder os segmentos carregáveis e coincidir com a tabela mapeada. O mapeamento da tabela é obrigatório para PIE e TLS.

| Cabeçalho | Verificação |
| --- | --- |
| `PT_GNU_STACK` | Um único pedido opcional de pilha com leitura e escrita, sem conteúdo no arquivo, até 256 KiB. |
| `PT_TLS` | Um único modelo estático de até 64 KiB, alinhamento de até 64 KiB e cobertura por um segmento sem execução. As seções `SHF_TLS` de dados inicializados e de preenchimento precisam caber na parte correspondente do modelo. |
| `PT_NOTE` | Notas somente de leitura com comprimentos e preenchimento dentro do arquivo. |
| `PT_GNU_PROPERTY` | Nota GNU de propriedades alinhada a oito bytes em segmento somente de leitura. Os tamanhos de cada registro são conferidos. |
| `PT_GNU_EH_FRAME` | Cabeçalho de pelo menos quatro bytes em um segmento sem escrita. |
| `PT_GNU_RELRO` | Faixa em um único segmento de leitura e escrita, com correspondência entre arquivo e memória. |

A biblioteca do programa inicializa o armazenamento local da thread a partir do modelo TLS. O perfil atual prevê uma thread. A leitura de notas e cabeçalhos de exceções só valida a estrutura e a cobertura indicadas na tabela. Ela não comprova suporte às extensões de CPU descritas nas notas nem ao tratamento de exceções de uma linguagem.

## PIE estático e RELRO

O perfil PIE exige um `PT_DYNAMIC` de até 1 KiB, mapeado em dados graváveis, sem `DT_NEEDED`. O analisador aceita um conjunto limitado de entradas, exige término nulo, verifica as entradas iniciais nulas de símbolos e nomes e recusa importações e caminhos de busca. Uma tabela de realocação não vazia deve ocupar até 512 KiB em dados somente de leitura.

- Em `DT_RELA`, só se admite `R_X86_64_RELATIVE` com índice de símbolo zero.
- Em `DT_RELR`, um endereço explícito inicializa a sequência. Cada mapa de bits subsequente cobre 63 posições de oito bytes.
- Os alvos devem ter oito bytes alinhados, estar em ordem crescente, caber nos dados graváveis e ficar fora de `PT_DYNAMIC`. Os dois formatos não podem ter tabelas não vazias simultaneamente.

O programa aplica as realocações em modo de usuário. Para RELRO, o plano arredonda o início e o fim exclusivo para baixo, em múltiplos de 4 KiB. A última página parcial permanece gravável. O PIE exige uma faixa de páginas não vazia. O mapeador protege `Plan.relro` de imediato em `ET_EXEC`. Em PIE, `Plan.pie_relro` fica pendente até o pedido de `mprotect` somente de leitura da faixa exata ou até a configuração de FS por `ARCH_SET_FS`, que ocorre depois das realocações no perfil da musl. Se o programa não fizer nenhuma dessas chamadas, a faixa permanece pendente.

## Verificação local

Na raiz do Genesis, com o [ambiente preparado](metodo.md), execute os testes do analisador.

```sh
cargo test --locked --offline elf_loader::tests
```

Os testes cobrem os quatro arquivos de `tests/linux`, imagens sintéticas PIE com os dois formatos de realocação, cada prefixo truncado dessas imagens e arquivos, dados e BSS em várias páginas, tabelas, TLS, RELRO, alinhamentos e permissões. Os testes de análise leem os executáveis como dados.

O [ensaio com o BusyBox do Alpine](busybox.md) detalha a procedência dos binários, a conferência das assinaturas e a execução separada em VMs. Estes são os planos obtidos para os dois arquivos locais verificados. O número de páginas inclui somente os segmentos carregáveis.

| Arquivo | Entrada após carga | Tabela e entradas | Páginas | RELRO, fim exclusivo |
| --- | --- | --- | ---: | --- |
| `busybox` 1.37.0-r24 | `0x41a8b1` | `0x400040`, 9 | 255 | `0x4f9000` até `0x4fc000` |
| `busybox-pie` 1.38.0-r13 | `0x41bc79` | `0x400040`, 10 | 259 | `0x4fd000` até `0x500000` |

A aprovação de um plano comprova que a estrutura da imagem cabe neste perfil de carga. Cada chamada de sistema, função do aplicativo e interface gráfica ainda depende de suporte e de testes de execução.
