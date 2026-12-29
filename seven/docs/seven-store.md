# Seven Store

A página Descobrir apresenta 19 aplicativos em seis categorias. O catálogo e os ícones fazem parte da imagem, por isso a pesquisa funciona sem conexão. A lista é curada. A loja não permite inserir um pacote, URL ou comando personalizado.

Para baixar um aplicativo, selecione **Instalar** e confira o nome e a origem no diálogo. A Seven Store consulta os índices assinados e calcula as dependências e o espaço disponível. Aguarde o fim da instalação. Em **Instalados**, selecione **Abrir** para iniciar o aplicativo como usuário comum. No modo Live, o conteúdo baixado é temporário.

A área **Seven OS** contém os programas que vêm com o sistema. Em **Apps Windows**, o Seven usa o Wine para instaladores locais, com verificação pelo Seven Guard. A Steam oficial da Valve aparece no destaque, na busca e na categoria Jogos. Para instalá-la, use o sistema em disco com 8 GiB livres e conexão à internet. O download das bibliotecas e do instalador da Valve é separado das outras 18 opções. Ao abrir pela primeira vez, o próprio cliente baixa atualizações e apresenta os termos da Valve. O Seven Android recebe APKs do usuário.

## Integração técnica

A imagem do Cloud usa o repositório principal de pacotes da base do sistema e seus canais de segurança e atualização. As URLs HTTPS e a chave de confiança estão no serviço. O frontend envia um identificador da lista permitida. O serviço valida a identidade local do cliente, impede instalações simultâneas e verifica o plano antes de permitir a instalação. A loja não oferece alterações de versão, remoção de pacotes, outras lojas ou a instalação de arquivos avulsos do sistema. A atualização do próprio sistema continua independente da loja.

Para preparar a árvore de montagem, compile seven-store e seven-games e execute `seven/package/seven-system-tools/install-catalog.sh` com a raiz de destino. Execute `python3 seven/tests/test-seven-catalog.py` para conferir a política. A distribuição de referência baseada em Buildroot sem gerenciador de pacotes continua com a lista de aplicativos locais.

O cliente padrão de e-mail na imagem do Cloud é o [Seven Mail oficial](https://github.com/gabriell211/Seven-Mail/releases/tag/v1.1.4). O script `seven/scripts/install-seven-mail-release.sh` recebe a pasta de destino e o pacote amd64, confere seu SHA-256 e instala o executável original e os ícones. O sistema precisa das bibliotecas GTK 3, WebKitGTK 4.1 e de integração com a bandeja. A associação de mailto e EML utiliza o atalho seven-mail.desktop.
