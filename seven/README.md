# Seven OS Developer Preview

O Seven OS combina o kernel x86-64 deste repositório com o Buildroot 2026.08,
systemd, Qt 6, Wayland, WebKitGTK e Wine 11. A Loja lista os aplicativos locais e abre
instaladores. Não há um repositório remoto de aplicativos neste projeto.

## Seven Browser

O [Seven Browser](package/seven-browser/README.md) abre links HTTP e HTTPS
por padrão. Para iniciar uma nova janela, use o dock ou pressione Ctrl+Alt+B.
As preferências do usuário no arquivo `mimeapps.list` têm prioridade.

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
- `bash seven/tests/test-seven-desktop.sh` requer Qt 6.5 ou superior com
  Wayland Compositor, Qt Quick e D-Bus. Compila o compositor e os quatro
  aplicativos e verifica os primeiros quadros dos aplicativos sem tela.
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
