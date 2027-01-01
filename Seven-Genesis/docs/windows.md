# Aplicativos Win64 no Genesis

A prova [janela.exe](../tests/windows/janela.exe) contém código x86-64
para o subsistema gráfico Windows. Ao abri-la por duplo clique no
Seven OS Genesis, deve aparecer **Janela Win64** com a mensagem
**Ola do Win64**. O programa fica suspenso até a confirmação.
Só então a interface mostra o retorno **1**.

## O que está no kernel

A entrada de um EXE usa a [convenção de chamadas x64](../src/process.rs). O código de máquina do programa executa diretamente na CPU virtual com privilégio de usuário. O [mapeador](../src/address.rs) liga os símbolos importados a rotinas curtas do próprio Genesis. Elas salvam RCX em R10 antes de `SYSCALL`. O kernel recebe os demais argumentos em RDX, R8 e R9, ou na pilha do processo após os 32 bytes reservados pela ABI. O retorno passa por RAX. Os executáveis de teste não abrem outro programa para realizar essa tradução.

O perfil de aplicativo oferece 39 nomes de função, com as restrições descritas aqui e na [tabela de importações](pe-carga.md). O perfil separado [Windows Native](drivers.md) permite outras quatro chamadas para dois diagnósticos próprios. O Genesis não implementa os números de chamadas de sistema do Windows NT. Binários que ignoram a tabela de importação e tentam usar serviços NT diretamente não têm esse suporte.

### Ambiente do processo

O [mapeador do ambiente](../src/win_env.rs) cria uma estrutura de thread (TEB), uma de processo (PEB) e parâmetros em páginas privadas, todas sem permissão de execução. A entrada em modo usuário instala a base de GS da tarefa e a saída restaura a base anterior. O perfil cobre apenas os campos descritos a seguir.

| Campo | O que o aplicativo recebe |
| --- | --- |
| GS + 0x08 e 0x10 | Limites superior e inferior da pilha |
| GS + 0x30, 0x40 e 0x48 | Endereço do TEB, identificadores de processo e thread |
| GS + 0x60 e 0x68 | Ponteiro para o PEB e último erro da thread |
| PEB + 0x10, 0x20 e 0x30 | Base do EXE, parâmetros e identificador de heap |

O TEB e a linha de comando são graváveis. O kernel consulta o último erro no endereço fixo do TEB. O PEB e os descritores de parâmetros são somente leitura. As funções de módulo consultam apenas o executável principal, por nome ou caminho virtual. Por exemplo, `C:\AMBIENTE.EXE` identifica um EXE do catálogo sem conceder acesso a arquivos. Os nomes ignoram diferenças de caixa em ASCII. A variante W usa UTF-16 e a variante A cobre caracteres latinos de um byte. A lista de DLLs e a leitura do registro continuam ausentes.

### Variáveis de ambiente

Cada processo recebe uma página privada de 4 KiB, gravável e sem permissão de execução. O bloco UTF-16 apontado por `ProcessParameters.Environment` começa com `PROCESSOR_ARCHITECTURE=AMD64` e `SystemDrive=C:`. Nenhuma variável do hospedeiro é importada. A unidade é virtual.

As variantes A e W de `GetEnvironmentVariable`, `SetEnvironmentVariable` e `ExpandEnvironmentStrings` consultam o mesmo bloco. Os nomes ignoram diferenças de caixa ASCII. As funções A usam o subconjunto latino de um byte e as W usam UTF-16 válido. Há espaço para até 64 entradas, incluindo as iniciais, dentro da página. A expansão preserva referências desconhecidas e não reinterpreta o valor inserido. Entradas e saídas ficam limitadas a 2.047 unidades. Ponteiros inválidos, registros duplicados e blocos sem terminador são recusados.

A prova em C consulta o bloco pelo PEB, cria uma variável, confere o tamanho com destino curto, expande um valor com acentos, exclui a variável e confere o erro 203. Os testes do núcleo também verificam a troca de processo e recusam gravações na página protegida do PEB.

O [teste por duplo clique](../tools/win_env_checks.py) lê GS diretamente, valida o cabeçalho do processo, compara os identificadores e testa uma saída curta com sentinela. A [prova pelo terminal](../tools/win_args_checks.py) compara as variantes A e W e confirma o reinício do último erro. Ambas executam código em C no nível de privilégio 3 da CPU virtual.

### Memória em C e C++

