# Seven OS Developer Preview

O Seven OS combina o kernel x86-64 deste repositório com o Buildroot 2026.08,
systemd, Qt 6, Wayland, WebKitGTK e Wine 11. A Loja lista os aplicativos locais e abre
instaladores. Não há um repositório remoto de aplicativos neste projeto.

## Seven Browser

O [Seven Browser](package/seven-browser/README.md) abre links HTTP e HTTPS
por padrão. Para iniciar uma nova janela, use o menu de contexto na barra
ou pressione Ctrl+Alt+B.
As preferências do usuário no arquivo `mimeapps.list` têm prioridade.

## Aplicativos Android

Em **Arquivos**, abra um arquivo `.apk` local com dois cliques ou Enter.
Confira a origem do aplicativo e confirme a instalação. Depois que o Android
confirmar a abertura, procure o nome do arquivo sem a extensão em **Iniciar →
Todos os apps**. O atalho continua funcionando sem o arquivo original.
Também é possível abrir o mesmo APK de novo. Se o conteúdo mudou, o Seven OS
pede uma nova confirmação. O Android verifica a assinatura durante a instalação.

O Seven Android faz parte do sistema e inicia uma única máquina virtual por
usuário, com tela em modo retrato. Use o mouse para tocar e arrastar, o teclado
para digitar e a barra inferior para voltar, ir à tela inicial, ver os recentes
e ajustar o volume. Use o botão de energia para encerrar. Forçar o encerramento
pode corromper os dados do Android.

