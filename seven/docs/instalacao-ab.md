# Seven OS Aura 0.4 · Guia da prévia

Esta edição permite experimentar o sistema em modo Live ou instalar em um disco inteiro. Para o primeiro teste, use uma máquina virtual com disco descartável. **Confirmar a instalação apaga todas as partições e todos os arquivos do disco escolhido.** Guarde seus arquivos em outro dispositivo antes de começar. A prévia não converte instalações antigas e não oferece inicialização dupla.

## Como iniciar no VirtualBox

1. Baixe o arquivo compactado da versão e confira o SHA-256 com `Get-FileHash` no PowerShell ou `sha256sum` no Linux. Compare também a ISO depois de extrair. Use um volume que aceite arquivos maiores que 4 GB e tenha pelo menos 12 GB livres para a extração. Os valores estão em `SHA256SUMS`. Confira a origem por um canal confiável.
2. Crie uma VM Linux de 64 bits. Comece com dois processadores, 8 GB de RAM, 128 MB de vídeo, VMSVGA ou VBoxVGA e 3D desligado. Conecte um disco virtual vazio de 32 GB ou mais. O instalador espera setores lógicos de 512 bytes.
3. Habilite **EFI** e coloque a unidade óptica antes do disco. Conecte o arquivo **.iso já extraído** à unidade óptica. A mensagem *No bootable medium found* indica que o firmware não encontrou uma mídia inicializável. Confira se a unidade aparece com o nome da ISO e se está na ordem de boot.
4. O menu da ISO usa GRUB e exige Secure Boot desligado durante o Live e a instalação. A primeira opção abre **Seven OS Live**. Para escolher o disco, selecione **Instalar Seven OS** antes do fim da contagem. No modo BIOS legado, o instalador fica indisponível.

## Antes de apagar o disco

O sistema instalado exige UEFI, Secure Boot ativo, modo de configuração desativado e o certificado público da versão registrado em `db`. Confirme que o firmware da VM aceita esse cadastro **antes** de instalar. Se o recurso estiver indisponível, use apenas o Live.

Confira o SHA-256 de `seven-db.cer`. A imagem auxiliar `Seven-certificado.img` contém o mesmo certificado em FAT. Em firmware compatível, conecte-a como disco de dados, abra o gerenciamento de chaves UEFI, adicione o certificado à lista de assinaturas permitidas `db` e retire a imagem auxiliar. Mantenha as outras chaves. A configuração depende da plataforma. Cadastrar uma chave concede confiança ao código assinado por ela. Não altere as chaves de uma máquina de uso diário para experimentar a prévia.

## Instalação e desbloqueio

Confira o nome, o tamanho e a identificação do disco. Na revisão, crie uma senha de 12 a 128 caracteres, com letras e números, sem espaços ou acentos. O desbloqueio usa teclado brasileiro **ABNT2**. O teclado escolhido no perfil vale para a sessão gráfica. Repita a senha, marque a confirmação e digite **APAGAR**. A gravação começa depois da confirmação final.

Ao terminar, desligue a VM, ejete a ISO, ative o Secure Boot e inicie pelo disco. Aguarde a verificação integral do sistema antes de digitar a senha. Os caracteres ficam ocultos. Três senhas incorretas interrompem a partida. Guarde sua senha em lugar seguro. Não há senha de fábrica nem recuperação por e-mail.

## Onde ficam os dados

| Componente | Funcionamento |
| --- | --- |
| Inicialização UEFI | Partição FAT32 de 512 MiB com o gerenciador de inicialização e imagens de boot assinadas |
| Sistema imutável | EROFS somente para leitura com dm-verity em duas partições de 4,5 GiB cada. A começa ativa e B fica reservada para atualização |
| Alterações do sistema | OverlayFS com uma camada temporária em memória. Alterações manuais do sistema são descartadas ao reiniciar |
| Arquivos e aplicativos | Btrfs no restante do disco. Os subvolumes `@home` e `@apps` ficam em `/home` e `/opt/seven-apps` |
| Pontos de restauração | Pares de snapshots de leitura em `@snapshots`, protegidos no mesmo volume |
| Proteção do volume pessoal | LUKS2 com cabeçalho padrão, AES-XTS e derivação de chave Argon2id |
| Atualizações | A/B com confirmação após a entrada da área de trabalho e alternativa automática após três partidas sem confirmação |