Cada aplicativo tem um [heap](../src/win_heap.rs) de 64 KiB, sem execução de código e com alinhamento de 16 bytes. A tabela de blocos pertence ao kernel. A alocação com `HEAP_ZERO_MEMORY` zera os bytes pedidos. A realocação preserva o prefixo existente, aceita `HEAP_REALLOC_IN_PLACE_ONLY` e conserva o bloco antigo quando o pedido falha. A memória é limpa ao trocar de processo. O [EXE em C++](../tests/windows/heap.cpp) confere o tamanho, o conteúdo e os alinhamentos antes de escrever o resultado e liberar os blocos. Ele foi compilado sem bibliotecas de execução externas, RTTI ou exceções. Não há implementação geral do Visual C++ Redistributable.

### Identidade e tempo

O modelo atual tem uma thread por tarefa. As consultas aceitam os pseudoidentificadores do processo e da thread atual. A consulta de outro identificador retorna zero com erro 6. O PIT atualiza o contador a cada 4 ms e a frequência informada é de 1.000 unidades por segundo. O calendário vem do RTC em UTC, com resolução de um segundo e conversão para a época de 1601 do FILETIME. O [EXE de relógio](../tests/windows/abi/README.md) solicita funções de três bibliotecas, confere os resultados e devolve 42.

### Repetir o ensaio completo de Win64

Use o [ambiente de compilação do Genesis](metodo.md), com G++ e rust-lld disponíveis, e uma pasta de saída nova fora de `/dev`.

```sh
make windows GENESIS_OUT=out/verificar-windows
(cd out/verificar-windows && sha256sum --quiet -c windows.sha256)
```

O [consolidador](../tools/win_report.py) verifica a identidade da ISO ou do kernel das imagens temporárias e cada registro de inicialização. Os grupos básicos, os aplicativos, os drivers, as recusas, a instalação, o reinício e a recuperação de falhas usam máquinas descartáveis sem rede. Esses ensaios não cobrem as aplicações comerciais, drivers físicos, DirectX, instaladores, .NET, software x86 de 32 bits ou suporte universal.

## Caminho da chamada na VM

1. O [catálogo](../src/apps.rs) inicia o modo interativo. O
   [carregador PE32+](../src/pe_loader.rs) valida o arquivo e localiza
   as duas posições da tabela de endereços de importação (IAT).
2. O [mapeador](../src/address.rs) prepara uma pilha e uma página de
   rotinas de usuário. Preenche a IAT com os endereços dessas rotinas.
   A [CPU virtual entra em modo usuário](../src/privilege.rs), no nível
   de privilégio 3 (CPL3).
3. O código de [janela.s](../tests/windows/janela.s) reserva 40 bytes
   na pilha e chama `MessageBoxA(NULL, "Ola do Win64", "Janela Win64", MB_OK)`.
   Os quatro argumentos seguem em RCX, RDX, R8 e R9. A rotina da IAT
   solicita o serviço ao kernel por `syscall`.
4. O [serviço](../src/services.rs) lê os textos na memória do processo.
   O [gerenciador](../src/process.rs) preserva os registradores e os
   mapeamentos enquanto a [interface](../src/desktop.rs) exibe o diálogo.
5. Ao confirmar, a interface chama `Board::answer`. O kernel coloca
   `IDOK` (1) em RAX e retoma o mesmo processo. Após o retorno da rotina,
   o código de `janela.exe` copia EAX para ECX e chama `ExitProcess`.

O comando `run exe` do Terminal usa o modo sem interação. Nesse caminho
o serviço responde 1 imediatamente. Para comprovar a suspensão, abra a
amostra pelo duplo clique.

## Conferência no QEMU

Na raiz do projeto, com o ambiente de compilação e QEMU configurados,
execute o [roteiro dos três perfis](../tools/compat_checks.py).

```sh
GENESIS_OUT=out/ensaio-win64 python3 -B tools/compat_checks.py
grep -E 'USUARIO exe|PROCESSO (suspenso|resposta=1 |saida=1 )|DIALOGO |DUPLO exe' \
  out/ensaio-win64/perfis/*-mouse.log
```

O roteiro inicia as VMs em BIOS e UEFI. Após o duplo clique, exige
`PROCESSO suspenso pid=` e a mensagem do diálogo. Na captura
`*-dialogo.png` ainda não deve haver retorno de execução na serial.
O roteiro envia Enter, exige `PROCESSO resposta=1 pid=` antes de
`PROCESSO saida=1 pid=` e confere
`DUPLO exe retorno=1 texto=Ola do Win64`. A captura `*-exe.png` registra
o painel final. Confira o mesmo PID nas etapas de suspensão e retomada.

