# Provas PE32+ para Windows x64

Os sete executáveis desta pasta são programas próprios para Win64.
Quatro foram escritas em assembly, duas em C e uma em C++17. Cinco usam o
subsistema de console do formato PE. As outras duas solicitam uma caixa de diálogo.

| Arquivo | Fonte | Operação | Retorno esperado |
| --- | --- | --- | ---: |
| `normal.exe` | [normal.s](normal.s) | Calcula 23 + 19 − 5 em EAX e usa `ret` | 37 |
| `prova.exe` | [prova.s](prova.s) | Soma 17 e 25 e chama `ExitProcess` | 42 |
| `saida.exe` | [saida.s](saida.s) | Envia `Ola do EXE` por `OutputDebugStringA` e encerra após a soma | 42 |
| `janela.exe` | [janela.s](janela.s) | Solicita `Janela Win64` com a mensagem `Ola do Win64` e usa `IDOK` como saída | 1 |
| `dialogo.exe` | [dialogo.c](dialogo.c) | Chama `MessageBoxW` em UTF-16 com o título **Diálogo Win64**, aguarda a confirmação e devolve `IDOK` | 1 |
| `console.exe` | [console.c](console.c) | Confere `SetLastError` e `GetLastError`, escreve **São Paulo, Brasil** com `WriteConsoleW` e devolve a contagem em unidades UTF-16 | 17 |
| `heap.exe` | [heap.cpp](heap.cpp) | Gerencia dois blocos de memória, amplia um deles e escreve **Memória C++ verificada** diretamente desse bloco | 0 |

A [prova de relógio e identificadores](abi/relogio.c) fica em uma subpasta e tem ensaio separado.

## Execução na VM

O [catálogo](../../src/apps.rs) usa o [carregador PE32+](../../src/pe_loader.rs)
para validar as seções e a tabela de endereços de importação (IAT).
O [mapeador](../../src/address.rs) cria uma pilha de usuário e escreve na
IAT os endereços das rotinas de chamada do Seven OS Genesis. A CPU virtual
executa o código x86-64 em modo usuário (CPL3). Quando o programa retorna
com `ret`, a rotina deixada na pilha transfere EAX para o argumento de
`ExitProcess`.

Na abertura gráfica de `janela.exe`, o [processo](../../src/process.rs)
fica suspenso em `MessageBoxA`. O kernel retoma o contexto após a
confirmação. O executável então copia EAX para ECX e pede o encerramento.
O [guia do diálogo](../../docs/windows.md) detalha as etapas e o caminho
sem interação usado pelo Terminal.

A [carga PE32+](../../docs/pe-carga.md) aceita apenas executáveis de
base fixa dentro do perfil documentado. Os [serviços](../../src/services.rs)
aceitam um subconjunto das funções de KERNEL32 e USER32 com restrições de
argumentos e tamanhos. O carregador de aplicativos recusa DLLs externas,
instaladores MSI e arquivos de driver. Os resultados
dessas provas não demonstram compatibilidade com aplicativos Win32 em geral.

## Verificações em QEMU

| Roteiro | Cobertura |
| --- | --- |
| [check.py](../../tools/check.py) | `saida.exe` na ISO padrão, por terminal e duplo clique |
| [file_checks.py](../../tools/file_checks.py) | `normal.exe`, `prova.exe` e um arquivo truncado em discos FAT16 temporários |
| [compat_checks.py](../../tools/compat_checks.py) | Duplo clique em `janela.exe`, suspensão, confirmação por Enter e retomada em BIOS e UEFI |
| [process_checks.py](../../tools/process_checks.py) | [Programa em C](../processos/windows.c) usa `GetCurrentProcessId`, `GetStdHandle`, `WriteFile` e `ExitProcess`. Confere CPL3 e informa soma 78 e PID. |
| [win_env_checks.py](../../tools/win_env_checks.py) | Abre [ambiente.exe](env/ambiente.c) por duplo clique, lê o TEB e o PEB, compara as funções A e W e exige 16 chamadas e retorno 42. |
| [win_args_checks.py](../../tools/win_args_checks.py) | Compila [args.c](env/args.c) em pasta temporária, abre pelo terminal, verifica acentos ABNT2, aspas, espaços e o último erro em cada novo processo. |
| [win_checks.py](../../tools/win_checks.py) | Um disco FAT16, duas páginas e dois duplos cliques por firmware. Verifica os acentos nos pixels, os PIDs, a espera por Enter e os retornos. |
| [win_heap_checks.py](../../tools/win_heap_checks.py) | Abre `HEAP.EXE` em BIOS e UEFI. Exige 12 chamadas, liberação dos dois blocos e saída UTF-16 conferida nos pixels. |

O ensaio de UTF-16 usa uma VM descartável sem rede por firmware no
chipset i440FX com IDE PIIX3. As duas VMs recebem a mesma ISO de 1024 × 768
e o mesmo disco com gravações temporárias. Não é necessário substituir
as amostras da ISO. Na raiz do repositório, com as ferramentas de
compilação, QEMU, OVMF, mtools e Pillow disponíveis, execute estes passos.

```sh
export GENESIS_OUT=out/ensaio-win64
make iso
python3 -B tools/win_checks.py
(cd "$GENESIS_OUT/win64" && sha256sum -c SHA256SUMS)
```

A primeira página abre `DIALOGO.EXE` após dois cliques. O teste aguarda
**Olá, ação no Seven!**, confirma que o processo continua suspenso e envia
Enter. Depois fecha o painel e pressiona Espaço para passar à página de
`CONSOLE.EXE`. O programa de console só devolve 17 se recuperar o último
erro definido por ele mesmo, escrever com êxito e receber a contagem exata.
Os códigos 1, 2 ou 3 identificam falha nessas etapas. O relatório e as
capturas de cada firmware ficam em `$GENESIS_OUT/win64`.

