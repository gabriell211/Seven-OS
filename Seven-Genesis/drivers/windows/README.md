# Diagnósticos de driver para o Genesis

O Genesis usa dois programas próprios para testar a entrada de um driver
Windows x64 e a consulta de dispositivos PCI. Cada binário é uma imagem
PE32+ do subsistema Native com `DriverEntry` e quatro funções importadas.

| Binário | Fonte | Critério de identificação |
| --- | --- | --- |
| [SevenEdu.sys](SevenEdu.sys) | [C11](edu.c) | EDU do QEMU, fabricante 1234 e dispositivo 11E8 em hexadecimal |
| [SevenVideo.sys](SevenVideo.sys) | [C++17](video.cpp) | GPU VirtIO, fabricante 1AF4, dispositivo 1050 e classe 03 em hexadecimal |

A [interface mínima](ntmini.h) define os tipos para consultar
`KeGetCurrentIrql`, `RtlInitUnicodeString` e `RtlEqualUnicodeString`
de `ntoskrnl.exe` e `HalGetBusDataByOffset` de `hal.dll`. Os arquivos
[ntoskrnl.def](ntoskrnl.def) e [hal.def](hal.def) fornecem os nomes para a
ligação. Nenhuma biblioteca da Microsoft é distribuída.

O ponto de entrada valida o objeto opaco, a estrutura de texto UTF-16,
a execução em nível passivo e o nome exato do serviço. Os dois caminhos
usam o prefixo `\Registry\Machine\System\CurrentControlSet\Services\`
seguido de `SevenEdu` ou `SevenVideo`. A varredura lê os quatro primeiros
bytes de configuração da função zero nos dispositivos 0 a 31 do barramento
zero. Para vídeo, a classe é o byte alto da leitura de quatro bytes no
deslocamento 8. Uma leitura incompleta descarta aquele candidato.

| NTSTATUS | Interpretação neste teste |
| --- | --- |
| 0x00000000 | Dispositivo identificado |
| 0xC000000E | Nenhuma identificação completa no intervalo |
| 0xC000000D | Argumento nulo ou comprimentos inválidos |
| 0xC0000184 | Nível de execução diferente de zero |
| 0xC0000033 | Nome de serviço diferente do previsto |

## Reproduzir

Na raiz do projeto, use o Rust 1.101.0 para x86-64 com rust-lld 23.1.8,
GCC e G++ 14.2, binutils 2.44 e Python 3.

```sh
python3 -B drivers/windows/build.py --check --test
objdump -p -h drivers/windows/SevenEdu.sys
objdump -p -h drivers/windows/SevenVideo.sys
```

O [script](build.py) compila para a convenção Microsoft x64, usa
caracteres largos de dois bytes e confere as referências relativas a RIP
na passagem de ELF para COFF. O vinculador grava a base fixa
`0x140000000`, o horário zero e a soma de verificação PE.
O C++ dispensa exceções, RTTI e biblioteca padrão. A opção `--check`
compara os dois resultados byte a byte com os arquivos do repositório.
Sem essa opção o script atualiza os dois binários.

A opção `--test` liga o [teste local](check.c) aos objetos compilados
antes da conversão para COFF. A simulação cobre todas as 32 posições,
ID incorreto, leitura parcial, nível de execução, argumentos inválidos,
capitalização do serviço e classe de vídeo. Esse teste da lógica é
separado da execução dos arquivos PE na VM.

## Limites

São diagnósticos de identificação. A imagem na tela continua a cargo
do [driver VirtIO em Rust](../../src/gpu.rs). As amostras não programam
o dispositivo, registram interrupções ou processam solicitações de E/S.
Não têm assinatura ou pacote de instalação para Windows. O resultado
não garante compatibilidade com drivers de terceiros, hardware físico,
Plug and Play, WDM ou KMDF completos.
