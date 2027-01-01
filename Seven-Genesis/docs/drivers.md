# Drivers no Genesis

O [núcleo PCI em Rust](../src/compat.rs) percorre o barramento raiz 0 e compara os identificadores de dispositivos com os registrados. Para as funções conhecidas, determina o tamanho dos BARs de 32 ou 64 bits, verifica a faixa pedida e mapeia as páginas de MMIO. Uma falha de inicialização desativa o bus mastering da função. O protótipo usa uma CPU, consulta de estado e páginas de DMA que ficam reservadas até o fim da sessão.

| Operação | Implementação |
| --- | --- |
| Vídeo | [VirtIO GPU](../src/gpu.rs) PCI moderno, fila dividida, recursos 2D, envio e apresentação de pixels. O framebuffer do Limine fornece vídeo básico em VGA. |
| Vídeo RV100 | [Radeon emulada](../src/radeon.rs) com programação do modo e quadro linear, restrita ao subsistema do QEMU |
| Rede | [RTL8139](../src/net_card.rs), [Intel](../src/e1000.rs) e [VirtIO 1.x](../src/virtio_net.rs) com uma interface Ethernet ativa |
| USB | [UHCI PIIX3 e PIIX4](../src/usb.rs), duas portas raiz, [teclado e mouse](../src/hid.rs) em protocolo de inicialização. Consulte a [matriz de testes](hardware.md) |
| Porta serial | [COM1](../src/serial.rs), 115200 8N1 |
| Entrada | [i8042 e PS/2](../src/keyboard.rs), teclado com mapa americano ou [ABNT2](teclado.md), mouse relativo e [duplo clique](../src/desktop.rs) com temporização por PIT e TSC |
| Armazenamento | [IDE PIIX3](../src/disk.rs), leitura PIO LBA28 e [FAT16](../src/fat.rs) de 512 bytes por setor |
| Disco virtual | [VirtIO Block](../src/store.rs) com gravação restrita a destinos de laboratório e confirmação por leitura |
| Saída de áudio | [Intel AC'97](audio.md) por portas PCI e DMA, sinal PCM estéreo de teste, volume e mudo |
| Diagnóstico | [EDU em Rust](../src/edu.rs) e [o mesmo dispositivo pelo driver em C](../drivers/edu.c) |

## Alcance da compatibilidade

Para os drivers com interface Linux, a camada é de código-fonte. O diretório [drivers/include/linux](../drivers/include/linux) fornece apenas as declarações e macros usadas por esse diagnóstico. O [adaptador em Rust](../src/kpi.rs) liga o identificador PCI à rotina de inicialização. O driver em C recebe um dispositivo opaco e usa `pcim_enable_device`, `pcim_iomap`, `readl` e `writel`. O código C é privilegiado e faz parte da compilação. Não há carregamento de módulos arbitrários.

No Genesis o arquivo [build.rs](../build.rs) usa o compilador de C em modo freestanding. No teste independente o kbuild recebeu o mesmo fonte em outro diretório, sem os cabeçalhos do Genesis. O módulo Linux foi apenas compilado. Nenhum módulo foi instalado ou carregado no Cloud.

```sh
d=$(mktemp -d)
cp drivers/edu.c drivers/Makefile "$d/"
make -C /usr/src/linux-headers-6.12.117+deb13-amd64 M="$d" modules
sha256sum drivers/edu.c "$d/edu.c"
readelf -p .modinfo "$d/edu.ko"
```

O kernel de produção de outra plataforma não é uma biblioteca de drivers pronta para uso. A prova atual cobre o EDU do QEMU. Não há carregamento de .ko nem de drivers externos para hardware físico Intel, AMD ou NVIDIA. Também faltam o DRM completo e a aceleração 3D. Nenhum hardware físico foi testado.

## Diagnóstico de drivers Windows x64

Depois que o PIT e a troca de privilégio estão ativos, o kernel executa [SevenEdu.sys e SevenVideo.sys](../drivers/windows/README.md) na inicialização. O terminal permite repetir a consulta com `lspci windows`. A entrada é independente da abertura de EXEs. O carregador aceita somente os dois binários embutidos por `include_bytes!`. A [ponte Native](../src/win_driver.rs) constrói o objeto do driver e o caminho do serviço na memória privada do diagnóstico e chama DriverEntry com os argumentos em RCX e RDX. A saída retorna NTSTATUS. O processo executa em CPL 3 com o mesmo orçamento de tempo e de chamadas dos outros processos. Seus mapeamentos são apagados ao sair.

As leituras PCI alcançam apenas o identificador vinculado a cada diagnóstico no barramento 0, função 0. O módulo de vídeo também pode consultar a classe e a revisão depois de confirmar a identidade no mesmo slot. Os módulos não recebem ponteiros do kernel, registradores graváveis, interrupções ou DMA. O valor de IRQL exposto é o nível passivo do contrato de entrada. Não há um escalonador de níveis IRQL do Windows, registro geral, catálogo de drivers PnP ou tratamento de IRPs.

O [roteiro](../tools/win_driver_checks.py) compara a resposta de cada módulo com a enumeração independente do kernel, com e sem cada dispositivo. O [teste de recusa](../tools/win_reject_checks.py) põe os mesmos arquivos no disco FAT16 com nomes terminados em .exe. A tentativa deve falhar antes de entrar em modo usuário. Abrir um EXE válido em seguida precisa continuar funcionando.

## Referências e licenças

- [Especificação do dispositivo EDU](https://www.qemu.org/docs/master/specs/edu.html)
- [VirtIO 1.2, capítulo de GPU](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html)
- [API PCI](https://docs.kernel.org/driver-api/pci/pci.html)
- [Limine v8.7.0, binários usados](https://github.com/limine-bootloader/limine/tree/aad3edd370955449717a334f0289dee10e2c5f01) e [licença do carregador](../boot/limine/LICENSE). SHA-256 do arquivo de origem obtido pelo codeload em tar.gz `9c23ca261778cbe015041c02220ce26f45e05f38fe3e0c9913be71961f9023e5`. A compilação confere cada arquivo incluído com o manifesto de hashes.
- A amostra independente `drivers/edu.c` usa licença dupla [MIT](../drivers/COPYING-MIT) ou [GPL-2.0-only](../drivers/COPYING-GPL-2). A cópia do Genesis é compilada sob a opção MIT. Essa escolha é restrita ao diagnóstico.