## Diálogo e console em português

O [segundo roteiro](../tools/win_checks.py) recompila duas aplicações
em C e compara os bytes com os arquivos de referência. Ele usa um disco
FAT16 temporário e abre ambas por duplo clique em BIOS e UEFI. Verifica a
serial, os identificadores dos processos e os pixels das letras no painel,
incluindo os acentos.

* [dialogo.exe](../tests/windows/dialogo.c) pede `MessageBoxW` com o título
  **Diálogo Win64** e a mensagem **Olá, ação no Seven!**. O programa
  devolve 1 após a confirmação.
* [console.exe](../tests/windows/console.c) grava e lê o código
  `0xC42308AF` com `SetLastError` e `GetLastError`. Depois obtém a saída
  padrão e escreve **São Paulo, Brasil** com `WriteConsoleW`. O retorno
  esperado é 17, a quantidade de unidades UTF-16 informada ao programa.

```sh
export GENESIS_OUT=out/ensaio-win64
make iso
python3 -B tools/win_checks.py
(cd "$GENESIS_OUT/win64" && sha256sum -c SHA256SUMS)
```

## Limites e testes no host

O serviço admite um diálogo por processo, sem janela proprietária e com
o tipo `MB_OK`. O título pode ser nulo, caso em que a interface usa
**Mensagem**. Cada texto de diálogo ou depuração deve terminar em zero
nas primeiras 96 unidades. Nas versões A, cada unidade é um byte.
Nas versões W, cada unidade é uma palavra UTF-16LE. O painel mostra até
48 caracteres por campo e interrompe a leitura visual em CR ou LF.
Mostra ASCII e caracteres de U+00A0 a U+00FF. Nos demais casos, inclusive
pares substitutos inválidos, usa `?`. As versões A não trocam a página
de código. A depuração exibe a mensagem no painel do próprio programa.
O conteúdo vem do programa e não autentica nenhuma ação.

A escrita aceita saída e erro padrão e até 4.096 bytes por vez.
`WriteConsoleW` mede a entrada e a quantidade gravada em unidades UTF-16,
inclusive quando o texto excede o espaço visível. `WriteConsoleA` e
`WriteFile` contam bytes. A escrita por `WriteFile` continua com exibição
ASCII. O quinto argumento precisa ser zero. O ponteiro para a contagem é
opcional nas chamadas de console. O Genesis verifica os endereços antes
de publicar a linha. Uma falha devolve zero e registra o código 6 para
identificador inválido, 87 para parâmetros inválidos ou 998 para acesso
negado à memória. O último erro pertence ao único contexto de execução
do processo e começa em zero.

A [carga PE32+](pe-carga.md) resolve 33 serviços de aplicativos definidos pelo
Genesis. Janelas arbitrárias, outros botões, DLLs externas e o ciclo
de mensagens geral da API Win32 ficam fora dessa prova.

Os [testes de Windows](../tests/windows/README.md) também preservam o
[interpretador legado](../src/windows.rs), habilitado apenas por
`#[cfg(test)]`. No host, `windows::dialog` simula a sequência inteira
até o encerramento, inclusive a resposta `IDOK`. A simulação limita
a execução a 16 instruções e os textos a 64 bytes ASCII. A validação
da troca de privilégio e da retomada pertence aos [testes em VM](processos.md).

```sh
objdump -p -d tests/windows/janela.exe
cargo test --locked --offline pe_loader::tests
cargo test --locked --offline services::tests
cargo test --locked --offline windows::tests
```

Na amostra incluída, os endereços relativos à base (RVA) na IAT são
`0x2088` para `MessageBoxA` e `0x2078` para `ExitProcess`.

Documentação da Microsoft sobre [MessageBoxW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-messageboxw), [WriteConsole](https://learn.microsoft.com/windows/console/writeconsole) e [GetLastError](https://learn.microsoft.com/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror).

Referências da Microsoft sobre [MessageBoxA](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-messageboxa), [ExitProcess](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-exitprocess), a [convenção x64](https://learn.microsoft.com/cpp/build/x64-calling-convention) e o [formato PE](https://learn.microsoft.com/windows/win32/debug/pe-format).
