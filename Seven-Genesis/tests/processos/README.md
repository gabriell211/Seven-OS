# Processos de usuário no Seven Genesis

Estas provas usam duas aplicações próprias em C freestanding e três programas
com falhas deliberadas. Os cinco binários destinam-se à VM de laboratório.
O teste acompanha a execução pela porta serial e pelos pixels da mesa.

## Compilar os programas

Use Linux x86-64 com Python 3, GCC, GNU binutils e o rust-lld da toolchain
Rust do projeto. O bloco Bash a seguir permite inspecionar os formatos na
raiz do repositório sem iniciar o QEMU.

```bash
(
    set -eu
    pasta=$(mktemp -d)
    trap 'rm -rf -- "$pasta"' EXIT
    python3 -B tests/processos/build.py "$pasta"
    readelf -lW "$pasta/nativo.elf"
    objdump -p "$pasta/nativo.exe"
    sha256sum "$pasta"/*
)
```

O gerador usa um diretório temporário para os objetos e instala os cinco
programas como arquivos de dados com modo 0644. Com as mesmas ferramentas,
duas compilações devem gerar bytes idênticos. Os binários ficam fora do
controle de versão.

A prova Linux é um ELF64 ET_EXEC estático. Ela chama `getpid`, `write` e
`exit` pela ABI de chamadas de sistema Linux x86-64. A prova Windows é um
PE32+ de console. O GCC compila a convenção de chamada Microsoft x64 com
`-mabi=ms`. O gerador converte o objeto com GNU objcopy e ajusta as referências
relativas a RIP com os adendos de `.rela.text`. O rust-lld cria a biblioteca
de importação a partir de `kernel32.def` e liga a tabela de importações de
`GetCurrentProcessId`, `GetStdHandle`, `WriteFile` e `ExitProcess`.

As duas aplicações conferem no próprio código os bits de privilégio de CS,
o IOPL zero e as interrupções habilitadas antes e depois de chamar o kernel.
Também conferem se o vetor em BSS começou zerado. Só então preenchem e somam um vetor volátil, convertem a soma e o
PID em dígitos e escrevem em um buffer mutável. Cada uma verifica a quantidade
de bytes escritos. O teste compara o PID impresso ao PID positivo registrado
pelo kernel ao sair do modo de usuário.

## Executar a bateria

Com o kernel de referência em `$GENESIS_OUT/genesis.elf` (por padrão,
`out/genesis.elf`) e as dependências da bateria QEMU disponíveis, execute
`python3 -B tools/process_checks.py` na raiz do projeto. São necessários
também xorriso, Pillow e OVMF para os ensaios UEFI.

O script chama `tools/image.sh` com `GENESIS_KERNEL`, `GENESIS_ELF`,
`GENESIS_PE` e `GENESIS_APK`. Ele desativa o módulo de instalação e verifica
o SHA-256 do kernel para cada ISO temporária. As quatro imagens inicializam
sequencialmente em BIOS e UEFI com VirtIO VGA em 1024 × 768 e rede desativada.

| Modo | Primeiro programa | Evidência esperada |
| --- | --- | --- |
| `nativo` | Soma de 1 a 10 | `ELF soma=55 pid=<PID>`, retorno 55 |
| `invalida` | Instrução `ud2` | Falha de instrução inválida, vetor 6 |
| `nulo` | Leitura do endereço zero | Falha de página, vetor 14 |
| `limite` | Laço sem fim com `pause` | Tempo esgotado |

Em cada inicialização, o mouse PS/2 abre por duplo clique o ELF, depois
o EXE e finalmente o APK. O script confirma o registro de CPL 3 para cada
ELF e EXE e verifica o motivo da rejeição dos casos negativos. O EXE deve
imprimir `EXE soma=78 pid=<PID>` e retornar 78. O APK padrão deve responder
`Ola do APK` e retornar 42. Após cada painel, Esc deve restaurar os pixels
da mesa. Essa sequência testa se os aplicativos seguintes continuam
disponíveis após a falha de um processo.

O grupo `processos` no diretório de saída contém `resultados.json`, os
registros de boot e de cliques e as capturas de cada ensaio. As ISOs e os
programas temporários são descartados ao final. A cobertura se restringe às
ABIs e aos cenários da tabela, sem avaliar compatibilidade geral com sistemas
de terceiros.
