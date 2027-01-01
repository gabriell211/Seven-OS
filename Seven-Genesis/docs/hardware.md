# Dispositivos do Seven Genesis

Em **Configurações → Dispositivos**, abra **Relatório do sistema**. Pelo teclado, pressione F6, 3 e I em sequência. Esc ou a seta **Dispositivos** retorna à seção anterior. A seleção na barra lateral permanece visível ao consultar o relatório.

A primeira linha identifica a primeira função gráfica do barramento PCI raiz. A segunda informa a saída usada para desenhar a tela. Por exemplo, uma placa NVIDIA identificada pelo fabricante ainda pode depender do framebuffer do firmware. O relatório registra a detecção no início da sessão. Desconectar um dispositivo não atualiza esse inventário.

Em **Configurações → Rede e Bluetooth** (F6, 2), confira a placa, o estado da conexão, o IPv4, o roteador e o DNS. Pressione D para renovar a concessão DHCP quando a rede estiver livre. Uma placa vinculada pode estar sem endereço IP.

A organização segue a separação entre ajustes e inventário dos guias da Apple de [Ethernet](https://support.apple.com/pt-br/guide/mac-help/mh119392/mac) e [Informações do Sistema](https://support.apple.com/pt-br/guide/mac-help/syspr35536/mac). O [macOS Golden Gate](https://support.apple.com/en-us/127257) serviu de referência visual. O painel, os ícones e o código de entrada são do Genesis.

Consulte [Impressoras e scanners](impressoras.md) para configurar cada dispositivo, imprimir pelo Notas e digitalizar uma prévia.

## Matriz em VM

Os ensaios usam QEMU x86-64 com TCG, uma CPU e discos de teste. BIOS usa a máquina pc e UEFI usa q35 com OVMF. A matriz principal usa 1024 × 768. Os nomes na coluna central também são argumentos de `tools/hardware_checks.py`.

| Dispositivo | Modelo no teste | Verificação |
| --- | --- | --- |
| Realtek RTL8139 | `rtl8139` | Referência de regressão Ethernet |
| Intel 82540EM, 82544GC, 82545EM e 82574L | `e1000`, `e1000-82544gc`, `e1000-82545em`, `e1000e` | Recepção e transmissão por descritores DMA |
| VirtIO Ethernet | `virtio-net-pci`, `virtio-net-pci-non-transitional` | Interface PCI moderna nas variantes 1000 e 1041, com filas separadas |
| USB UHCI PIIX3 e PIIX4 | `piix3`, `piix4` | Teclado e mouse em portas raiz, abertura do relatório, clique e retorno |
| ATI/AMD Radeon RV100 | `rv100` | Modo XRGB8888, largura de linha e acesso ao quadro linear. Configurações desenhadas pelo kernel com entrada USB |

Para cada placa de rede o QEMU restringe a rede a um servidor HTTP de teste no próprio host. A VM obtém um endereço, renova a concessão e abre a página no Orbit. O teste exige um único GET, confere a resposta e verifica os glifos do texto na captura. O teste compara as imagens de BIOS e UEFI para cada placa. O endereço do teste entra pela UART. Os ensaios de entrada USB usam eventos QMP e exigem evidência independente de recepção no driver.

O driver de vídeo RV100 exige o par `1002:5159` e o subsistema virtual `1af4:1100`. A janela de MMIO tem 10 MiB de espaço virtual, com cinco páginas de tabelas. O mapeamento cobre apenas os intervalos solicitados. A CPU faz a composição. Consulte o [modelo de vídeo do QEMU](https://gitlab.com/qemu-project/qemu/-/blob/v10.0.0/hw/display/ati.c) para o comportamento dos registradores.

## Como repetir

Use o ambiente de compilação descrito no README. Execute na raiz do Genesis. Mantenha a imagem de laboratório em diretório separado da imagem de instalação.

```sh
export GENESIS_OUT="$PWD/out/hardware"
make unit
make iso
python3 -B tools/check_capsule.py
python3 -B tools/setup_gpt_checks.py --cenario vazio
python3 -B tools/account_checks.py
make laboratorio
export GENESIS_OUT="$GENESIS_OUT/laboratorio"
python3 -B tools/hardware_checks.py
python3 -B tools/hardware_checks.py --duplo 1024x768
python3 -B tools/device_panel.py 1024x768
for tamanho in 800x600 1280x720
do
    (
        export GENESIS_KERNEL="$GENESIS_OUT/genesis.elf"
        export GENESIS_OUT="$GENESIS_OUT/$tamanho"
        GENESIS_LAB=1 GENESIS_RESOLUTION="$tamanho" bash tools/image.sh
        cmp "$GENESIS_KERNEL" "$GENESIS_OUT/genesis.elf"
        python3 -B tools/hardware_checks.py --duplo "$tamanho"
        python3 -B tools/device_panel.py "$tamanho"
    )
done
```

Cada subpasta `hardware/<modelo>` contém a saída serial, capturas e o arquivo `resultados.json` com o SHA-256 da ISO usada. O teste de duplo clique exige seis cliques, três aberturas e três saídas com valor 42. Os arquivos são amostras pequenas de ELF, EXE e APK. O resultado cobre apenas essas amostras.

## Limites

- Uma placa de rede ativa por inicialização. Wi-Fi e Bluetooth ainda sem driver. A matriz local não testa HTTPS público, velocidade de linha nem suspensão.
- Duas portas raiz em um controlador UHCI, com detecção no boot. Faltam hubs, conexão a quente, EHCI, xHCI e outras classes USB.
- Os decodificadores de DualShock 4 USB e Xbox 360 com fio foram exercitados com pacotes sintéticos. Traduzem direcional e botões para movimento do ponteiro, clique e voltar. Faltam a validação física, eixos analógicos, vibração e uma API de jogos.
- Não há driver NVIDIA nativo, aceleração 3D, driver Radeon moderno ou validação física das GPUs. Os testes do modelo RV100 não cobrem outras placas AMD.
