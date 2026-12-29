# Inicialização autenticada do Seven OS instalado

A imagem unificada de inicialização (UKI) contém o carregador EFI do systemd, o kernel x86-64, o sistema inicial em CPIO e a linha de comando. O firmware precisa reconhecer o certificado do assinante na base de confiança `db` antes de iniciar a UKI. O proprietário controla essa decisão.

## Compilar a mídia de instalação protegida

Use uma árvore de compilação exclusiva, sem artefatos de uma edição anterior. A partir da raiz do repositório, forneça caminhos absolutos para uma cópia mínima das ferramentas de criptografia do sistema inicial, o `veritysetup` da máquina de compilação e o par de assinatura descrito abaixo. A chave privada deve pertencer à conta da compilação, com acesso somente pelo dono. Mantenha-a fora de todas essas árvores.

```sh
export SEVEN_BUILD_DIR=/caminho/para/compilacao-protegida
export SEVEN_PROTECTED=1 SEVEN_ROOT_FS=apfs
export SEVEN_CRYPT_ROOT=/caminho/para/dependencias-do-initramfs
export SEVEN_VERITYSETUP=/usr/sbin/veritysetup
export SEVEN_UKI_KEY=/caminho/privado/assinante.pem
export SEVEN_UKI_CERT=/caminho/publico/assinante.crt
bash seven/build.sh all
```

`SEVEN_CRYPT_ROOT` deve conter os executáveis x86-64 `usr/sbin/cryptsetup` e `usr/sbin/veritysetup`, suas dependências em `lib/x86_64-linux-gnu` e o carregador `lib64/ld-linux-x86-64.so.2`. Use uma árvore confiável, mínima e independente, com links relativos que permaneçam dentro dela. A ferramenta do host deve aceitar `--root-hash-file`. Também são necessários BusyBox estático, as ferramentas usuais de construção do Seven OS e os utilitários de assinatura.

O Buildroot habilita `cryptsetup` com Argon2 e OpenSSL e mantém as ferramentas ext4. A montagem exige `etc/seven/encrypted-install`, `cryptsetup` e `mkfs.ext4` tanto no sistema de destino quanto no CPIO Live em gzip. O processo mede a partição APFS final e incorpora a árvore e a raiz de confiança do dm-verity à UKI. Em seguida, verifica os identificadores GPT e o resumo da partição gravada, e compara o único arquivo da ESP instalada, `EFI/BOOT/BOOTX64.EFI`, com a UKI assinada. O marcador `SEVEN_PROTECTED_DISK_OK` confirma essas verificações.

A pasta `$SEVEN_BUILD_DIR/images` recebe `seven-db.cer`, `seven-os.img` e, com a criação de ISO habilitada, `seven-os-live.iso`. O certificado público fica separado da ESP. A sessão Live conserva o GRUB e precisa de uma fonte de confiança independente. Verifique a procedência da ISO e do certificado antes de usar o instalador ou digitar uma senha.

**Instale pela sessão Live.** A imagem `seven-os.img` contém uma terceira partição ext4 vazia como modelo. Durante a instalação, a sessão Live expande essa partição, cria o volume LUKS2 com a senha do proprietário e formata o ext4 interno. Gravar somente o modelo bruto deixa o volume pessoal sem LUKS2 e impede a inicialização protegida. Antes do primeiro boot instalado, confirme a matrícula do certificado em `db`, Secure Boot ativo e o firmware fora de Setup Mode.

O teste local `bash seven/tests/test-seven-uki-image.sh` usa `genimage`, `sfdisk`, `dosfstools`, `mtools`, `e2fsprogs`, Python 3, gzip e cpio. Ele cria partições pequenas em arquivos temporários, com substitutos para a cópia APFS e a assinatura. O ensaio de firmware ao final deste guia cobre a assinatura real separadamente.

## Criar uma UKI

Use um computador de assinatura confiável. Em Debian 13, os pacotes `systemd-boot-efi`, `systemd-ukify`, `python3-pefile`, `python3-zstandard`, `sbsigntool` e `openssl` fornecem as ferramentas. A variável `SEVEN_UKI_STUB` aceita o caminho de um `linuxx64.efi.stub` de procedência verificada. O padrão fica em `/usr/lib/systemd/boot/efi`.

O proprietário fornece a chave privada de assinatura e o certificado X.509 correspondente em PEM. Use arquivos diferentes para a identidade da plataforma, a administração de chaves e a assinatura do Seven OS. Guarde a chave privada fora do repositório, da imagem, da partição EFI e de qualquer mídia de instalação. Restrinja o acesso à conta que executa a assinatura. Nunca inclua uma chave de ensaio na distribuição.

A partir da raiz do projeto, defina `KERNEL` e `INITRD` com os artefatos da mesma compilação e `CHAVE` e `CERTIFICADO` com os caminhos do par de assinatura. O CPIO em gzip deve conter uma única cópia de `lib/seven-apfs.cmdline` com uma linha ASCII terminada por LF. O gerador produz dois arquivos novos. Use uma pasta privada fora da montagem EFI.

```sh
umask 077
saida=$(mktemp -d)
bash seven/scripts/seven-uki.sh "$KERNEL" "$INITRD" "$CHAVE" "$CERTIFICADO" \
    "$saida/BOOTX64.EFI" "$saida/seven-db.cer"
sbverify --cert "$CERTIFICADO" "$saida/BOOTX64.EFI"
openssl x509 -inform DER -in "$saida/seven-db.cer" -noout -fingerprint -sha256
```

