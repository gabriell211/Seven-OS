# Seven Genesis

Este é um protótipo independente de kernel x86-64 em Rust. O Genesis inicializa em máquina virtual, instala em um disco de laboratório preparado e abre uma área de trabalho com janelas, espaços, Dock, busca e terminal. O kernel usa o alvo próprio `boot/x86_64-genesis.json` com SSE2, sem sistema operacional hospedeiro dentro da VM. O Limine faz o carregamento inicial.

## Iniciar o Seven Genesis

A ISO padrão abre o **instalador em português do Brasil**, com teclado ABNT2. Escolha **Instalar o Seven OS** para abrir **Onde instalar o Seven OS?**. Selecione um [disco virtual preparado](docs/instalacao.md) e clique em **Revisar instalação**. Só então aparece **Formatar o Disco 0?** ou **Formatar o Disco 1?**. Voltar à seleção desfaz a autorização. A sessão de uso só abre ao iniciar pelo disco instalado.

O assistente reconhece até dois destinos de teste VirtIO do mesmo tipo. O perfil principal usa uma GPT de 500 MiB e lê os aplicativos da base [ZFS](docs/zfs.md) sob demanda. O perfil legado usa FAT16 em 8 MiB. **Reparar o sistema** abre um diagnóstico e permite retomar uma cópia GPT compatível.

Após instalar, retire a ISO e reinicie pelo disco escolhido. No primeiro acesso em disco gravável, tanto GPT quanto FAT16, informe um apelido, crie e confirme um PIN de quatro dígitos e escolha teclado, contraste e tema. O Genesis só grava as escolhas após **Concluir**. O apelido fica em texto simples. O PIN protege a entrada na sessão local. O disco continua sem criptografia.

**Super + L** bloqueia imediatamente e mantém as janelas. **Ctrl + Alt + Delete** pede a confirmação de saída e fecha os aplicativos se você confirmar. Também é possível usar **Configurações → Perfil local**. O PIN é pedido ao entrar, inclusive após encerrar a sessão.

## Depois de iniciar pelo disco

- Em [Impressoras e scanners](docs/impressoras.md) (F6, 3, P), escolha uma linha para ajustar o papel, definir a impressora padrão ou abrir o scanner da multifuncional. O Notas imprime com Ctrl+P e confirmação. Os dispositivos de rede usam IP manual e ficam na memória da sessão.
- Em **Configurações → Dispositivos → Relatório do sistema** (F6, 3, I), confira a saída de vídeo, a interface Ethernet e os dispositivos USB da inicialização. A [matriz de hardware](docs/hardware.md) detalha os modelos emulados e como repetir os ensaios.

- Abra **Arquivos** com F2. Use **Início** para acessar a pasta pessoal, **Grade** ou **Lista** para mudar a visualização e **Nova pasta** para criar uma subpasta. Nas novas instalações GPT, o [catálogo de pastas](docs/usuarios.md) é salvo por conta em dois arquivos do pool Seven Dados. Convidados usam uma árvore temporária.
- Em [Configurações](docs/configuracoes.md), use **F6 → U → G** para gerenciar as contas da GPT, **F6 → U → N** para editar o nome e **F6 → 2** para consultar IPv4, roteador e DNS ou renovar o endereço.

- Dê dois cliques sobre um arquivo. O kernel identifica o tipo e encaminha a execução ao carregador x86-64 ou ao SevenDroid. O painel mostra a saída e o valor devolvido. Um clique ou **Esc** fecha o painel.
- Pressione **Enter** para abrir o [terminal](docs/terminal.md). Use `help`, `apps`, `run elf`, `run exe` ou `run apk`. Pressione **Esc** para voltar.
- Use **Espaço** para trocar de página se o disco de entrada contiver vários arquivos do mesmo tipo.
- Use **F1** para buscar por nome e **F2** para ver os arquivos da página atual. Abra **Terminal**, **Notas**, **Calculadora** e **Ajustes** com **F3** a **F6**. O Dock também abre e restaura os aplicativos. Arraste uma janela pela barra de título e use **Tab** para mudar o foco.
- Clique em **Seven OS**, no **hexagrama** do Dock ou pressione **F7** para visualizar os [espaços](docs/espacos.md). Selecione um deles pelo número ou crie outro com **+**. Pressione **F8** para mostrar a mesa e pressione a tecla novamente para recuperar as janelas.
- **F9** abre o [Seven Orbit](docs/orbit.md) e **F10** abre a Lixeira. Consulte a [configuração da rede](docs/navegacao.md) para testar HTTP e HTTPS. As abas ficam no topo. **Alt + F** abre o menu de três pontos e **Ctrl + L** seleciona o endereço. A casinha volta ao Início sem fechar documentos.
- Em uma página carregada, clique em **⋮ → Instalar página como app**. Confirme a URL. Dê dois cliques no novo ícone da mesa ou procure o domínio com **F1**. Cada site abre em uma janela própria. Para remover um site sem acessar a rede, abra a casinha e escolha **⋮ → Apps instalados**. O Genesis lê HTML simples e ainda não executa JavaScript nem aplicativos web complexos.
- Em **Ajustes**, use **T** para o tema claro, **C** para alto contraste, **B** para alternar entre ABNT2, o padrão de fábrica, e US e **R** para alternar o relógio. Em **Notas**, **Ctrl + S** grava a nota quando um disco pessoal está presente. Sem esse disco os dados somem ao desligar a VM.