- No primeiro uso, o Seven baixa 2,34 GB do [Bliss OS 16.9.7 FOSS](https://sourceforge.net/projects/blissos-x86/files/Official/BlissOS16/FOSS/Generic/)
  ou importa `Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso` local. Só a
  imagem com o SHA-256 fixado em `AndroidImage.cpp` é aceita. Ela fica
  somente para leitura. A imagem não vem dentro da ISO do Seven OS.
- O disco de dados ext4 cresce até 8 GiB. Em uma sessão Live, selecione
  **Armazenamento** e escolha uma pasta gravável em disco Linux persistente
  antes de instalar. O Seven usa a subpasta privada `.seven-android`.
  Se as preferências da sessão forem temporárias, selecione a mesma pasta
  na próxima inicialização. Trocar de pasta troca de aparelho, sem migrar
  os dados. Sem disco, o modo Live precisa de memória adicional e perde
  aplicativos e dados ao reiniciar.
- Com KVM, a máquina usa 3 GiB de RAM, dois processadores virtuais e tela
  de 720 × 1280. Prefira habilitar a virtualização no firmware. Sem KVM, o
  sistema usa 4 GiB, quatro processadores e 480 × 854 para reduzir o custo de
  renderização. A primeira inicialização por software pode levar dezenas de
  minutos. Nos testes sem KVM, alguns serviços do Android exibiram avisos
  de falta de resposta, especialmente durante a primeira configuração.
  Aguarde a inicialização, escolha o app de tela inicial se solicitado e
  revise as permissões no próprio Android. O botão com o sol acende a tela
  em repouso. Para testar no modo Live com mais memória, use `SEVEN_QEMU_MEMORY_MIB=12288 bash seven/run-qemu.sh`
  em um host com memória suficiente.
- Prefira APKs universais ou x86_64 de fontes confiáveis. Esta edição não
  traz a Play Store. Pacotes divididos, bibliotecas exclusivas de ARM, recursos
  físicos do telefone, DRM e serviços do Google podem impedir o funcionamento.
  O Android tem acesso à rede. A integração usa ADB em portas dinâmicas de
  loopback e uma tela em socket Unix privado. Outros processos no mesmo
  computador podem conseguir acessar o ADB. Evite dados sensíveis nesta prévia.
  A atualização da imagem Android exige rever a versão e os hashes fixados.
- Para remover um app, use as configurações do Android. Se um atalho perder
  o destino, abra o APK novamente para reinstalar.

Os testes `bash seven/tests/android-info/run.sh` e
`bash seven/tests/android-ui/run.sh` exercitam a leitura de manifestos, o
tratamento de imagens, a interface e os casos de erro sem baixar o Android.
A validação completa exige abrir um APK assinado, aguardar a tela do app,
fechar o Android e reabrir o aplicativo pelo Iniciar.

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
| Super+I | Abrir Configurações |
| Super+A | Abrir os controles rápidos |
| Super+Shift+B | Abrir uma janela privada do Seven Browser |
| Alt+Tab | Alternar entre as janelas |
| Alt+F4 | Fechar o painel ou a janela em foco |

Clique no relógio da barra para abrir o calendário. Os controles rápidos
usam o NetworkManager para o rádio Wi-Fi e o WirePlumber para a saída de som.
As opções ficam inativas quando o serviço ou dispositivo está indisponível.

## Compilação

Use um checkout dedicado em Linux x86-64. A etapa do kernel recupera arquivos
ausentes da versão Linux v7.3-rc5 fixada em `build.sh` e restaura permissões
de execução de scripts. O diretório de trabalho precisa comportar os fontes e
objetos do kernel, LLVM, Clang, Mesa, Qt, WebKitGTK e Wine. As dependências de host estão
em [seven-stage](../.github/actions/seven-stage/action.yml). Em outras
distribuições, ajuste os nomes de pacotes e, se preciso, `SEVEN_GRUB_EFI_DIR`.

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
usa o mesmo caminho absoluto e os artefatos da mesma execução. As ferramentas
LLVM-MinGW são conferidas por SHA-256. O arquivo `image.tar.zst` contém as
imagens de validação e seus checksums. Confira também o resultado do job
`boot` antes de considerar essa imagem testada.

## Inicialização e validação

- `bash seven/run-qemu-uefi.sh` inicia o disco GPT com OVMF em modo temporário.
  As alterações desse teste são descartadas ao fechar a VM.
- `bash seven/run-qemu.sh --serial` usa diretamente o kernel e o initramfs
  para diagnóstico. Esse comando não verifica o GRUB.
- Em VMs com vídeo VirtIO, os quatro aplicativos Qt usam renderização por
  software e enviam os quadros ao compositor Wayland por memória compartilhada.
  O compositor continua usando EGLFS. Definir `QSG_RHI_BACKEND=opengl` ao
  iniciar um aplicativo permite testar a aceleração do cliente.
- `bash seven/tests/test-seven-browser.sh` compila o navegador e verifica
  endereços, perfil, abas e janela privada. Com namespaces de usuário
  disponíveis, o teste também navega em um servidor HTTP local sob isolamento.
- `bash seven/tests/test-seven-desktop.sh` usa Qt 6 com Wayland Compositor,
  Qt Quick, Test, D-Bus, Network e os plugins de imagem SVG e JPEG.
  O CI usa Qt 6.8 e renderização sem tela. Verifica os primeiros quadros
  dos quatro aplicativos, o menu em dois tamanhos, o teclado, a troca de
  tema, a sincronização entre processos e o controle de dispositivos com
  comandos de teste isolados.
- Para validar as mídias em QEMU, compile com `SEVEN_VALIDATE_VM=1` e
  execute `bash seven/tests/test-boot.sh` com o mesmo `SEVEN_BUILD_DIR`.
  A VM recebe 6 GiB de RAM. O modo Live extrai a raiz em RAM e usa memória
  adicional conforme os aplicativos são abertos.
  A imagem de validação inclui um serviço de teste para a VM identificada
  por SMBIOS. O teste exige boot UEFI por NVMe e por ISO, quadro do
  compositor, socket Wayland, abertura simultânea dos quatro aplicativos
  e desligamento normal. No disco, também exige
  execução Win64 e instalação e execução Win32 via MSI. Consulte os
  [testes do Wine](windows/README.md).

## Instalação

A ISO Live inclui `seven-os.img` e `seven-os.img.sha256`. O instalador deve
ser executado como root no ambiente Live. `seven-install --list` lista os
discos. A gravação exige um disco inteiro, gravável, sem montagens ou volumes
ativos, com setor lógico de 512 bytes e capacidade suficiente. Uma imagem
personalizada também precisa do arquivo adjacente `.sha256`.

**A confirmação de gravação apaga os dados do disco escolhido.** Valide a
imagem primeiro em uma máquina virtual com disco descartável. O checksum
detecta corrupção da imagem e pressupõe uma mídia de origem confiável.
