# Prova de processo, thread e relógios Win64

O programa [relogio.exe](relogio.exe) foi escrito em [C11](relogio.c) e
importa 14 funções de três bibliotecas. As duas primeiras são contratos
de API do Windows. O [construtor](build.py) confere a lista de símbolos
de cada biblioteca com `objdump`.

| Biblioteca | Funções exercitadas |
| --- | --- |
| `api-ms-win-core-processthreads-l1-1-0.dll` | `GetCurrentProcess`, `GetCurrentProcessId`, `GetCurrentThread`, `GetCurrentThreadId`, `GetProcessId`, `GetThreadId` |
| `api-ms-win-core-profile-l1-1-0.dll` | `QueryPerformanceCounter`, `QueryPerformanceFrequency` |
| `KERNEL32.dll` | `GetTickCount64`, `GetTickCount`, `GetSystemTimeAsFileTime`, `GetLastError`, `OutputDebugStringW`, `ExitProcess` |

## Reproduzir

Na raiz do Genesis, com o ambiente do projeto ativo, configure `GENESIS_OUT`
para o diretório que contém a ISO de teste em 1024 × 768. Use GCC 14.2,
binutils 2.44, Rust 1.101.0 e Python 3. O roteiro de VM também usa QEMU,
OVMF, Pillow e mtools.

```sh
python3 -B tests/windows/abi/build.py --check
python3 -B tools/win_abi_checks.py
(cd "${GENESIS_OUT:-out}/win64-abi" && sha256sum -c SHA256SUMS)
```

A [prova](../../../tools/win_abi_checks.py) apresenta um disco FAT16
temporário à VM. O [roteiro Win64](../../../tools/win_checks.py) envia
o duplo clique em `RELOGIO.EXE` pelo mouse virtual e confere o nível de
privilégio 3, as 19 chamadas, o código de saída 42 e os pixels da frase
**Relógio e IDs válidos**. O teste compara os quadros iniciais em BIOS
e UEFI e verifica se o arquivo do disco permaneceu intacto.

A frequência de 1.000 Hz e o horário UTC em 30 de dezembro de 2026,
das 10h07min00s até antes das 10h08min00s, são parâmetros deste
experimento. A comparação com `FILETIME` usa intervalos de 100 ns
desde 1º de janeiro de 1601. O resultado fora desse minuto ou com
outro perfil de frequência precisa ser interpretado conforme a configuração.

| Saída | Motivo |
| --- | --- |
| 1 | Pseudorreferência de processo ou thread inesperada |
| 2 | PID ou TID igual a zero, ou IDs coincidentes |
| 3 | Identidade inconsistente ao consultar o processo ou thread atual |
| 4 ou 5 | Referência inválida sem o par esperado de retorno zero e erro 6 |
| 6 | Frequência ausente ou diferente de 1.000 Hz |
| 7 ou 8 | Falha da leitura, valor inicial negativo ou contador decrescente |
| 9 | Contador de 32 bits fora das duas leituras de 64 bits na VM recém-iniciada |
| 10 | Hora UTC fora do minuto fixado |
| 42 | Todas as comparações passaram |
