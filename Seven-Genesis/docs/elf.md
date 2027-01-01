# Programas ELF64 no Seven OS Genesis

O [carregador](elf-carga.md) aceita um subconjunto de ELF64 x86-64
com ligação estática. Os programas `ET_EXEC` usam os endereços do arquivo.
Os PIE estáticos `ET_DYN` usam uma base fixa de `0x400000` e aplicam as
próprias realocações. A [ABI Linux implementada no Genesis](../src/linux_abi.rs)
prepara a entrada do programa e atende as chamadas de sistema dentro da
VM, sem encaminhá-las ao computador que hospeda a VM.

## Entrada do programa

O [catálogo](../src/apps.rs) escolhe o arquivo da página atual ao receber
um duplo clique ou o comando `run elf`. A [pilha de usuário](../src/address.rs)
tem 256 KiB. O ponteiro inicial RSP está alinhado a 16 bytes e aponta
para `argc`, seguido de `argv`, `envp` e do vetor auxiliar. Cada lista de
ponteiros termina em zero.

- Para formar `argv[0]`, a ABI converte as letras ASCII do nome em
  minúsculas e remove o sufixo `.elf` se houver texto antes dele.
  O duplo clique em `DATE.ELF` fornece `date` como único argumento.
- A ABI aceita um nome de 1 a 96 bytes e até 256 bytes para a sequência
  de argumentos adicionais, sem bytes nulos. Ela separa até 15 argumentos
  adicionais pelos espaços em branco ASCII. O [Terminal](terminal.md)
  limita a linha inteira a 48 caracteres. Com `BUSYBOX.ELF` selecionado,
  `run elf expr 7 * 6` fornece `busybox`, `expr`, `7`, `*` e `6`.
- O ambiente contém apenas `TZ=UTC0` e `LANG=C`. O vetor auxiliar informa
  a página de 4 KiB, endereço de entrada, base de intérprete zero,
  nome original em `AT_EXECFN` separado de `argv[0]`,
  identificadores de usuário e grupo 1000, `AT_CLKTCK=100` e `AT_SECURE=0`.
  Termina com `AT_NULL`. Os campos `AT_PHDR`, `AT_PHENT` e `AT_PHNUM`
  aparecem quando a tabela de cabeçalhos está mapeada. O kernel só inclui
  `AT_RANDOM` quando consegue obter 16 bytes aleatórios.

## Chamadas de sistema

O [despacho](../src/process.rs) lê o número da chamada em RAX e os
argumentos em RDI, RSI, RDX, R10, R8 e R9. O resultado volta em RAX.
Os erros usam valores negativos. Uma chamada desconhecida resulta em
`-ENOSYS`. Os números abaixo seguem a convenção Linux x86-64.

| Número | Chamada | Comportamento e limites |
| --- | --- | --- |
| 0 | `read` | A entrada 0 indica fim de arquivo. Outros descritores retornam `-EBADF`. |
| 1, 20 | `write`, `writev` | Saídas 1 e 2, com até 4.096 bytes por chamada. A escrita vetorial aceita até 64 entradas. |
| 9 | `mmap` | Memória privada anônima de leitura e escrita, endereço escolhido pelo kernel, até 1 MiB por processo. A única substituição fixa é uma página de guarda sem acesso na base de `brk`. |
| 10 | `mprotect` | Protege a faixa RELRO inteira contra escrita. Aceita repetir a mesma proteção na faixa exata. |
| 11 | `munmap` | Remove uma região anônima completa e zera suas páginas. O alocador reutiliza o primeiro intervalo livre suficiente, inclusive entre blocos ativos. |
| 12 | `brk` | Área independente de até 512 KiB. Pedidos fora da faixa retornam o limite corrente. |
| 14 | `rt_sigprocmask` | Consulta e altera uma máscara de oito bytes por processo. Exclui `SIGKILL` e `SIGSTOP`. Sem entrega de sinais. |
| 16, 72 | `ioctl`, `fcntl` | Em 0, 1 e 2, `ioctl` retorna `-ENOTTY` e `fcntl` permite apenas `F_GETFD` e `F_GETFL`. |
| 39, 186 | `getpid`, `gettid` | Devolvem o mesmo identificador para a única thread. |
| 60, 231 | `exit`, `exit_group` | Encerram o processo usando os oito bits baixos do código. |
| 63, 79 | `uname`, `getcwd` | Sistema `Seven Genesis`, máquina `x86_64` e diretório fixo `/`. |
| 96, 228 | `gettimeofday`, `clock_gettime` | Hora civil pelo RTC com resolução de um segundo. Para `clock_gettime`, os relógios 0 e 5 usam o RTC, e 1, 6 e 7 usam o tempo do temporizador do Genesis. |
| 102, 104, 107, 108 | `getuid`, `getgid`, `geteuid`, `getegid` | Retornam 1000. |
| 105, 106 | `setuid`, `setgid` | Aceitam apenas manter a identidade 1000. |
| 158 | `arch_prctl` | `ARCH_SET_FS` aceita zero ou endereço legível do processo. `ARCH_GET_FS` escreve a base de FS no buffer indicado. |
| 218 | `set_tid_address` | Valida endereço nulo ou quatro bytes legíveis e devolve o PID. Sem notificação de saída para outras threads. |

