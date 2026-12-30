# Seven OS Aura · Prévia de desenvolvimento

O Seven OS combina o kernel x86-64 deste repositório com o Buildroot 2026.08,
systemd, Qt 6, Wayland, WebKitGTK e Wine 11. Na edição Aura Cloud, a
[Seven Store](docs/seven-store.md) reúne os aplicativos locais e um catálogo
para instalar e atualizar programas.

![Área de trabalho do Seven OS Aura em máquina virtual](docs/aura-desktop.jpg)

## Edição protegida 0.4

A [instalação A/B](docs/instalacao-ab.md) usa UEFI com FAT32, EROFS com dm-verity,
OverlayFS temporário e um volume pessoal Btrfs protegido por LUKS2. A inicialização
instalada requer Secure Boot e o certificado da edição. A tecla **M** após o
desbloqueio abre a manutenção. Consulte os [pontos de restauração](docs/snapshots.md)
e o [processo de compilação](docs/compilacao-ab.md). As instruções de APFS e ext4
mais abaixo descrevem os perfis anteriores.

## Área de trabalho

O tema Aura inclui o menu UEFI da mídia Live, o instalador e o desktop.
Use **Super** para pesquisar, **Super + G** para abrir Jogos, **Super + E**
para Arquivos e **Super + A** para os controles rápidos. Em **Configurações
→ Personalização**, troque o papel de parede, o tema, a cor de destaque ou
os ícones fixados. O clique direito no desktop permite exibir ou ocultar
relógio e atalhos. A atualização preserva as preferências salvas.

## Seven Guard

Na edição Aura Cloud, abra **Seven Guard** no menu para verificar arquivos
com ClamAV, revisar a quarentena ou recuperar versões de documentos. A
[Central de Segurança](docs/seven-guard.md) mostra as pastas monitoradas,
a disponibilidade do bloqueio antes da execução e a data da base oficial.

Abra **Configurações → Seven Guard** para gerenciar as conexões IPv4 e
IPv6, as portas e os perfis Padrão, Web e Offline. Use **Ctrl + Shift + G**
no navegador para controlar rastreadores, HTTPS e domínios. Veja o
[guia do firewall, comparação e testes](docs/seven-guard.md).

## Seven Browser

O [Seven Browser](package/seven-browser/README.md) abre links HTTP e HTTPS
por padrão. Para iniciar uma nova janela, use o menu de contexto na barra
ou pressione Ctrl+Alt+B.
As preferências do usuário no arquivo `mimeapps.list` têm prioridade.

## E-mail e aplicativos Windows

[Seven Mail](package/seven-mail/README.md) é o leitor padrão de arquivos
`.eml` e links `mailto:`. O navegador abre a composição após um clique.
Revise antes de enviar. O Seven Mail usa IMAP e SMTP por TLS e mantém a
senha em memória durante a sessão.

Em **Arquivos**, abra um EXE ou MSI normalmente para usar o Wine 11.
Se o programa exigir X11 ou houver falha de exibição, selecione o arquivo
e use **Abrir em modo compatível** ou **Shift+Enter**. A ISO Cloud inclui
Xwayland, Openbox e renderização por software. Confira também
[as opções do Wine](windows/README.md).

## Steam e jogos

No Seven instalado em disco, procure **Steam** na **Seven Store**, selecione
**Instalar** e depois **Abrir**. Reserve 8 GiB livres, além do espaço para
os jogos, e mantenha uma conexão à internet durante a instalação.

Instale os títulos pelo cliente da Steam. Pressione **Super + G** para abrir
**Jogos** e iniciar um dos títulos instalados. A lista mostra apenas jogos
instalados pela Steam. Para parear um controle Bluetooth, abra
**Configurações → Sistema → Controles** antes de iniciar a Steam.
Consulte o [guia de jogos e controles](docs/jogos.md).

## Menu da área de trabalho

