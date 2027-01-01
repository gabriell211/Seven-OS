# Carga de executáveis Win64 no Genesis

O [leitor de PE32+](../src/pe_loader.rs) converte o arquivo em um
[plano de memória](../src/image.rs) para um processo de usuário. O plano
descreve o ponto de entrada, os bytes a copiar, a região a zerar, as
permissões e os endereços a preencher na tabela de importações. A leitura
é feita sem `unsafe`, sem alocar páginas e sem executar instruções do arquivo.

O mapeador do kernel é responsável por criar as páginas de usuário, aplicar
as correções e garantir as permissões finais antes de transferir o controle.
Os testes de leitura validam o plano. A execução e o isolamento exigem
testes separados na VM.

## Formato aceito

- Executável PE32+ AMD64, subsistema gráfico ou console, com cabeçalho
  opcional de 240 bytes e 16 diretórios. O endereço preferido
  (`ImageBase`) precisa estar alinhado a 64 KiB. O Genesis usa esse
  endereço mesmo quando o vinculador informa `DYNAMIC_BASE`. Esta carga
  não faz realocação nem randomização da base.
- Os cabeçalhos ocupam um segmento somente leitura. Até 15 seções podem
  seguir em ordem de endereço, com páginas de 4 KiB e alinhamento de
  arquivo entre 512 e 4.096 bytes, em potência de dois. Os dados de arquivo
  são contíguos e não há conteúdo adicional depois da última seção.
- O plano permite até 256 páginas de imagem. A faixa de endereços começa
  em `0x10000` e termina antes de `0x4_0000_0000`. O ponto de entrada
  precisa estar nos bytes de código fornecidos pelo arquivo.

| Conteúdo | Permissão final | Origem |
| --- | --- | --- |
| Cabeçalhos e constantes | Leitura | Arquivo |
| Código | Leitura e execução | Arquivo |
| Dados alteráveis | Leitura e escrita | Arquivo e eventual cauda de zeros |
| BSS | Leitura e escrita | Zeros |

O leitor considera o tamanho virtual de cada seção. Descarta o preenchimento
de alinhamento do arquivo e identifica a cauda que precisa ficar zerada.
As páginas não podem ser compartilhadas por seções diferentes. A política
W^X impede que uma página executável também permita escrita.

O perfil de aplicativos recusa o subsistema Native mesmo quando o arquivo
recebe a extensão `.exe`. O [perfil de drivers](../drivers/windows/README.md)
tem entrada própria e uma lista de funções separada. Só aceita as amostras
incluídas na compilação do Genesis.

## Importações dos aplicativos

O executável pode não ter importações. Quando existem, o leitor exige os
diretórios de importação e de endereços de importação (IAT). A tabela de
nomes deve estar separada da IAT e conter os mesmos endereços relativos
(RVA) antes das correções. O leitor verifica os descritores, os terminadores
nulos e o alinhamento de oito bytes das posições da IAT. Esses dados precisam
caber em bytes inicializados de seções sem execução. A IAT deve ser contígua,
seguir a ordem dos descritores e não sobrepor os metadados.

| Biblioteca | Nome importado | Serviço no plano |
| --- | --- | --- |
| `KERNEL32.dll` | `ExitProcess` | `Api::Exit` |
| `KERNEL32.dll` | `OutputDebugStringA` | `Api::Debug` |
| `KERNEL32.dll` | `OutputDebugStringW` | `Api::DebugW` |
| `KERNEL32.dll` | `GetStdHandle` | `Api::Handle` |
| `KERNEL32.dll` | `WriteFile` | `Api::Write` |
| `KERNEL32.dll` | `WriteConsoleA` | `Api::ConsoleA` |
| `KERNEL32.dll` | `WriteConsoleW` | `Api::ConsoleW` |
| `KERNEL32.dll` | `GetLastError` | `Api::GetError` |
| `KERNEL32.dll` | `SetLastError` | `Api::SetError` |
| `KERNEL32.dll` | `GetCurrentProcessId` | `Api::Pid` |
| `USER32.dll` | `MessageBoxA` | `Api::Message` |
| `USER32.dll` | `MessageBoxW` | `Api::MessageW` |
| `KERNEL32.dll` | `GetProcessHeap`, `HeapAlloc`, `HeapFree`, `HeapSize`, `HeapReAlloc` | [Heap do processo](../src/win_heap.rs) |
| `KERNEL32.dll` | `GetCurrentThreadId`, `GetCurrentProcess`, `GetCurrentThread`, `GetProcessId`, `GetThreadId` | [Identificadores locais](../src/win_abi.rs) |
| `KERNEL32.dll` | `GetEnvironmentVariableA/W`, `SetEnvironmentVariableA/W`, `ExpandEnvironmentStringsA/W` | [Variáveis privadas do processo](windows.md#variáveis-de-ambiente) |
| `KERNEL32.dll` | `GetCommandLineA`, `GetCommandLineW` | [Argumentos do processo](windows.md#ambiente-do-processo) |
| `KERNEL32.dll` | `GetModuleHandleA`, `GetModuleHandleW`, `GetModuleFileNameA`, `GetModuleFileNameW` | [Executável principal](windows.md#ambiente-do-processo) |
| `KERNEL32.dll` | `GetTickCount`, `GetTickCount64`, `GetSystemTimeAsFileTime`, `QueryPerformanceCounter`, `QueryPerformanceFrequency` | [Relógios](../src/win_abi.rs) |

A [tabela de contratos](../src/win_abi.rs) também reconhece oito conjuntos de API
com o padrão `api-ms-win-core-<grupo>-l1-1-0.dll`. Os grupos são
`processthreads`, `heap`, `profile`, `sysinfo`, `errorhandling`, `debug`, `processenvironment` e `libraryloader`.
O vínculo é restrito aos nomes registrados para cada grupo. Os testes com a VM
usam os contratos de processos e de desempenho em conjunto com KERNEL32.
A presença de um contrato não fornece os demais símbolos da biblioteca.

Os [serviços Win64](windows.md) implementam um subconjunto de cada
função. Os nomes `KERNEL32.dll` e `USER32.dll` identificam as importações.
O Genesis escreve endereços de rotinas de usuário na IAT e valida os
argumentos no kernel a cada chamada.

O plano admite dez descritores de biblioteca distintos e até 32 correções. Os nomes de bibliotecas aceitam variação
de maiúsculas e minúsculas. Os nomes das funções precisam ser exatos.
O Genesis não busca DLLs no disco. Importações por ordinal, vinculadas
antecipadamente ou adiadas são recusadas. Diretórios adicionais, como
TLS, exceções, recursos, certificados, realocações e CLR, também estão
fora do perfil. Esses limites excluem muitos aplicativos comuns.

## Conferência local

Na raiz do Genesis, com a cadeia de ferramentas Rust do projeto disponível,
execute os testes no host.

```sh
cargo test --locked --offline pe_loader::tests
cargo test --locked --offline image::tests
cargo test --locked --offline services::tests
```

As provas em [tests/windows](../tests/windows/) cobrem um programa sem
importações e vários com importações, incluindo as provas de ambiente. Os testes verificam endereços e
permissões, rejeitam cada prefixo truncado das quatro provas originais
e alteram cópias em memória
para testar outros símbolos, dados com escrita e BSS. Também verificam
a recusa de seções sobrepostas, permissões incompatíveis, entradas fora
do código e tabelas de importação inconsistentes.
