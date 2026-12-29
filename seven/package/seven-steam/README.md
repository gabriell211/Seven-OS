# Steam no Seven OS

Use a sessão **seven** no sistema instalado em disco. Reserve 8 GiB livres
antes da primeira abertura e espaço adicional para jogos e versões do
Proton. A sessão Live e o modo de recuperação recusam a preparação.

Na Seven Store, procure **Steam** e confirme a instalação. A preparação baixa o lançador
oficial da Valve e as bibliotecas steam-libs-amd64 e steam-libs-i386 do
repositório estável da Valve, com tamanho e SHA-256 fixados no preparador.
A versão verificada é 1.0.0.87. O cliente atualiza seus componentes na
primeira abertura. Confira os termos da Valve antes de usar a conta.
O Seven não inclui o cliente, jogos ou credenciais. Para usar o Proton,
selecione a ferramenta de compatibilidade nas propriedades do jogo.
O nome e o ícone da Steam pertencem à Valve.

## Biblioteca de jogos

A área **Jogos** lista os jogos e demos instalados pela Steam. Selecione
um título para iniciá-lo. A loja continua responsável por preparar a Steam.
Para instalar ou remover jogos, abra o próprio cliente.

A listagem é local. O Seven lê os manifestos em `steamapps` e as bibliotecas
de `libraryfolders.vdf` dentro do perfil privado. Só aceita instalações
com ID correspondente, marca de instalação concluída e pasta em
`steamapps/common`. O cliente identifica os produtos em `appcache/appinfo.vdf`.
Quando existe um tipo, a lista aceita somente jogos e demos. Se o cache
estiver ausente, incompleto ou em formato desconhecido, o Seven consulta
o tipo no manifesto e exclui componentes conhecidos por ID e nome.
Sem dados de tipo, esse filtro pode deixar passar um utilitário desconhecido
ou ocultar um jogo com nome parecido.

O comando `seven-steam games` devolve um array JSON com `id`, `name` e
`icon` por jogo. O ícone é uma URL local ou uma string vazia quando não
estiver disponível. Sem Steam preparada, em sessão Live ou em recuperação,
o resultado é `[]`. A consulta não inicia o cliente nem faz downloads.

Use `seven-steam play ID` com um ID numérico da lista. O iniciador verifica
novamente a instalação e passa `-applaunch` à Steam dentro do Bubblewrap.
Se o cliente já estiver aberto, o utilitário de comunicação da Valve
encaminha o pedido pelo perfil compartilhado. A abertura de uma nova
sessão mantém o comando em execução até a saída da Steam.

## Compatibilidade

