# Provas ELF64 para x86-64

As quatro amostras usam a ABI Linux x86-64. Três são escritas em
assembly e uma em C sem biblioteca de execução.

| Arquivo | Montagem | Texto exibido | Retorno |
| --- | --- | --- | ---: |
| `prova.elf` | [prova.s](prova.s) com [prova.ld](prova.ld) | Seven Genesis | 42 |
| `saida.elf` | Mesmas fontes com `SAIDA=1` | Ola do ELF | 42 |
| `normal.elf` | [normal.s](normal.s) com o GNU ld sem script próprio | Outro ELF | 7 |
| `console.elf` | [console.c](console.c) compilado pelo GCC | Genesis em C | 73 |

A [prova em C](../../docs/elf.md) soma 60 ao valor de retorno de `write`.
Todas as amostras escrevem uma quebra de linha final que a interface omite.

## Execução na VM

O [catálogo](../../src/apps.rs) passa os bytes ao [carregador ELF](../../src/elf_loader.rs).
A CPU virtual executa o programa em modo usuário (CPL3), com pilha própria.
O [guia de processos](../../docs/processos.md) descreve a entrada em CPL3
e os limites de execução.

- O [perfil de carga](../../docs/elf-carga.md) aceita ELF64 little-endian
  para x86-64, estático `ET_EXEC` ou PIE estático `ET_DYN` com `DF_1_PIE`.
  As amostras desta pasta são `ET_EXEC`. Os segmentos `PT_LOAD` definem
  o mapeamento de até 16 segmentos e 768 páginas de 4 KiB. O ponto de
  entrada deve estar nos bytes de código do arquivo.
- O [mapeador](../../src/address.rs) zera a BSS, reserva uma pilha de
  256 KiB e separa código executável de dados graváveis. O perfil admite
  TLS estático para uma thread e proteção GNU RELRO. Pilha executável,
  compartilhamento de páginas entre segmentos, intérprete externo e
  dependências de bibliotecas compartilhadas são recusados.
- A [ABI de usuário](../../docs/elf.md) prepara argumentos, ambiente e
  vetor auxiliar. As escritas `write` e `writev` em 1 ou 2 processam até
  4.096 bytes por chamada. O painel mostra até 48 caracteres da primeira
  linha. O encerramento usa os oito bits baixos do status. A ABI inclui
  também serviços limitados de memória, identificação e relógios. Chamadas
  desconhecidas retornam `-ENOSYS`.

## Verificações em QEMU

| Roteiro | Cobertura |
| --- | --- |
| [check.py](../../tools/check.py) | `saida.elf` na ISO padrão, por terminal e duplo clique |
| [file_checks.py](../../tools/file_checks.py) | `normal.elf`, `prova.elf` e um arquivo truncado em discos FAT16 temporários |
| [compat_checks.py](../../tools/compat_checks.py) | `console.elf` em BIOS e UEFI com uma ISO temporária |
| [process_checks.py](../../tools/process_checks.py) | [Outro programa em C](../processos/linux.c) calcula 55, confere CPL3 e informa seu PID. Três amostras exercitam falhas. |
| [musl_checks.py](../../tools/musl_checks.py) | [BusyBox externo](../../docs/busybox.md) com musl estática em disco FAT16, por nome e por argumentos. |

Os comandos e os destinos das evidências estão no [guia das provas](../../docs/novos-perfis.md).
O ensaio do BusyBox tem preparo próprio, documentado no guia desse aplicativo.
A cobertura se restringe às funções exercitadas e exclui acesso geral a
arquivos e rede.

## Reprodução e testes no host

Na raiz do projeto, use GNU Binutils 2.44 com `-z nosectionheader` para
recriar as três provas em assembly. A prova em C usa GCC 14.2. Os
executáveis já estão incluídos para inspeção e testes.

```sh
sh tests/linux/build.sh
sh tests/linux/build-c.sh
readelf -lSh tests/linux/normal.elf
sha256sum tests/linux/*.elf
cargo test --locked --offline elf_loader::tests
cargo test --locked --offline address::tests
cargo test --locked --offline services::tests
cargo test --locked --offline linux_abi::tests
cargo test --locked --offline linux::tests
```

Os testes do carregador verificam todos os prefixos truncados das quatro
amostras, limites dos segmentos, BSS e permissões. Os testes de memória
e dos serviços usam dados de laboratório no host. Os testes da ABI cobrem
a pilha inicial, os buffers de saída, os descritores, a proteção de memória,
a base de FS e a máscara de sinais.

O último comando exercita o [interpretador legado](../../src/linux.rs).
O [módulo](../../src/main.rs) só entra na compilação com `#[cfg(test)]`.
Ele simula até 32 instruções em linha reta, uma escrita opcional de até
64 bytes no descritor 1 e uma saída. Esses limites pertencem à simulação.
A execução em CPL3 é verificada separadamente no QEMU.

SHA-256 da compilação testada

```text
631c8d292824ded170be0dd5d071ef4072c57cd12c16f8253413ac349acc631b  console.elf
5379bbee0d4ec7076da2726ec3c05efe442cd3f80fe0ac3d2dd2ade93b775e45  normal.elf
55803bf9433087200a23bb144854e260cbb57a7b345ba92d39b655fefa95f0c0  prova.elf
458854186501810a61a024bbd94d9ecbc02b4fa4801e0df544c588c2f561e96d  saida.elf
```