O painel reúne as duas saídas na primeira linha até uma quebra ou 48
caracteres. O serviço lê UTF-8, mostra os caracteres imprimíveis de Latin-1,
converte tabulação em espaço e substitui caracteres fora do repertório por
`?`. A contagem devolvida ao programa mede bytes aceitos, mesmo depois
de esgotado o espaço de exibição.

A biblioteca estática pode inicializar TLS para a thread inicial e definir
a base de FS. Em `ET_EXEC`, o mapeador aplica RELRO antes da entrada.
Em PIE, as páginas RELRO permanecem graváveis até `ARCH_SET_FS` ou um
pedido válido de `mprotect` para a faixa. Se o programa omitir os dois,
a proteção fica pendente. Consulte os [limites de memória, tempo e
isolamento](processos.md) e a [validação dos segmentos](elf-carga.md).

O [ensaio com o BusyBox](busybox.md) usa binários externos com musl estática.
A ABI ainda não permite carregar bibliotecas compartilhadas, abrir arquivos
ou sockets, criar outras tarefas ou exibir janelas de aplicativos ELF.

## Exemplo em C sem libc

A prova [console.c](../tests/linux/console.c) produz um ELF64 estático
para x86-64, com entrada em `_start`. O programa usa a convenção de
chamadas de sistema do Linux e a instrução `syscall` em assembly
embutido. Ele dispensa a libc e o carregador dinâmico.

### O que acontece na VM

Ao abrir o arquivo, o [catálogo](../src/apps.rs) solicita ao
[carregador ELF](../src/elf_loader.rs) um plano de memória. O
[mapeador](../src/address.rs) copia os segmentos para páginas do processo
e prepara a pilha de usuário. A [troca de privilégio](../src/privilege.rs)
entrega o controle à CPU virtual no nível de usuário (CPL3).

1. O programa chama `write(1, mensagem, 13)`. A mensagem contém
   `Genesis em C` e uma quebra de linha.
2. O [serviço de saída](../src/linux_abi.rs) confere o intervalo de memória
   do processo e devolve 13 em RAX. A linha exibida termina antes da quebra.
3. Na amostra compilada com GCC 14.2, a instrução `lea 0x3c(%rax), %rdi`
   soma 60 ao total de bytes escritos. O programa chama `exit(73)`.
4. O [gerenciador de processos](../src/process.rs) libera o contexto da
   tarefa, limpa os mapeamentos de usuário e devolve o resultado à interface.

O registro da interação deve conter `USUARIO elf cpl=3 pid=`,
`PROCESSO saida=73 pid=` e `DUPLO elf retorno=73 texto=Genesis em C`.
O identificador do processo varia conforme a ordem de execução.

### Reprodução

As [amostras ELF](../tests/linux/README.md) estão incluídas no projeto.
Para recompilar a prova em C e inspecionar o executável na máquina de
desenvolvimento, use GCC 14.2.0 e GNU Binutils 2.44 na raiz do repositório.

```sh
sh tests/linux/build-c.sh
readelf -lhW tests/linux/console.elf
objdump -d tests/linux/console.elf
```

Com as dependências de compilação e QEMU disponíveis,
[compat_checks.py](../tools/compat_checks.py) cria uma ISO temporária
com essa amostra e testa o duplo clique em BIOS e UEFI.

```sh
GENESIS_OUT=out/ensaio-c python3 -B tools/compat_checks.py
grep -E 'USUARIO elf|PROCESSO saida=73|DUPLO elf' out/ensaio-c/perfis/*-mouse.log
```

Consulte os [três perfis da ISO temporária](novos-perfis.md) e as
[provas de processos de usuário](processos.md) para distinguir a
verificação da saída dos testes de permissões e falhas.

## Testes na máquina de desenvolvimento

```sh
cargo test --locked --offline elf_loader::tests
cargo test --locked --offline address::tests
cargo test --locked --offline linux_abi::tests
cargo test --locked --offline services::tests
cargo test --locked --offline linux::tests
```

Os testes de carga, memória e serviços verificam segmentos, permissões,
pilha inicial e chamadas em memória. O último comando usa o
[interpretador legado](../src/linux.rs), compilado apenas sob
`#[cfg(test)]`. Ele simula até 32 instruções em linha reta. Um teste
encurta a escrita para sete bytes e espera `Genesis` e retorno 67.
Outra variação subtrai 2 e espera retorno 5. Os deslocamentos usados
nessas alterações dependem da versão indicada do GCC.

Na VM, a CPU executa as instruções do programa. Os limites vêm do formato
estático aceito, dos serviços disponíveis e do orçamento de execução.
Um resultado correto nessa prova não garante compatibilidade com programas
que dependem de bibliotecas, arquivos, rede ou outras chamadas de sistema.