- Antes de abrir a Steam, conecte o controle USB ou faça o pareamento Bluetooth. A sessão recebe os dispositivos de controle identificados pelo sistema na abertura. Se conectar outro durante o uso, saia da Steam e abra novamente. Os dispositivos brutos do teclado, mouse e tela sensível ao toque ficam fora dessa seleção.
- A sessão usa os portais de área de trabalho e bibliotecas gráficas e de áudio nas duas arquiteturas. O idioma padrão é português do Brasil. A localidade en_US.UTF-8 fica disponível para programas que exigem essa configuração.
- O limite de mapeamentos virtuais por processo passa a 1.048.576 no sistema. O ajuste não reserva toda essa memória na inicialização. Somente a Steam e seus processos recebem a elevação do limite flexível de arquivos abertos, até 524.288 quando permitido.
- O Proton da Valve escolhe o mecanismo de sincronização e a tradução de gráficos. Uma configuração recomendada para um título pode piorar o funcionamento dos demais. Para testar outra versão, use **Propriedades → Compatibilidade** no próprio jogo.
- Alguns títulos online dependem de uma opção da desenvolvedora para o antitrapaça. A [documentação da Valve](https://partner.steamgames.com/doc/steamdeck/proton) descreve esses requisitos. O Seven OS mantém as proteções ativas.

Ao migrar de uma preparação anterior, instale a Steam pela Seven Store para criar o novo ambiente. Os jogos e o perfil continuam na pasta do usuário. A pasta de ambiente anterior não é apagada.

## Diagnóstico

Na sessão gráfica, execute os comandos abaixo separadamente. O primeiro
retorna 0 quando o ambiente está pronto, 1 quando precisa de instalação
ou 2 quando está indisponível. A preparação não abre o cliente.

```sh
seven-steam status
seven-steam prepare
seven-steam launch
```

Em caso de falha, confira a conexão, a data, o espaço em disco e
`journalctl -b -u seven-steam-prepare`. A preparação pode demorar em uma
conexão lenta. O comando `launch` permanece em execução enquanto a Steam
estiver aberta. Para encerrar, use **Steam → Sair**.

Se a rede exige um proxy HTTPS, o administrador deve configurar
`https_proxy` e, se necessário, `no_proxy` na seção `[Service]` de um
arquivo complementar da unidade `seven-steam-prepare.service`. O APT
usa os certificados do Seven para a conexão inicial e verifica as
assinaturas do Debian. A unidade não herda a configuração de proxy da
sessão gráfica. Essa configuração vale para o preparo do ambiente.

## Funcionamento

- O kernel do Seven já oferece emulação IA32, namespaces de usuário,
  seccomp e NTSYNC. O Buildroot continua x86-64. O pacote acrescenta
  scripts, uma regra de autorização e uma unidade de preparação.
- Apenas o início de uma unidade fixa do systemd é delegado ao usuário
  seven. O serviço não lê arquivos da conta. A [base Debian 13](https://github.com/debuerreotype/docker-debian-artifacts/tree/487d9833dca11a746bb161bf9c7d7277a17c41b3/trixie/slim)
  usa revisão, tamanho e SHA-256 fixos. O APT usa índices assinados de
  trixie e trixie-security. Pacotes e versões dependem da data da instalação.
  O lançador e as duas bibliotecas de integração da Valve vêm do
  [canal estável oficial](https://repo.steampowered.com/steam/). Os três pacotes
  são verificados pelo tamanho e pelo SHA-256 antes da instalação.
- O serviço publica a árvore em `/var/lib/seven-steam/valve-v3` somente
  depois de verificar as dependências com o verificador oficial da Valve e
  os carregadores de 32 e 64 bits. A fonte APT adicional do lançador fica
  arquivada em `steam-stable.list.disabled` dentro desta raiz. O cliente
  segue recebendo as suas atualizações diretamente da Valve.
  Para atualizar as bibliotecas, o administrador pode encerrar a Steam,
  mover essa pasta para um backup fora do diretório e refazer o preparo.
  Não há atualização automática desses pacotes. O cliente se atualiza
  separadamente.
- O cliente roda como UID 1000 via Bubblewrap, em uma raiz somente leitura,
  com D-Bus próprio e acesso à rede. O único diretório pessoal compartilhado
  para gravação é `~/.local/share/seven/steam`. Ele contém o perfil, os
  jogos e dados salvos. Inclua-o no backup do usuário.
- O Xwayland integra as janelas ao compositor do Seven.
  A pilha Mesa inclui OpenGL e Vulkan de 32 e 64 bits. A aceleração depende
  da GPU, do firmware e dos drivers carregados. A saída de áudio usa o
  servidor PulseAudio do PipeWire. O compartilhamento dos sockets da
  sessão implica confiança nos aplicativos executados.
- Drivers NVIDIA proprietários, Steam Input, VR, anticheat e jogos
  específicos ainda precisam de validação. A exposição dos controles se
  limita aos nós de joystick reconhecidos e autorizados. O suporte ao Proton depende também dos
  requisitos de cada jogo.

## Testes

Execute `python3 seven/tests/test-seven-steam.py` na raiz do repositório
para os testes sem rede. Para testar uma instalação nova na sessão gráfica,
use uma conta de teste e um disco descartável com espaço suficiente.

1. Confira que `seven-steam status` retorna 1. Execute `seven-steam prepare`
   como usuário seven e confirme que o status passa a 0.
2. Na mesma sessão, execute `python3 -I seven/tests/check-steam-runtime.py`.
   Ele verifica as bibliotecas e os dois carregadores, o diretório de perfil,
   o isolamento e a criação de outro namespace pelo Bubblewrap. Não baixa
   nem abre o cliente. O resultado esperado é `SEVEN_STEAM_RUNTIME_OK`.
3. Execute `seven-steam launch` e confirme a abertura da janela de instalação.
   Cancele o diálogo para terminar o teste sem baixar o cliente proprietário.
4. Reinicie o Seven, verifique novamente o status e repita o teste sem rede.
   Confirme também que o modo Live bloqueia a instalação.

A homologação de jogos requer outra etapa. Com autorização para instalar
o cliente, confira o áudio, teste um jogo nativo e outro com Proton, encerre
a sessão e verifique a persistência após reiniciar.
