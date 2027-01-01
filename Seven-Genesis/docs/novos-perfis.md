# Três provas de abertura por duplo clique

O [roteiro de compatibilidade](../tools/compat_checks.py) monta uma ISO
temporária do Seven OS Genesis com três amostras. O caminho de execução
depende do formato identificado pelo [catálogo](../src/apps.rs).

| Amostra e fonte | Execução na VM | Texto esperado | Retorno |
| --- | --- | --- | ---: |
| [console.elf](../tests/linux/console.c) | [ELF64 estático](elf.md) em CPL3, com `write` e `exit` | Genesis em C | 73 |
| [janela.exe](../tests/windows/janela.s) | [Win64 em CPL3](windows.md), suspenso em `MessageBoxA` até a confirmação | Ola do Win64 | 1 |
| [deflate.apk](../tests/android/build.py) | [SevenDroid](../src/android.rs) extrai a entrada DEFLATE e interpreta o método DEX | APK DEFLATE | 54 |

Nos dois primeiros casos a CPU virtual executa o código x86-64 em modo
usuário (CPL3). Os interpretadores antigos de [ELF](../src/linux.rs) e
[PE](../src/windows.rs) são compilados apenas nos testes de host
com `#[cfg(test)]`. A prova de APK cobre o método DEX da amostra.
Ela não valida aplicativos Android completos.

## Reproduzir no QEMU

Na raiz do projeto, com as dependências de compilação e do QEMU instaladas,
escolha uma pasta para os registros e as capturas.

```sh
(
  export GENESIS_OUT=out/ensaio-perfis
  python3 -B tools/compat_checks.py
  cd "$GENESIS_OUT/perfis" && sha256sum -c SHA256SUMS
)
```

O roteiro usa [image.sh](../tools/image.sh) em uma pasta temporária e
preserva a ISO principal. O [controle do QEMU](../tools/check.py) inicia
uma VM BIOS e outra UEFI com uma CPU virtual, rede desativada e VirtIO
GPU em 1024 × 768. O roteiro envia os movimentos do mouse e as teclas
pelo QMP, usando dispositivos PS/2 da VM.

Em cada VM, o primeiro clique isolado não deve abrir o arquivo. O segundo
aciona o programa. No caso Win64, o roteiro espera a suspensão, confere o
título **Janela Win64**, registra o diálogo e verifica que a serial ainda
não contém a saída do processo. Envia Enter, confere a resposta 1 antes
da saída 1 e fecha o painel final com Esc.

Sem `GENESIS_OUT`, a pasta padrão é `out/perfis`. O arquivo
`resultados.json` lista as amostras, os retornos esperados e os hashes.
Os arquivos `*-mouse.log` registram a interação. A verificação de
pixels detecta mudança e estabilidade do quadro. A conferência do texto
usa os registros da serial.

## Provar execução em modo usuário

O [roteiro de processos](../tools/process_checks.py) usa amostras em C
diferentes. Ele requer um kernel já compilado na pasta de saída. Os comandos
abaixo geram o kernel e executam a bateria em uma pasta separada.

```sh
(
  export GENESIS_OUT=out/ensaio-processos
  bash tools/image.sh
  python3 -B tools/process_checks.py
)
```

As provas [ELF](../tests/processos/linux.c) e [Win64](../tests/processos/windows.c)
verificam o nível de privilégio antes e depois das chamadas e incluem o
identificador do processo (PID) em sua saída. O roteiro exige `cpl=3`
na serial, compara o PID e confere as somas 55 e 78, respectivamente.
Usa também três [casos de falha](../tests/processos/falhas.c) para
verificar a continuidade da mesa após instrução inválida, acesso a
ponteiro nulo ou esgotamento do tempo de execução. Os resultados ficam
em `$GENESIS_OUT/processos`. Consulte o [guia de processos](processos.md)
para o escopo e os limites dessas verificações.
