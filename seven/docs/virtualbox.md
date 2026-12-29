# Seven OS Aura no VirtualBox

## Prepare a máquina virtual

1. No Windows, abra o Gerenciador de Tarefas e confira **Desempenho → CPU → Virtualização**. Se estiver desabilitada, habilite Intel VT-x ou AMD SVM no firmware do computador e reinicie. Um erro como `VERR_VMX_MSR_ALL_VMX_DISABLED` acontece antes da leitura da ISO.
2. Confira o SHA-256 do arquivo baixado. Extraia o arquivo `.iso.xz` com 7-Zip ou `xz -dk`. Conecte o arquivo `.iso` à unidade óptica.
3. Com a VM desligada, escolha **Linux de 64 bits** e **EFI**. Deixe o Secure Boot desativado para esta prévia. O modo BIOS legado não inicia esta mídia.
4. Recomenda-se reservar **8 GiB de RAM**, **2 processadores** e **128 MB de vídeo**. Para a instalação, use um disco virtual vazio de 32 GB ou maior. O modo Live descompacta o sistema na memória e pode ficar sem espaço com 4 GiB.
5. Em **Tela**, selecione **VMSVGA** ou **VBoxVGA**. Comece com um monitor e a aceleração 3D desligada. A configuração de 7 MB pode limitar a resolução. O VirtualBox pode emitir um aviso ao selecionar a controladora antiga.
6. Inicie por **Seven OS Live**. Para instalar, escolha **Instalar Seven OS** e confira o disco de destino antes de confirmar a gravação. Depois da instalação, ejete a ISO para iniciar pelo disco.

## Diagnóstico de vídeo

O kernel inclui `vboxvideo` para VBoxVGA e `vmwgfx` para VMSVGA. A mensagem do vmwgfx sobre um hipervisor diferente do VMware, sozinha, não indica se a tela foi inicializada. Confira a saída do comando `seven-doctor` e o nome do controlador em `/sys/class/drm/card*/device/driver`.

Se o menu abrir e a tela escurecer, tente **Seven OS Live (vídeo básico)**. A opção usa o framebuffer EFI e mantém a resolução do firmware. Para fazer o mesmo por uma única inicialização no sistema instalado, pressione **E** sobre a entrada principal, acrescente `nomodeset` ao fim da linha que começa com `linux` e pressione **Ctrl+X**.

Dentro do VirtualBox, o desktop usa o Mesa por software e dispensa o plano de cursor da GPU. Isso pode reduzir o desempenho de jogos. Os drivers do kernel não incluem o pacote completo de Adicionais para Convidado. A instalação do Seven OS não altera o firmware do computador.

## Reproduzir os testes em Linux

Execute `bash seven/tests/test-virtualbox.sh /caminho/seven.iso ./resultados` como usuário comum com o VirtualBox instalado, o módulo do hospedeiro carregado e o Pillow disponível para o Python 3. O roteiro cria VMs temporárias isoladas da rede e grava os registros e as capturas de tela. Para confirmar a inicialização automaticamente, a imagem deve incluir o serviço de validação do Seven OS. O teste exige os marcos de inicialização pela porta serial e uma captura visível. Verifique os arquivos PNG para avaliar a aparência.