Ao copiar um arquivo para a pasta pessoal, a gravação passa pela proteção do volume. Uma cópia para uma unidade externa segue as configurações de segurança dessa unidade. O EROFS impede gravações diretas na base.

### Aplicativos da Seven Store

Dados e aplicativos instalados dentro da pasta pessoal persistem. Para 60 dos 71 itens do catálogo de pacotes do sistema, a loja pode guardar os identificadores e os pacotes no Btrfs e refazer a instalação em segundo plano. É necessária internet para validar os índices assinados. A loja tenta novamente se a rede estiver indisponível. O cache tem limite de 2 GiB e reserva pelo menos 512 MiB de espaço livre. Planos que substituem a base ou instalam componentes privilegiados podem ser recusados.

ADB, Android SDK, AnyDesk, Brave, Chrome, Docker, Podman, PostgreSQL, Redis, TeamViewer e VS Code precisam de reinstalação manual pela loja após a reinicialização. Dados gravados em diretórios temporários como `/var` ou em caminhos de sistema fora dos subvolumes persistentes podem se perder. A prévia não é indicada para bancos de dados ou serviços de produção.

## Manutenção

Depois de desbloquear o volume, pressione **M** quando aparecer o aviso de manutenção. O aviso dura quatro segundos. **Enter** continua a inicialização. O console permite criar e listar pontos de restauração, aplicar uma atualização assinada e voltar à versão anterior. A opção **0** abre a área de trabalho.

- Para restaurar arquivos, inicie pela ISO verificada e escolha **Recuperação do Seven OS**. Deixe conectado somente o disco do Seven OS a recuperar. Siga as instruções para desbloqueá-lo, listar os pontos e confirmar o identificador. A restauração preserva os originais. Se houver interrupção, repita a operação com o mesmo identificador. Os dois snapshots são consecutivos e não incluem subvolumes aninhados. Eles compartilham o disco com os dados, portanto mantenha também um backup externo.
- Para atualizar, inicie pelo disco instalado com Secure Boot ativo, abra a manutenção e conecte uma ISO A/B compatível à primeira unidade óptica. Selecione **Aplicar atualização assinada**. A versão nova vai para a partição inativa. Ejete a mídia antes de reiniciar. Se a chave mudar, registre o novo certificado em `db` preservando o anterior e confirme o SHA-256 do certificado publicado por um canal confiável. A chave privada não faz parte da distribuição.
- O sistema tenta iniciar a atualização até três vezes. Uma inicialização bem-sucedida exige o serviço gráfico ativo, o socket da sessão e as duas montagens pessoais. Se a máquina desligar antes disso, ligue novamente para a próxima tentativa. Depois das três tentativas sem confirmação, a próxima partida prioriza a versão anterior. Erros de senha e interrupções de energia também consomem tentativas. A opção **Voltar ao sistema anterior** requer uma versão anterior confirmada e usa o mesmo período de teste.
- A reversão do sistema mantém os arquivos pessoais atuais. Restaurar um ponto do Btrfs altera arquivos e aplicativos, preservando a versão do sistema.

## Limites

A cadeia de confiança da instalação depende do firmware, do hipervisor, das chaves cadastradas e da procedência da ISO. O Live verifica os blocos EROFS que lê, mas a ISO inteira precisa ser conferida externamente. Um administrador com o volume desbloqueado ainda pode ler e modificar arquivos pessoais, capturar informações ou destruir dados. Quem controla o firmware pode substituir chaves. A proteção não impede apagamento, corrupção deliberada ou retorno a versões antigas que continuem assinadas. Os snapshots não substituem cópias fora da máquina.