## Memória dinâmica em C++17

A prova [heap.cpp](heap.cpp) usa a ABI x64 da Microsoft e as importações
da KERNEL32 diretamente. Uma classe com destrutor administra dois blocos.
A amostra não depende de DLLs do Visual C++, biblioteca padrão, exceções
ou RTTI. Um resultado favorável só cobre o caminho exercitado.

1. Obter o heap com `GetProcessHeap`. Reservar um bloco de 32 bytes com
   `HeapAlloc` e `HEAP_ZERO_MEMORY`. Conferir o conteúdo inicial e escrever
   os primeiros 16 caracteres da mensagem.
2. Reservar um segundo bloco de 16 bytes e gravar uma marca. Expandir o
   primeiro para 96 bytes com `HeapReAlloc`. Em cada alocação e na expansão
   conferir o alinhamento de 16 bytes e o tamanho exato via `HeapSize`.
3. Conferir os primeiros 32 bytes, os 64 bytes novos zerados e a marca do
   segundo bloco. Liberar o segundo bloco com `HeapFree`.
4. Completar a mensagem no primeiro bloco e entregá-la a `WriteConsoleW`.
   Conferir a contagem de 22 unidades UTF-16, liberar o bloco e encerrar
   com código 0. A amostra confere os dois retornos de `HeapFree`.

Os códigos 1 a 4 apontam para o heap, o primeiro bloco, a inicialização
em zero ou o segundo bloco. Os códigos 5 e 6 indicam falha na expansão
ou no conteúdo resultante. Os códigos 7, 8 e 9 identificam problemas
com o bloco vizinho, a escrita ou a liberação final.

Use a mesma ISO e `GENESIS_OUT` do ensaio de UTF-16. A compilação desta
amostra pede também G++ 14.2. O teste recompila o programa e compara
cada byte antes de preparar o disco temporário.

```sh
python3 -B tools/win_heap_checks.py
(cd "$GENESIS_OUT/win64-heap" && sha256sum -c SHA256SUMS)
```

Consulte os [passos de reprodução](../../docs/novos-perfis.md) e o
[guia de processos](../../docs/processos.md).

## Reprodução e testes no host

Na raiz do projeto em Linux x86-64, use Python 3, GNU Binutils e Rust
com `rust-lld`. As amostras foram geradas com Python 3.12, Binutils 2.44
e Rust 1.101.0. O [script](build.py) gera bibliotecas de importação a
partir de [kernel32.def](kernel32.def) e [user32.def](user32.def),
sem incluir binários da Microsoft. O [segundo script](build_unicode.py)
usa os mesmos arquivos de definição, GCC e a [conversão para COFF](../processos/build.py)
para as duas provas de texto em UTF-16. Use `--check` se quiser apenas
comparar a compilação com os arquivos versionados.

```sh
python3 tests/windows/build.py
python3 -B tests/windows/build_unicode.py --check
python3 -B tests/windows/build_heap.py --check
sha256sum tests/windows/*.exe
objdump -p -d tests/windows/*.exe
cargo test --locked --offline pe_loader::tests
cargo test --locked --offline address::tests
cargo test --locked --offline services::tests
cargo test --locked --offline windows::tests
```

Os testes do carregador conferem o plano das amostras em assembly e rejeitam
todos os prefixos truncados. Também usam cópias modificadas para testar
importações, permissões, dados alteráveis e BSS.

O último comando exercita o [interpretador legado](../../src/windows.rs),
incluído apenas sob `#[cfg(test)]` em [main.rs](../../src/main.rs). Ele
simula registradores, a resposta `IDOK` e até 16 instruções em linha
reta. Essa simulação serve aos testes de regressão no host. O roteiro
em VM verifica a suspensão e a retomada do processo.

Os arquivos reproduzidos com a cadeia de ferramentas acima e GCC 14.2
têm os seguintes valores SHA-256.

```text
9101374eb96be77e69af956ce97e32b4ad7023f1c1cf03d18c86bc9771bfe01e  console.exe
2878efa04f9f05e9a0409bedec1e7c049ca91bc9176751405c6dbd76c6dc1e46  dialogo.exe
5a1f910f599379c3e68d8b179a0e0338b7d83160b3b68f0074cb3aa50a172416  heap.exe
9c192aa931c3334d1338062659954413c6b10bee74b63e624bdb00ec9637c4a4  janela.exe
c4fa032a0839c2341eae0aa712908d1f1441c8948105f289137feb861f7c36e4  normal.exe
576cfc3729d0e186d0899145bf34c602f643bcfdbdc96d52aacc5308307c3b63  prova.exe
b6a2a58df8e58e295afd1a2f46a0bc1f4c8d6ab302a9d284b1b2ec3ccf18bc3e  saida.exe
```

Referências da Microsoft sobre o [formato PE](https://learn.microsoft.com/windows/win32/debug/pe-format),
a [convenção x64](https://learn.microsoft.com/cpp/build/x64-calling-convention),
[MessageBoxW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-messageboxw),
[WriteConsole](https://learn.microsoft.com/windows/console/writeconsole),
[HeapReAlloc](https://learn.microsoft.com/windows/win32/api/heapapi/nf-heapapi-heaprealloc),
[SetLastError](https://learn.microsoft.com/windows/win32/api/errhandlingapi/nf-errhandlingapi-setlasterror),
[GetLastError](https://learn.microsoft.com/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror)
e [OutputDebugStringA](https://learn.microsoft.com/windows/win32/api/debugapi/nf-debugapi-outputdebugstringa).
