# Montagem da edição A/B

O comando `bash seven/build.sh ab` empacota um sistema Seven x86-64 já preparado. Esta etapa mantém a compatibilidade do fluxo anterior para as imagens antigas. Não há conversão automática de uma instalação em uso.

## Entradas

- Reserve uma pasta de saída local com suporte a arquivos esparsos e arquivos maiores que 10 GiB. Não use discos físicos como saída. O empacotador monta a GPT em um arquivo regular. A pasta `images` precisa estar vazia.
- Use o kernel e os módulos da mesma compilação feita com `seven/scripts/build-kernel.sh`. Confira `kernel.config`, assinaturas dos módulos, índice do depmod e vinculação com o kernel. Use a árvore completa do commit Linux indicado em `seven/build.sh` para completar arquivos ausentes, mantendo as alterações do Seven.
- A origem deve ser uma cópia exclusiva e confiável do sistema com proprietários finais, conta seven 1000, interface gráfica, instalador Qt atualizado, serviços do Seven, Python 3, systemd, ferramentas de disco e bibliotecas de execução. O empacotador grava os arquivos da edição A/B nessa cópia. Não use a raiz do hospedeiro. Caso use fakeroot, aplique a tabela de proprietários e crie o EROFS no mesmo processo do fakeroot.
- O hospedeiro precisa de erofs-utils com Zstandard, BusyBox estático, cryptsetup e veritysetup, cpio, gzip, OpenSSL, sbsigntool, Python com pefile, ukify, systemd-boot e systemd-stub, mtools, util-linux, GRUB EFI e BIOS, xorriso e ferramentas GNU. A origem precisa também de btrfs-progs, cryptsetup, sbverify, parted e gdisk. Inclua os avisos de licença dos componentes redistribuídos.
- `SEVEN_CRYPT_ROOT` aponta para uma pasta mínima contendo apenas as ferramentas de desbloqueio e verificação, o carregador dinâmico, as bibliotecas requeridas e a tradução pt_BR do cryptsetup. Não inclua chaves privadas. Guarde a chave de assinatura fora da árvore e da saída, com modo 0600.

## Empacotamento

Substitua os caminhos abaixo pelas entradas preparadas. O certificado público precisa corresponder à chave. O firmware deve confiar nesse certificado para iniciar o disco instalado.

```sh
export SEVEN_BUILD_DIR=/montagem/seven
export SEVEN_AB_ROOT=/montagem/origem
export SEVEN_KERNEL_INSTALL=/montagem/seven/kernel-install
export SEVEN_CRYPT_ROOT=/montagem/desbloqueio
export SEVEN_VERITYSETUP=/usr/sbin/veritysetup
export SEVEN_BUSYBOX=/usr/bin/busybox
export SEVEN_SYSTEMD_BOOT=/usr/lib/systemd/boot/efi/systemd-bootx64.efi
export SEVEN_UKI_STUB=/usr/lib/systemd/boot/efi/linuxx64.efi.stub
export SEVEN_UKI_KEY=/assinatura/seven.key
export SEVEN_UKI_CERT=/assinatura/seven.pem
bash seven/build.sh ab
```

A opção `SEVEN_AB_STAGE_ONLY=1` interrompe o processo após a preparação da base, para separar a execução do fakeroot e a assinatura. Nesse caso execute depois `bash seven/scripts/build-ab-media.sh` com o mesmo ambiente. O resultado é `images/seven-os-live.iso`. A imagem interna `seven-os.img` é uma entrada do instalador. Gravá-la diretamente não cria o volume pessoal nem inicializa os subvolumes.

## Integridade e recuperação

O manifesto assinado especifica o tamanho e o SHA-256 do EROFS e de cada imagem EFI. A partição de origem começa em 513 MiB no arquivo interno. O instalador reconhece as quatro partições por tipo, identificadores e limites. O instalador passa o segredo ao cryptsetup apenas pelo descritor anônimo. O conteúdo da partição de dados é criado localmente.

A atualização valida a assinatura do manifesto, a UKI de destino, a imagem e a releitura dos dados. O gerenciador recebe por último a nova entrada com três tentativas. Em uma troca de certificado, o novo certificado precisa constar integralmente em `db` e o operador confirma sua impressão digital no console. Preserve a confiança no carregador inicial e no sistema anterior. As atualizações A/B não atualizam automaticamente o gerenciador de boot, o firmware ou suas chaves.

## Testes

- `bash seven/tests/test-ab-initramfs.sh` valida disposição, integridade, montagem e a política dos slots.
- `bash seven/tests/test-seven-install.sh` usa dispositivos simulados e recusa layouts incoerentes.
- `python3 seven/tests/test-ab-update.py` verifica o manifesto, contagem, volta à versão anterior e falhas de E/S.
- `bash seven/tests/test-ab-counter.sh` usa OVMF, QEMU, virt-fw-vars e duas UKIs de diagnóstico. Configure as variáveis `OVMF_CODE`, `OVMF_VARS` e `SEVEN_TEST_KERNEL` com o firmware Secure Boot, o modelo de variáveis e o kernel de teste. A sequência esperada é B, B, B e A.
- `bash seven/tests/test-seven-snapshots.sh` testa o protocolo de restauração com falhas simuladas.
- `python3 seven/tests/test-catalog-persistence.py` cobre a restauração de aplicativos e o tratamento de arquivos não confiáveis.
