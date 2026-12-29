# Seven OS Aura · Instalação protegida

Esta prévia é para uma máquina virtual com disco descartável. A sessão Live continua disponível. Para instalar, escolha **Instalar Seven OS** no menu UEFI. O destino será apagado por inteiro. O instalador não converte uma instalação existente e não oferece inicialização dupla. Guarde uma cópia separada dos seus arquivos antes de começar.

## Antes de instalar

1. Confira o SHA-256 do arquivo compactado e do certificado público na página da versão. Extraia a ISO com o 7-Zip ou o xz e confira também o SHA-256 da ISO extraída. Em Windows, use `Get-FileHash` no PowerShell. Confira a procedência dos valores por um canal confiável.
2. Crie uma VM Linux x86-64 com UEFI, 8 GB de memória, dois processadores, 128 MB de vídeo e um disco virtual vazio de pelo menos 32 GB. Use VMSVGA ou VBoxVGA e comece com a aceleração 3D desativada.
3. Confira se o firmware permite adicionar o certificado público `seven-db.cer` à base de assinaturas permitidas `db`. A entrega também fornece `Seven-certificado.img`, uma pequena imagem FAT de dados com o mesmo arquivo. Em firmware compatível, conecte-a como disco auxiliar, abra as configurações UEFI e procure o gerenciamento de assinaturas de Secure Boot. Adicione o certificado a `db`, mantenha as chaves já cadastradas e remova o disco auxiliar. O local do menu varia. Ele pode não existir no VirtualBox da sua máquina.
4. Se não for possível cadastrar o certificado ou se a plataforma permanecer em modo de configuração, use apenas **Seven OS Live**. Limpar as chaves de uma máquina em uso pode impedir a inicialização de outros sistemas.

## Instalação e primeira partida

- A ISO de instalação usa o menu do GRUB e requer que o Secure Boot esteja desligado durante a sessão Live. Mantenha o EFI ligado. Confira se a unidade óptica está com o arquivo `.iso` extraído. Se a VM usar BIOS antigo, só aparecerão as opções de teste e diagnóstico.
- Antes da contagem terminar, selecione **Instalar Seven OS**. Confira o nome, o tamanho e o identificador do destino. Crie a senha do volume pessoal e repita-a. Use de 12 a 128 caracteres com letras e números, sem espaços e sem acentos. O teclado de desbloqueio usa o padrão brasileiro ABNT2. A escolha de outro teclado no perfil vale para a sessão gráfica.
- Guarde a senha em local seguro. Não há senha de fábrica ou recuperação por e-mail. A caixa de confirmação e o texto **APAGAR** autorizam a gravação. Aguarde a conclusão, desligue a VM, ejete a ISO e ative o **Secure Boot** antes de iniciar pelo disco.
- A cada partida o sistema confere a base inteira antes de pedir a senha. Isso pode levar minutos. Digite a senha mesmo que os caracteres não apareçam. Ao fim de três tentativas incorretas o sistema interrompe a partida. Se a verificação da base falhar, use uma mídia de recuperação confiável e preserve o disco original. Não formate o volume pessoal para tentar recuperá-lo.

## O que fica salvo

Os arquivos e as preferências dentro da pasta pessoal ficam no volume protegido. A área gravável sobre o sistema é temporária. Ao reiniciar, os arquivos do sistema voltam à versão verificada. Isso também descarta pacotes, políticas e atualizações instalados em caminhos do sistema. Aplicativos que gravam apenas na pasta pessoal podem manter seus dados. A prévia ainda não oferece atualização persistente da base assinada.

## Limites de segurança

O firmware valida a assinatura da imagem de inicialização, que reúne o kernel, os componentes iniciais, os parâmetros e as referências de integridade. O Seven OS exige Secure Boot ativo e modo de configuração desativado. O kernel exige assinatura nos módulos. A base é lida por meio de dm-verity e conferida integralmente antes do desbloqueio.

A criptografia protege a confidencialidade do volume pessoal bloqueado. Ela não impede que alguém destrua o disco nem autentica individualmente cada arquivo pessoal. Um administrador durante uma sessão desbloqueada pode acessar dados, alterar preferências, instalar programas na pasta pessoal ou capturar informações. Mantenha o controle do firmware e da VM, das outras chaves de confiança e das cópias de segurança. Uma pessoa que controle o hipervisor ou a configuração de firmware pode substituir a cadeia de inicialização. Não há garantia contra retorno a versões antigas assinadas.