Os ícones de Arquivos, Configurações e Seven Browser aparecem desde o primeiro acesso. Para ocultá-los ou voltar a exibi-los, clique com o botão direito no fundo e escolha **Exibir → Mostrar ícones**. O Seven OS guarda essa preferência.

O menu também oferece **Classificar por**, **Atualizar**, **Novo**, **Configurações de exibição**, **Personalizar**, **Abrir no Terminal** e **Mostrar mais opções**. É possível ajustar o tamanho, ativar a organização automática e alinhar à grade. Os objetos podem ser ordenados por nome, tamanho, tipo e data de modificação. Com a área de trabalho em foco, use **Shift+F10**, **F5** ou **Ctrl+Shift+N**.

**Novo** cria pastas, atalhos para aplicativos do Seven e documentos de texto. O editor local abre arquivos de texto UTF-8 de até 1 MiB. Para colar, escolha um único arquivo local da conta, de até 64 MiB. Desfazer leva a última criação ou cópia inalterada para a lixeira. Arquivos e pastas têm ações próprias no botão direito. Aplicativos de outros sistemas podem ter extensões de menu que não fazem parte desta edição.

## Aplicativos Android

O Android funciona em segundo plano e não possui painel ou atalho próprio.
Em **Arquivos**, abra um APK local de origem confiável. O Seven Guard analisa
o arquivo antes da instalação. Um aviso discreto de **Verificando APK…**
mostra o progresso da cópia e da identificação do aplicativo. O arco gira
enquanto o Seven Guard analisa a cópia privada. Se houver uma falha, a
instalação é interrompida. O Seven confere o formato e a compatibilidade
e aguarda a confirmação do gerenciador de pacotes Android antes de abrir o
aplicativo. O primeiro uso baixa cerca de 1,04 GB. Reserve 4 GiB livres no
sistema, além do espaço dos aplicativos. Só abra arquivos de procedência
conhecida. Uma assinatura válida não identifica por si só o autor do APK.

O Seven aceita APKs universais, x86 e x86-64. O formato XAPK e pacotes
divididos não são suportados. Para APKs exclusivamente ARM, o ambiente
precisa estar preparado e informar a arquitetura exata e a biblioteca
de tradução. A imagem Vanilla padrão vem sem tradutor ARM.