A [sondagem de memória](docs/metodo.md#memória-no-boot-uefi) chegou à mesa com disco IDE em UEFI com 128, 160, 192 e 256 MiB. A instalação gráfica também passou com 128 MiB nas máquinas virtuais i440FX e Q35, com dois reinícios sem CD em cada uma.

### Instalar em uma VM

O [instalador gráfico](docs/instalacao.md) só permite gravar em um arquivo RAW preparado para esse fim e anexado como VirtIO Block. O disco de dados e o disco de instalação têm identificadores diferentes. Os dados ficam em texto simples. Use apenas em VM e com amostras próprias. Não conecte discos de produção. O isolamento de processos x86-64 é experimental. Não há Secure Boot ou garantia de segurança para entradas de terceiros.

## O que o duplo clique faz

A tela inicial lê nomes, formatos e tamanhos. A execução exige uma ação do usuário, como o duplo clique, a seleção pelo teclado ou o comando `run`. O [modo de usuário](docs/processos.md) executa código x86-64 diretamente na CPU virtual. O SevenDroid interpreta um subconjunto de DEX. Não há Wine, Waydroid, kernel Linux ou sistema Windows convidado na ISO. Além dos programas de laboratório com código-fonte incluído, o teste de ELF usa um binário externo de distribuição.

| Perfil | Operações já testadas | Limites principais |
| --- | --- | --- |
| [Linux ELF64](docs/elf-carga.md) | ET_EXEC e PIE estáticos, TLS, RELRO e [BusyBox com musl](docs/busybox.md) em CPL 3 | [Chamadas limitadas](docs/elf.md), uma thread e saída de texto. Sem bibliotecas compartilhadas nem interfaces gráficas de terceiros |
| [Windows PE32+](docs/pe-carga.md) | [ABI Win64 no kernel](docs/windows.md), 39 funções com alcance limitado, ambiente de processo, argumentos, diálogos, console UTF-16, memória, relógios e identificadores | Sem carregamento dinâmico de DLLs, EXEs de 32 bits, janelas Win32 gerais, instaladores, .NET ou DirectX |
| [Windows Native x64](drivers/windows/README.md) | Dois diagnósticos PCI em C e C++ com entrada DriverEntry isolada | Apenas os dois arquivos .sys incorporados. Sem drivers externos, WDM completo, WDF ou 3D |
| [SevenDroid](tests/android/README.md) | APK armazenado ou [comprimido com DEFLATE](docs/android.md), manifesto, DEX 039, aritmética, registro de mensagem e retorno | Sem ART, Binder, Activity, serviços Google, aplicativos comuns, código ARM ou biblioteca nativa |

O alvo de referência do SevenDroid é o [Android 17 QPR2](https://developer.android.com/blog/posts/android-17-qpr-2-is-live-in-aosp). Os manifestos declaram API alvo 37. O número no manifesto não indica que o Android inteiro esteja instalado ou em execução. Não há compatibilidade universal com os três ecossistemas.

## Usar o perfil interno de regressão

Para exercitar arquivos FAT16 independentemente da instalação, compile o alvo separado com `make laboratorio`. A pasta de saída desse ensaio é `out/laboratorio`. Essa compilação interna abre a sessão de diagnóstico diretamente e fica fora da ISO de instalação.

O controlador IDE PIIX3 da VM `pc` permite anexar uma imagem FAT16 com arquivos no diretório raiz. O Genesis só envia comandos de identificação e leitura. A presença desse disco seleciona o catálogo externo. Uma falha de leitura não substitui o arquivo pela amostra interna.

```sh
pasta=$(mktemp -d)
mformat -C -i "$pasta/entrada.img" -T 32768 -H 0 -v GENESIS ::
mcopy -i "$pasta/entrada.img" tests/linux/normal.elf ::CONTA.ELF
mcopy -i "$pasta/entrada.img" tests/windows/normal.exe ::SOMA.EXE
mcopy -i "$pasta/entrada.img" tests/android/normal.apk ::CALC.APK
qemu-system-x86_64 -machine pc -accel tcg -cpu qemu64 -m 256 -smp 1 \
  -nic none -vga none -device virtio-vga -device edu -boot order=d \
  -cdrom out/laboratorio/seven-genesis.iso -serial stdio \
  -drive "file=$pasta/entrada.img,if=ide,index=0,media=disk,format=raw,snapshot=on"
```

Aceita nomes curtos FAT 8.3 e até oito entradas por perfil. O [leitor FAT16](docs/fat16.md) aceita até 3 MiB por ELF, 128 KiB por EXE ou APK e 8 MiB no total em páginas de 4 KiB. Cada carregador aplica restrições adicionais. Para ELF, também são considerados nomes sem extensão. Escolha arquivos que se encaixem nos perfis documentados. O formato é conferido pelo conteúdo. Os arquivos em RAM do terminal são separados do volume FAT16.

## Versões e compatibilidade

O arquivo [rust-toolchain.toml](rust-toolchain.toml) seleciona o Rust estável verificado na rodada. Com o ambiente preparado, use `make stable` para consultar as versões oficiais. O comando `make validar GENESIS_OUT=out/validacao-nova` também compila a imagem, testa as duas variantes do [BusyBox](docs/busybox.md), repete os ensaios de aplicativos e instalação e verifica a rede e a interface. Consulte o [método e os limites](docs/metodo.md#versões-estáveis). A consulta usa a rede do hospedeiro. As VMs ficam sem acesso à internet.

## Reproduzir no Cloud

As ferramentas usadas foram Rust 1.101.0 com Cargo, rustfmt e Clippy, GCC e G++ 14 para x86-64, GNU Make, binutils 2.44, xorriso 1.5.6, QEMU 10.0.13, OVMF x86-64, Python 3.12 com Pillow, OpenSSL e mtools. A conferência dos recursos gráficos usa Cairo, librsvg, GObject, GLib e DejaVu Sans Mono. O GCC monta o diagnóstico PCI e uma das amostras opcionais de ELF. A prova [Win64 e Native](docs/windows.md) usa também G++ e rust-lld. Rode `make windows GENESIS_OUT=out/verificar-windows` em uma pasta de saída nova. No terminal do Genesis, `lspci windows` repete os dois diagnósticos. O núcleo em Rust usa rotinas de entrada e saída em assembly x86-64. O Cargo fixa versões de smoltcp, rustls, ring e das demais dependências. O alvo de máquina virtual usa `rust-src`. A compilação requer suporte experimental do Cargo para reconstruir as bibliotecas básicas no mesmo ABI do kernel.

```sh
rustup component add rust-src
cargo fetch --locked
bash tools/kernel.sh preparar
export GENESIS_OUT="$PWD/out/ensaio"
make estrutura
make matrix
(cd "$GENESIS_OUT" && sha256sum -c SHA256SUMS && sha256sum -c --quiet evidencias.sha256)
```

Se o firmware da VM estiver em outro local, configure as variáveis `OVMF_CODE` e `OVMF_VARS` com os arquivos OVMF de 4 MiB sem Secure Boot. Cada inicialização usa uma cópia temporária das variáveis. `make samples` é opcional e recompila as amostras originais e os binários de prova em C e C++ com as ferramentas da máquina. O ensaio de processos usa também o rust-lld para gerar [cinco programas adicionais](tests/processos/README.md). As fontes dos programas de teste em assembly, o gerador de APKs e os binários resultantes acompanham o repositório.

O alvo `make estrutura` testa a ISO de instalação e o leitor ZFS. Requer também zstd e Python 3.12 ou posterior. As baterias históricas de compatibilidade geram um kernel de laboratório separado na subpasta `laboratorio` e usam 1024 × 768 como resolução inicial. `make check` reduz o ensaio às verificações no host e às sete VMs básicas. O diretório padrão de saída é `out`. Se definir `GENESIS_OUT`, ajuste os caminhos dos comandos do QEMU.

- [Partições, ZFS e medições de memória](docs/zfs.md)
- [Progresso local e limites conhecidos](docs/progresso.md)
- [Disco pessoal, persistência e recuperação de uma nota](docs/persistencia.md)
- [Desenhos vetoriais e ícones](docs/icones-build.md)
- [Configurações e aparência por espaço](docs/configuracoes.md)
- [Saída de teste AC'97, volume e mudo](docs/audio.md)
- [Repouso da CPU e temporizador](docs/repouso.md)
- [Relógio da barra](docs/relogio.md)
- [Teclado e atalhos](docs/teclado.md)
- [Provas adicionais das três plataformas](docs/novos-perfis.md)
- [Método de validação](docs/metodo.md)
- [Camada de compatibilidade para drivers](docs/drivers.md)
- [Terminal e comandos](docs/terminal.md)

O projeto é independente da linha Seven Aura. Não foi publicado no GitHub e não acionou runners.