Antes de publicar, verifique se o kernel, o sistema inicial e o resumo da partição protegida pertencem à imagem final. Instale o EFI assinado no caminho de inicialização da imagem de destino, por exemplo `EFI/BOOT/BOOTX64.EFI` numa ESP exclusiva do Seven OS. Preserve os carregadores dos demais sistemas. A assinatura precisa ser refeita após qualquer alteração. Uma UKI do sistema instalado não autentica por si só a sessão Live, a mídia de instalação ou todos os arquivos de dados persistentes.

## Registrar o certificado público

Confira a impressão SHA-256 de `seven-db.cer` por um canal independente, antes da matrícula. Leve somente o certificado público em uma mídia FAT. No firmware que aceite a administração de chaves pelo proprietário, use o recurso de **acrescentar** um certificado X.509 à base `db`, mantendo os certificados existentes e a lista de revogações `dbx`. Preserve a chave de plataforma `PK` e as chaves de atualização `KEK`. Se o equipamento exigir uma atualização autorizada por uma KEK, solicite-a ao administrador. Mantenha uma mídia de recuperação confiável.

### VirtualBox

O [manual oficial da versão 7.2.24, seção 15.34](https://download.virtualbox.org/virtualbox/7.2.24/UserManual.pdf) descreve os comandos disponíveis em `VBoxManage modifynvram`. Confirme os recursos na versão instalada. As consultas abaixo são somente de leitura.

```sh
VBoxManage --version
VBoxManage help modifynvram
VBoxManage modifynvram "$VM" listvars
```

Em uma VM descartável com EFI64, verifique se o menu do firmware oferece **Device Manager → Secure Boot Configuration → Custom Secure Boot Options → db Options → Enroll Signature**. Quando disponível, selecione a importação de arquivo, escolha o certificado DER e confirme a adição à `db`. Mantenha Secure Boot ativo e valide o resultado dentro da VM. Os nomes e a existência do menu variam com a versão do firmware.

A interface documentada no VirtualBox 7.2.24 não fornece um subcomando dedicado para acrescentar certificados arbitrários à `db`. Registrar uma PK ou as assinaturas padrão da Microsoft tem outra finalidade. Uma MOK depende do carregador shim e não autoriza diretamente esta UKI. Evite `inituefivarstore`, que remove o armazenamento atual. Também não forneça o arquivo DER bruto a `changevar`, que substitui a variável inteira. Se faltar a opção de importação na interface, use um firmware que suporte a operação, como OVMF com uma cópia privada das variáveis para ensaio. A matrícula no VirtualBox ainda precisa de validação nessa plataforma.

## Ensaio isolado de duas chaves no OVMF

O script requer Linux, OpenSSL, BusyBox estático, cpio, ferramentas de assinatura, `python3-virt-firmware`, QEMU, OVMF e mtools. Aponte `KERNEL_INSTALL` para a pasta de compilação com `seven-kernel`, `kernel.config` e, se necessário, o módulo `efivarfs.ko` correspondente. Use um diretório `/dev/shm` em tmpfs. As variáveis `OVMF_CODE` e `OVMF_VARS` podem apontar para o firmware Secure Boot e o modelo vazio de variáveis da mesma versão.

```sh
bash seven/tests/test-seven-uki.sh "$KERNEL_INSTALL" --build-only
bash seven/tests/test-seven-uki.sh "$KERNEL_INSTALL"
```

O ensaio cria duas chaves independentes de assinatura, A e B. Uma terceira chave descartável administra a plataforma das VMs de laboratório. Duas cópias privadas do modelo de variáveis recebem, respectivamente, somente A e somente B em `db`. Nenhuma chave do firmware real é lida ou alterada. Os arquivos de ensaio são apagados ao sair.

As duas VMs recebem a mesma ordem de boot, A antes de B. Na segunda, o firmware precisa recusar A e iniciar B. O sistema inicial confere os valores reais `SecureBoot=1` e `SetupMode=0` e compara toda a linha recebida em `/proc/cmdline` com a incorporada ao CPIO. O marcador final `SEVEN_UKI_OVMF_OK` confirma o ensaio com o kernel escolhido e um sistema inicial de teste. A validação de APFS, LUKS e do desktop exige o teste independente da imagem final.

## Testar o desbloqueio e a integridade em uma VM

Com as mesmas dependências, `SEVEN_CRYPT_ROOT` definido e `TMPDIR` em tmpfs, execute `bash seven/tests/protected-boot/run.sh "$KERNEL_INSTALL"`. O teste usa o kernel e o sistema inicial assinados, um APFS pequeno e um volume pessoal criado dentro do convidado. O custo de derivação da senha é reduzido somente no disco descartável. O QEMU fornece as teclas físicas de uma senha sintética com números e pontuação brasileira. O teste exige que uma alteração feita no sistema desapareça ao reiniciar e que o arquivo pessoal continue presente. Também exige falha depois de três senhas incorretas e recusa de uma base alterada antes de qualquer pedido de senha.

O mapa do console é distribuído em `board/seven/apfs/abnt2.bmap`. Para recriá-lo em x86-64 com console-setup, xkb-data e kbd, use `bash seven/scripts/generate-abnt2.sh`. A montagem protegida exige o applet `loadkmap` no BusyBox estático. Para mensagens de autenticação em português, inclua na árvore isolada a localidade pt_BR.UTF-8 do mesmo sistema e o catálogo `usr/share/locale/pt_BR/LC_MESSAGES/cryptsetup.mo`.
