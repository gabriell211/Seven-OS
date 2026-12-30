# Seven Store

A página Descobrir apresenta 75 aplicativos em sete categorias. O catálogo e os ícones fazem parte da imagem, por isso a pesquisa funciona sem conexão. A lista é curada. A loja não permite inserir um pacote, URL ou comando personalizado.

Para baixar um aplicativo, clique uma vez em **Instalar**. A instalação começa sem uma segunda confirmação. A Seven Store consulta os índices assinados e calcula as dependências e o espaço disponível. A consulta automática mantém o último catálogo disponível quando o espaço é insuficiente. O aviso de memória ou espaço aparece somente se você tentar instalar ou atualizar um aplicativo que não cabe. Aguarde o fim da instalação. Em **Instalados**, selecione **Abrir** para iniciar o aplicativo como usuário comum. No modo Live, o conteúdo baixado é temporário.

Durante o download, o painel mostra o progresso ao redor do ícone e o tamanho total da etapa quando disponível. Algumas etapas, como o cálculo das dependências, não têm porcentagem. **Cancelar** interrompe a operação antes de começar a gravação dos pacotes. Depois desse ponto, deixe a instalação terminar. Se quiser iniciar o aplicativo assim que estiver pronto, ative **Abrir automaticamente ao concluir**. A opção começa desligada em cada instalação.

A Seven Store procura atualizações automaticamente em segundo plano enquanto estiver aberta. Se a conexão cair, a loja tenta novamente e mantém os aplicativos instalados disponíveis para uso. Os dados das versões expiram em até seis horas ou antes, se os índices assinados perderem a validade. A consulta não instala atualizações por conta própria.

**Atualizar** aparece quando o servidor oferece uma versão mais nova para um aplicativo instalado. Cada aplicativo tem um único botão. Clique em **Atualizar** para iniciar a atualização. A loja verifica de novo antes de instalar e passa a exibir **Abrir** após confirmar a nova versão. Sem confirmação de uma versão mais nova, o app instalado continua disponível. A Steam cuida das próprias atualizações na abertura. Os programas integrados do Seven OS acompanham as versões do sistema.

A área **Seven OS** contém os programas que vêm com o sistema. Abra arquivos EXE e MSI diretamente em **Arquivos**. O Seven Guard verifica o programa antes de o Wine iniciar. Para instalar um aplicativo Android, abra um APK local de origem confiável em **Arquivos**. Um aviso com um arco de progresso acompanha a verificação rápida do APK. O suporte ao Android funciona em segundo plano.

## Atalhos na área de trabalho

Quando a instalação termina, a Seven Store cria um atalho para o aplicativo escolhido, inclusive para a Steam. Clique no ícone para abrir o aplicativo. Pelo menu do botão direito, você pode renomear o atalho ou movê-lo para a lixeira sem desinstalar o programa. Uma atualização mantém os atalhos existentes e respeita os que você apagou.

Se você ocultou os ícones, os novos atalhos também ficam ocultos. Para vê-los, clique com o botão direito na área de trabalho e escolha **Exibir → Mostrar ícones**.

## Steam e jogos instalados

Na Seven Store, procure **Steam** na busca, nos destaques ou na categoria **Jogos**. Para instalar o cliente oficial da Valve, use o Seven instalado em disco, com conexão à internet e 8 GiB livres além do espaço dos jogos.

Selecione **Instalar**. A loja confere o espaço disponível e baixa o instalador e as bibliotecas de 32 e 64 bits. Quando terminar, selecione **Abrir** no cartão da Steam. Na primeira abertura, o cliente baixa atualizações e apresenta os termos da Valve.

Instale os títulos pelo cliente da Steam. O aplicativo [Jogos](jogos.md), acessível com **Super + G**, lista apenas os jogos instalados pela Steam e permite iniciá-los diretamente.

## Outros aplicativos

O **Discord** aparece em Internet. A loja instala o lançador oficial para Linux na conta atual. Abra o aplicativo com acesso à internet para concluir o download do cliente. O lançador recebe novas versões pela loja e o cliente tem seu próprio atualizador.

O **Visual Studio Code** vem do canal estável da Microsoft. Para navegar, você pode escolher **Brave** ou **Google Chrome** na categoria Internet. A integração do escudo no Seven Browser é específica desse navegador. O firewall de rede continua ativo para os demais.