Esta edição vem sem Play Store, Google Play Services e Google Services
Framework. O pacote `com.google.android.gms` é um serviço de segundo plano,
sem atalho no menu. Mesmo que um APK compatível seja instalado, as APIs do
Google podem depender do framework e de um dispositivo certificado.
A distribuição de [GMS](https://www.android.com/gms/) depende de licença
do Google.

O Seven mantém um único kernel x86-64. A compilação combina a configuração
do desktop com [o fragmento Android](configs/android-x86_64.config), que
seleciona opções do [Android Common Kernel para x86](https://android.googlesource.com/kernel/common/+/2b61eb911346e930d0453e4b405b52f6c17df1f1/arch/x86/configs/gki_defconfig).
O driver Binder em C e o BinderFS da própria árvore do Seven são embutidos
no mesmo `seven-kernel`. A compilação falha se o Kconfig descartar qualquer
opção do fragmento. O nome de ABI informado por `uname -s` precisa ser
`Linux` para o provedor de arquivos do Java. A versão exibida por `uname -r`
continua identificando o kernel do Seven.

O [Waydroid](https://waydro.id/) executa o ambiente Android 13 em um
contêiner LXC sobre esse kernel. O ART, o gerenciador de pacotes e os
serviços Android continuam necessários. As janelas chegam ao compositor
Wayland do Seven. Esse caminho dispensa um segundo kernel, KVM, ADB e VNC.
Os scripts QEMU do projeto continuam disponíveis para testar o Seven OS.

- O serviço `seven-android-prepare` só recebe comandos de início e parada.
  Ele verifica o tamanho e o SHA-256 dos arquivos compactados e extraídos
  do [sistema](https://ota.waydro.id/system/lineage/waydroid_x86_64/VANILLA.json)
  e do [vendor](https://ota.waydro.id/vendor/waydroid_x86_64/MAINLINE.json)
  antes de publicar o par em `/usr/share/waydroid-extra/images`. Versões e
  hashes ficam fixados em [seven-android-prepare](package/seven-android/files/runtime/seven-android-prepare).
  Atualizá-los exige testar as duas imagens em conjunto.
- A sessão do usuário envia uma cópia privada do APK ao Android. O Seven
  verifica o identificador, a versão e a troca do caminho de instalação
  antes de pedir a abertura. Um atalho aparece em **Iniciar → Todos os apps**
  após o envio do pedido de abertura. Ele funciona sem o arquivo original.
  Um APK alterado exige nova confirmação. Se o aplicativo tiver sido removido
  nas configurações do Android, reabra o APK para reinstalar.
- As imagens são compartilhadas pelo sistema. Os dados dos aplicativos ficam
  em `~/.local/share/waydroid/data`. O modo Live é temporário e precisa de
  memória adicional. Prefira o sistema instalado em disco para manter os dados.
  Os discos de versões experimentais anteriores não são importados ou excluídos.
- Use APKs individuais universais ou x86-64. Não há tradução de instruções
  ARM nem Play Store. Apps que exigem serviços Google, DRM, sensores físicos
  ou instalações divididas podem não funcionar. Instale apenas aplicativos
  de origem confiável. O contêiner tem acesso à rede e compartilha o kernel.

### Validação do Android

Os testes `bash seven/tests/android-info/run.sh` e
`bash seven/tests/android-ui/run.sh` verificam APKs, preparação das imagens,
fluxos de instalação sem janela e avisos de progresso com dados locais de teste. O teste de
boot do Seven verifica namespaces, memfd, montagem privada do BinderFS,
criação dos três dispositivos e protocolo Binder de 64 bits em disco e Live.

Na imagem instalada, abra um APK assinado, confira a janela, feche o app e
reabra pelo Iniciar. Teste a atualização válida e uma com assinatura
incompatível. Reinicie o Seven e repita a abertura. Para diagnosticar, use

```sh
journalctl -b -u seven-android-prepare -u waydroid-container
waydroid status
waydroid prop get sys.boot_completed
waydroid prop get persist.waydroid.multi_windows
waydroid app list
```

![Área de trabalho do Seven OS Aura em máquina virtual](docs/aura-desktop.jpg)

## Área de trabalho

Pressione **Super** (tecla do Windows) ou **Ctrl+Esc** para abrir o Iniciar.
Digite o nome de um aplicativo, navegue com as setas e confirme com Enter.
O campo também aceita endereços HTTP e HTTPS. Se não encontrar um aplicativo
ou endereço, oferece uma pesquisa no DuckDuckGo. O texto só é enviado ao
confirmar. Para escolher os ícones da barra, abra **Todos os apps** e use
os alfinetes. Um clique direito no ícone da barra abre as ações da janela.

Em **Configurações → Personalização**, escolha um tema, a cor de destaque,
o papel de parede e os itens visíveis na área de trabalho. Em
**Privacidade**, limpe ou desative o registro de aplicativos recentes do
Iniciar. Esse registro local contém apenas identificadores de aplicativos.
As preferências são compartilhadas pela sessão e pelos aplicativos do
sistema em `$XDG_CONFIG_HOME/seven/desktop.ini`, normalmente dentro de
`~/.config`. Uma sessão Live sem persistência perde as alterações ao reiniciar.

| Atalho | Ação |
| --- | --- |
| Super+D | Mostrar a área de trabalho ou restaurar as janelas |
| Super+E | Abrir Arquivos |
| Super+F11 | Entrar ou sair da tela cheia na janela ativa |
| Super+G | Abrir a lista de jogos instalados pela Steam |
| Super+I | Abrir Configurações |
| Super+A | Abrir os controles rápidos |
| Super+Shift+B | Abrir uma janela privada do Seven Browser |
| Alt+Tab | Alternar entre as janelas |
| Alt+F4 | Fechar o painel ou a janela em foco |

Clique no relógio da barra para abrir o calendário. Os controles rápidos
usam o NetworkManager para o rádio Wi-Fi e o WirePlumber para a saída de som.
As opções ficam inativas quando o serviço ou dispositivo está indisponível.

## Perfil anterior com partição principal APFS

O perfil padrão de disco UEFI usa três partições GPT. A primeira contém o
GRUB, o kernel e o initramfs de partida. A segunda contém a árvore do sistema
em APFS, incluindo o executável do systemd. O initramfs bloqueia a escrita no
dispositivo e monta essa base em `/run/seven-root/system`. A terceira partição
é ext4 e fica em `/run/seven-root/data`. O OverlayFS combina a base e as
alterações em `/`. Arquivos pessoais, APKs, dados do Android e atualizações
persistem na terceira partição. Uma partição ausente, duplicada ou em outro
disco interrompe o boot.

O [driver APFS](https://github.com/linux-apfs/linux-apfs-rw) é experimental.
Uma gravação direta pode corromper o volume. Apenas o construtor de imagens
habilita a escrita sobre um arquivo novo em uma VM sem rede. Ele usa
`rootfs.ext2` (ext4 intermediário do Buildroot) como origem somente leitura,
remonta o destino em leitura e compara o conteúdo, os links, os proprietários,
as permissões e os atributos antes de executar o `apfsck`. Um atributo Linux
incompatível interrompe a geração da imagem. O perfil não suporta APFS
criptografado nem converte discos existentes. A ISO Live continua usando RAM.

O instalador expande apenas a partição de dados. A imagem bruta tem 512 MiB
nessa partição antes da expansão. Para usar Android, instale em um disco com
pelo menos 4 GiB livres além do tamanho da imagem e reserve espaço adicional
para os aplicativos. Dados de versões anteriores precisam de cópia de segurança
antes de uma instalação nova. Para gerar o perfil anterior com a raiz ext4,
exporte `SEVEN_ROOT_FS=ext4` antes de compilar e de testar, em outro diretório
de build.

O perfil APFS exige `busybox-static`, `e2fsprogs`, `fdisk`, `qemu-system-x86`
e suporte a linkedição estática no host. O módulo e as ferramentas APFS usam
revisões e hashes fixados em [build-apfs-tools.sh](scripts/build-apfs-tools.sh).
Depois da etapa do kernel, os testes abaixo exercitam a seleção do disco, a
cópia da raiz e dois boots com comparação byte a byte da partição APFS.

```sh
kernel="${SEVEN_BUILD_DIR:-$PWD-build}/kernel-install"
bash seven/tests/test-apfs-initramfs.sh "$kernel/apfs.ko"
bash seven/tests/test-apfs-root.sh "$kernel"
```

## Compilação

Use um checkout dedicado em Linux x86-64. A etapa do kernel recupera arquivos
ausentes da versão Linux v7.3-rc5 fixada em `build.sh` e restaura permissões
de execução de scripts. O diretório de trabalho precisa comportar os fontes e
objetos do kernel, LLVM, Clang, Mesa, Qt, WebKitGTK e Wine. As dependências de host estão
em [seven-stage](../.github/actions/seven-stage/action.yml). Em outras
distribuições, ajuste os nomes de pacotes e, se preciso, `SEVEN_GRUB_EFI_DIR`.

Para que o DVD Live também inicie em BIOS legado, instale `grub-pc-bin`
junto com `grub-efi-amd64-bin`. Se os módulos estiverem fora do caminho
padrão, defina `SEVEN_GRUB_PC_DIR` com o diretório `i386-pc`. O script
verifica as duas entradas de inicialização no catálogo El Torito. A instalação
em disco ainda precisa de UEFI. Veja o [guia do VirtualBox](docs/virtualbox.md).

Para um initramfs acima de 768 MiB, a geração da entrada BIOS compila
o módulo Linux do GRUB com o teto de endereço do kernel. O teto de 896 MiB
do carregador original impede a leitura da imagem Live de 0.3.1. A compilação
usa uma pasta temporária, as fontes com SHA-256 fixados em
`scripts/grub-live/build.sh`, GCC, binutils, make, bison, flex, m4, gettext,
dpkg-dev, patch, Python 3 e curl. Para montar sem rede, defina
`SEVEN_GRUB_ARCHIVES` com o caminho absoluto da pasta que contém os quatro
arquivos listados nesse script. O GRUB instalado na máquina permanece intacto.

Na raiz do repositório, execute

```sh
bash seven/tests/check-source.sh
bash seven/build.sh configure
JOBS=4 bash seven/build.sh
```

O destino padrão é `../Seven-OS-build`. Para mudar, exporte `SEVEN_BUILD_DIR`
com um caminho absoluto antes de iniciar. Use um diretório separado para
cada versão de toolchain e para testes de VM. `SEVEN_BUILD_ISO=0` permite
gerar apenas o kernel, os sistemas de arquivos e a imagem de disco.

A compilação por etapas usa o mesmo diretório de trabalho em todas as fases.
`kernel` pode rodar em paralelo à sequência abaixo, antes de `image`.

```sh
set -e
bash seven/build.sh kernel
for phase in base tools llvm graphics qt-tools desktop web-deps webkit wine image; do
    bash seven/build.sh "$phase"
done
```

A integração contínua guarda a saída do Buildroot entre etapas. Cada etapa
usa o mesmo caminho absoluto e, por padrão, os artefatos da mesma execução.
Para a prévia Aura, o fluxo dedicado verifica a origem e o SHA-256 dos
artefatos de kernel e Wine antes de reutilizá-los. As ferramentas
LLVM-MinGW são conferidas por SHA-256. O arquivo `image.tar.zst` contém as
imagens de validação e seus checksums. Confira também o resultado do job
`boot` antes de considerar essa imagem testada.

## Inicialização e validação

- `bash seven/run-qemu-uefi.sh` inicia o disco GPT com OVMF em modo temporário.
  As alterações desse teste são descartadas ao fechar a VM.
- `bash seven/run-qemu.sh --serial` usa diretamente o kernel e o initramfs
  para diagnóstico. Esse comando não verifica o GRUB.
- Em VMs com vídeo VirtIO, os cinco aplicativos Qt usam renderização por
  software e enviam os quadros ao compositor Wayland por memória compartilhada.
  O compositor continua usando EGLFS. Definir `QSG_RHI_BACKEND=opengl` ao
  iniciar um aplicativo permite testar a aceleração do cliente.
- `bash seven/tests/test-seven-browser.sh` compila o navegador e verifica
  endereços, perfil, abas e janela privada. Com namespaces de usuário
  disponíveis, o teste também navega em um servidor HTTP local sob isolamento.
- `bash seven/tests/test-seven-desktop.sh` usa Qt 6 com Wayland Compositor,
  Qt Quick, Test, D-Bus, Network e os plugins de imagem SVG e JPEG.
  O CI usa Qt 6.8 e renderização sem tela. Verifica os primeiros quadros
  dos cinco aplicativos, o menu em dois tamanhos, o teclado, a troca de
  tema, a sincronização entre processos, a biblioteca de jogos e o controle
  de dispositivos com comandos de teste isolados.
- Para validar as mídias em QEMU, compile com `SEVEN_VALIDATE_VM=1` e
  execute `bash seven/tests/test-boot.sh` com o mesmo `SEVEN_BUILD_DIR`.
  A VM recebe 6 GiB de RAM. O modo Live extrai a raiz em RAM e usa memória
  adicional conforme os aplicativos são abertos.
  A imagem de validação inclui um serviço de teste para a VM identificada
  por SMBIOS. O teste exige boot UEFI por NVMe e por ISO, quadro do
  compositor, socket Wayland, abertura simultânea dos cinco aplicativos
  e desligamento normal. No disco, também exige
  execução Win64 e instalação e execução Win32 via MSI. Consulte os
  [testes do Wine](windows/README.md).

- `bash seven/tests/test-live-install.sh` usa o kernel, o initramfs e a ISO
  de validação para testar o serviço D-Bus em QEMU. Ele cria um disco NVMe
  virtual vazio de 24 GiB, confere a expansão do ext4 e testa a inicialização
  UEFI da cópia instalada. O script de automação é anexado apenas ao
  initramfs de teste e não faz parte da ISO.

## Instalação e primeiro acesso

A opção padrão do GRUB continua sendo **Seven OS Live**. Para abrir o
assistente, escolha **Instalar Seven OS** no GRUB ou no Iniciar da sessão
Live. O modo de recuperação não permite usar o instalador gráfico.

1. Selecione um disco inteiro. Confira o modelo, o caminho, o número de série
   quando disponível e a capacidade. Discos em uso, a mídia de origem e
   destinos incompatíveis ficam indisponíveis.
2. **A instalação apaga todos os dados do disco escolhido.** Faça uma cópia
   de segurança. Confirme a seleção, marque a autorização, digite `APAGAR` e
   clique em **Apagar e instalar**. Não há instalação lado a lado.
3. O serviço confere novamente a identidade do disco e da mídia, valida o
   SHA-256 da imagem, grava a GPT e as partições, expande o espaço gravável e
   sincroniza. O percentual mede apenas os bytes copiados. Aguarde a conclusão
   das etapas seguintes antes de desligar ou remover a mídia.
4. Se a janela for interrompida, reabra o instalador no Iniciar para consultar
   o serviço da mesma sessão. A desconexão do cliente não cancela a gravação.
   Reinicie após a conclusão, retire o pendrive e inicie pelo disco instalado.

No primeiro acesso, o assistente oferece português do Brasil e inglês dos
Estados Unidos, teclado brasileiro ABNT2 ou americano, nome de exibição, tema e
papel de parede. O idioma muda o assistente e define a região. Há aplicativos
que continuam em português. Ao salvar o perfil, o desktop aplica o teclado e o formato
regional. Aplicativos já abertos podem precisar ser reabertos. O nome personaliza a conta local `seven` sem criar outra conta ou
alterar as credenciais. Fechar antes de salvar mantém o assistente para o
próximo acesso. As preferências e o marcador `welcome-complete` ficam em
`~/.config/seven/`.

### Verificação e diagnóstico

A ISO Live inclui `seven-os.img` e `seven-os.img.sha256`. O serviço de sistema
`seven-installer.service` executa o auxiliar como root. A interface gráfica
roda como usuário normal. No terminal de administração da sessão Live,
`seven-install --list` lista os discos e `--image-size` e `--image-layout`
consultam os metadados. A gravação exige um disco gravável, sem montagens ou
volumes ativos, com setor lógico de 512 bytes e capacidade suficiente. Uma
imagem personalizada também precisa do arquivo adjacente `.sha256`.
O checksum detecta corrupção e pressupõe uma mídia de origem confiável.

Os testes abaixo usam transporte de teste no Qt e um barramento privado no
Python. Nenhum deles grava em dispositivos. Valide a ISO em uma máquina
virtual com disco descartável antes de usar hardware físico.

```sh
bash seven/tests/test-seven-install.sh
bash seven/tests/installer-service/run.sh
cmake -S seven/package/seven-setup/files -B /tmp/seven-setup -DSEVEN_SETUP_TESTS=ON
cmake --build /tmp/seven-setup --parallel 2
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software /tmp/seven-setup/setup-check
```