**AnyDesk** e **TeamViewer** incluem serviços do fabricante que podem iniciar no momento da instalação. Escolha Instalar apenas se quiser esse recurso. O **Seven Desk** usa a edição comum de pré-lançamento para Linux publicada no [site oficial](https://seven-desk.com/). A loja valida os manifestos, a versão, o tamanho e o SHA-256 antes de instalar o AppImage na conta atual. O Seven Guard precisa liberar esse arquivo. A aplicação é executada sem acesso administrativo. Os três clientes usam uma janela X11 separada. Compartilhamento e controle da área de trabalho Wayland inteira podem estar indisponíveis. A loja não configura senhas de acesso permanente nem inicia conexões de suporte.

## Desenvolvimento

Escolha **Desenvolvimento** na barra lateral e use o filtro de tipo ou a pesquisa com **Ctrl+F**. A categoria reúne 51 ferramentas. Cada cartão instala o programa selecionado e suas dependências. Os editores gráficos abrem na própria janela. As ferramentas de linha de comando abrem no Seven Terminal com o interpretador ou exemplos de uso.

| Pesquise por | O que o cartão oferece |
| --- | --- |
| Node.js, npm ou npx | A distribuição oficial Node.js LTS para Linux x64, com npm e npx, em um só cartão |
| GCC ou G++ | O kit C e C++ com os dois compiladores, Make e bibliotecas de desenvolvimento |
| Rust | O compilador rustc e o Cargo. O formatador rustfmt também está disponível |
| Python, pip, venv ou IDLE | CPython nativo para Linux, com pip, ambientes virtuais, IDLE e cabeçalhos, em um cartão |
| Git | Cliente de terminal. O gitg oferece o histórico em uma janela |
| PostgreSQL | Servidor local e console psql |
| Docker | Docker Engine, cliente, Buildx e Compose |

O Visual Studio Code é o editor oficial da Microsoft. O [Visual Studio 2022 e o Build Tools 2022](https://learn.microsoft.com/pt-br/visualstudio/releases/2022/system-requirements) exigem Windows. Os compiladores oferecidos para o Seven produzem programas nativos para Linux por padrão.

### Python 3 para Linux

Um cartão da Seven Store instala o [CPython](https://www.python.org/), a implementação de referência do Python, com os pacotes assinados dos repositórios do sistema. A instalação reúne a biblioteca padrão, pip, venv, IDLE, Tk e os cabeçalhos de desenvolvimento. A loja também identifica atualizações dos pacotes complementares. O intérprete usado por ferramentas do Seven OS pode estar instalado antes de você escolher o pacote completo.

Clique em **Abrir** para iniciar o IDLE. Ele usa uma janela própria por meio do Xwayland. No Seven Terminal, `python` e `python3` abrem o mesmo intérprete. Para instalar bibliotecas em um projeto, crie um ambiente virtual dentro da pasta dele.

```sh
python -m venv .venv
. .venv/bin/activate
python -m pip --version
```

Use `python -m pip install nome-do-pacote` dentro desse ambiente. Para sair, digite `deactivate`. Extensões de código nativo podem exigir o cartão **C e C++**, que inclui GCC.

O cartão, o atalho e o ícone na barra de tarefas usam a imagem original do executável do Python para Windows. A Seven Store instala a versão para Linux. Python e o logotipo são marcas da Python Software Foundation.

### Node.js

A loja consulta o canal LTS 26 em nodejs.org e exige um manifesto com assinatura de lançamento válida e o SHA-256 correspondente ao pacote. O Seven Guard verifica o arquivo antes da extração. A instalação fica na conta do usuário, em `~/.local/share/seven/nodejs`. Os comandos `node`, `npm` e `npx` usam a mesma versão. Para conferir, abra um terminal novo e execute `node --version` e `npm --version`. Outros aplicativos podem exigir pacotes do sistema em /usr/bin. O cartão oficial não substitui esses arquivos.

Node.js® é uma marca registrada da OpenJS Foundation. O [ícone oficial](https://nodejs.org/en/about/branding) identifica o software disponível e não indica patrocínio ou endosso da fundação.

### Serviços locais

O PostgreSQL prepara um banco privado no primeiro clique em **Abrir**, em `~/.local/share/seven/postgresql/17`. A conexão padrão usa um socket local, sem porta TCP. Para acessar pelo terminal, use `psql -h "$HOME/.local/share/seven/postgresql" -d postgres`. Para encerrar o servidor local, use `/usr/lib/postgresql/17/bin/pg_ctl -D "$HOME/.local/share/seven/postgresql/17" -w stop`. No modo Live, os dados são temporários.

A configuração inicial do Docker Engine usa armazenamento VFS e não cria uma ponte de rede, não abre portas e não altera as regras do Seven Guard. Os contêineres ficam sem acesso externo por padrão. O armazenamento VFS faz cópias das camadas e pode ocupar mais espaço. Use `docker --version` para conferir o cliente. O acesso ao serviço, como em `sudo docker info`, pode pedir a senha administrativa. A loja não concede acesso irrestrito ao serviço. Configurações existentes são preservadas.

## Integração técnica

A Seven Store consulta os canais oficiais de [AnyDesk](https://deb.anydesk.com/), [TeamViewer](https://linux.teamviewer.com/deb/), [Microsoft](https://packages.microsoft.com/repos/code/), [Brave](https://brave-browser-apt-release.s3.brave.com/) e [Google](https://dl.google.com/linux/chrome/deb/). Cada fonte tem uma chave específica e uma lista restrita de pacotes. A consulta automática só acessa o fornecedor de um aplicativo se o pacote estiver instalado. As demais dependências vêm dos canais do sistema. Os pacotes podem incluir termos próprios, serviços e verificações de atualização dos respectivos editores.

O Discord usa o canal estável oficial para Linux x64, com HTTPS, origem restrita e validação do formato. A versão de referência tem SHA-256 fixado no código. Versões posteriores dependem da autenticidade do servidor oficial via HTTPS. O Seven Guard analisa o pacote antes da instalação e a loja extrai apenas o lançador, o atualizador, o ícone e a configuração. Esse caminho dispensa o serviço privilegiado e os scripts de pós-instalação do fornecedor.

A imagem do Cloud usa o repositório principal de pacotes da base do sistema e seus canais de segurança e atualização. As URLs HTTPS e a chave de confiança estão no serviço. O frontend envia um identificador da lista permitida. O serviço valida a identidade local do cliente, impede instalações simultâneas e verifica o plano antes de permitir a instalação. A loja recusa versões anteriores, remoção de pacotes, outras lojas e instalação de arquivos avulsos do sistema. A atualização do próprio sistema continua independente da loja.

Para preparar a árvore de montagem, compile seven-store e seven-games e execute `seven/package/seven-system-tools/install-catalog.sh` com a raiz de destino. Execute `python3 seven/tests/test-seven-catalog.py` para conferir a política. A distribuição de referência baseada em Buildroot sem gerenciador de pacotes continua com a lista de aplicativos locais.

O cliente padrão de e-mail na imagem do Cloud é o [Seven Mail oficial](https://github.com/gabriell211/Seven-Mail/releases/tag/v1.1.4). O script `seven/scripts/install-seven-mail-release.sh` recebe a pasta de destino e o pacote amd64, confere seu SHA-256 e instala o executável original e os ícones. O sistema precisa das bibliotecas GTK 3, WebKitGTK 4.1 e de integração com a bandeja. A associação de mailto e EML utiliza o atalho seven-mail.desktop.

## Janelas e senhas

Em tela cheia, a barra de tarefas fica oculta. Use **Super+F11** para entrar ou sair desse modo na janela ativa. O atalho **F11** continua disponível para o próprio aplicativo. Ao sair da tela cheia ou alternar para uma janela comum, a barra reaparece. Janelas maximizadas mantêm a barra visível.

A barra de tarefas usa os ícones da loja para as janelas do Chrome, Brave e Visual Studio Code quando o cliente não fornece um ícone próprio. As janelas que desenham seus controles podem ser minimizadas, maximizadas, restauradas ou fechadas também pelo menu da barra. A identificação do aplicativo serve apenas para apresentação.

O Seven OS Aura usa o Xwayland Satellite para integrar programas X11 à área de trabalho. As janelas do mesmo aplicativo podem ser movidas separadamente. Cada aplicativo aberto pelo lançador recebe uma conexão X11 local com autorização privada. O Seven Desk usa os próprios controles de janela. O sistema não adiciona uma barra de rolagem à direita. O conteúdo do programa pode ter sua própria rolagem.

Clique com o botão direito sobre o ícone de uma janela na barra de tarefas para minimizar, maximizar ou restaurar a janela. Se um aplicativo antigo precisar de controles extras, o mesmo menu permite mostrar ou ocultar a moldura do sistema para aquela janela.

No modo Live, um perfil vazio recebe um cofre temporário criptografado. O sistema gera a senha em memória e a descarta ao desligar. Ao instalar em disco, mantenha a senha do cofre em local seguro. O sistema pode pedir que você crie ou desbloqueie esse cofre antes de armazenar dados de contas. O Seven Mail e os navegadores podem compartilhar o cofre já desbloqueado da sessão. Senhas de sites, contas e sessões de acesso remoto continuam sob controle de cada serviço.

O Seven Desk só é instalado após conferir a integridade do arquivo e receber um resultado de análise sem detecções. Se a base de proteção ainda estiver carregando, o instalador aguarda por até dois minutos para tentar outra vez. Uma análise inconclusiva impede a instalação.

## Aplicativos .NET Framework e Visual C++

Na imagem Aura para PC, o Seven usa um ambiente do Wine para cada instalador ou executável. As bibliotecas de compatibilidade de 32 e 64 bits estão disponíveis sem download. Para aplicativos feitos com .NET Framework, a imagem inclui o [Wine Mono](https://github.com/wine-mono/wine-mono/releases/tag/wine-mono-10.4.1). A implementação cobre parte das APIs até o .NET Framework 4.8.1. Aplicativos que exigem recursos específicos da Microsoft, WPF ou versões modernas do .NET podem não funcionar.

Se o programa exigir o pacote original do Visual C++, procure o [Visual C++ Redistributable no site da Microsoft](https://learn.microsoft.com/pt-br/cpp/windows/latest-supported-vc-redist). Escolha a versão e a arquitetura pedidas pelo programa. A Seven Store não oferece nem baixa esses instaladores.

O Wine separa os ambientes dos aplicativos. Para instalar uma dependência no ambiente de um programa específico, coloque o instalador oficial dentro da pasta `drive_c` desse programa e abra-o ali. Se abrir o instalador avulso em Downloads, ele poderá ficar em um ambiente separado. Veja o [guia de aplicativos Windows](../windows/README.md#seven-aura-03).
