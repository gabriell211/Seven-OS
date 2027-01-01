# Configurações do Seven Genesis

Pressione **F6** ou clique na engrenagem do Dock. O título **Configurações** identifica o painel. **Ajustes** continua sendo o nome curto na busca, no rótulo do Dock e nos registros de teste.

No modo de 1280 × 720 a janela abre em (155, 58), com 970 × 568 pixels e uma coluna de navegação de 265 pixels. Em outras resoluções a composição usa os mesmos cálculos para o desenho e os cliques. A figura do computador, os ícones e os controles vêm de código e vetores do projeto. O fundo do lago vem da imagem criada a partir da referência do usuário.

## Como usar

Clique em **Buscar ajustes** ou pressione a tecla de barra, digite parte do título e confirme com Enter. A busca aceita `aparencia` sem acento. Esc cancela a pesquisa e uma segunda pressão fecha o painel. Quando a busca está fechada, as teclas de 0 a 9 escolhem as seções na ordem da coluna.

| Seção | Ação ou informação |
| --- | --- |
| Visão geral | Abrir informações do sistema, ajustar o brilho da imagem, testar o [volume de saída](audio.md) com AC'97 e consultar o uso do espaço reservado à nota. A imagem é escurecida no compositor. Não há controle físico de retroiluminação. |
| Sistema | Versão do protótipo, firmware, relógio, resolução, bloco de notas e estado do perfil. |
| Rede e Bluetooth | Exibe o endereço IPv4, o roteador e o DNS e a placa Ethernet. A tecla D solicita a renovação por DHCP se a rede estiver livre. Bluetooth ainda indisponível. |
| Dispositivos | Português do Brasil e teclado ABNT2 por padrão, com opção de teclado US. Identificação do mouse, vídeo, disco pessoal e saída de áudio. Clique na linha Áudio para testar o som quando houver placa compatível. A tecla P abre [Impressoras e scanners](impressoras.md) com uma ficha de opções por equipamento. Abra o [Relatório do sistema](hardware.md) pela última linha ou pela tecla I. Volte pela seta ou com Esc. |
| Aparência | Escolher o espaço, o tema, uma das sete cores, um dos quatro fundos, a transparência das barras e a posição do Dock. |
| Espaços | Alternar entre os espaços já criados na sessão. |
| Aplicativos | Abrir as oito ferramentas da mesa. |
| Acessibilidade | Alternar contraste, relógio e tema claro. |
| Privacidade e segurança | Consultar os limites de proteção do protótipo. |
| Atualizações | Conferir a versão local. Não há serviço de atualizações nem confirmação de que esta seja a versão mais recente. |

Em **F6 → U**, pressione **N** para alterar o nome da conta local. Enter salva e Esc cancela. O nome pode ser lido no disco e a alteração mantém o PIN. Em instalações GPT com Seven Dados, pressione **G** para [gerenciar usuários](usuarios.md). A tecla **P** mostra as pastas da raiz pessoal. Selecione uma linha para abrir a pasta em Arquivos.

## Arquivos

Abra **F2**. A seção Aplicativos mostra a base somente para leitura. A barra lateral abre a Lixeira e oferece atalhos para **Início** (H), **Mesa**, **Documentos**, **Downloads**, **Imagens**, **Música** e **Filmes** em uma sessão cadastrada. Alternar de lugar não move os dados. Para retornar aos aplicativos use A.

- **Lista** ou **Grade** (V) muda a visualização. Espaço percorre as páginas.
- Dentro da pasta pessoal, use **Nova pasta** (N), digite o nome e confirme com Enter ou cancele com Esc. O limite é de 16 bytes, sem espaços ou barras.
- Um clique seleciona um item pessoal. Dois cliques ou Enter abrem a pasta ou uma prévia de texto. A seta de retorno ou Backspace sobe um nível.
- O Terminal e Arquivos veem a mesma árvore pessoal e navegam independentemente. A árvore cabe em 15 itens, incluindo as seis pastas iniciais. Bloquear mantém a árvore. Nas novas instalações GPT, os espaços compartilham as pastas da conta. As alterações persistem em Seven Dados. As pastas de convidados, do modo legado e de sessões sem esse pool ficam na memória. Ainda não há pastas públicas.

As referências de interação são os guias da Apple sobre [pastas pessoais](https://support.apple.com/pt-br/guide/mac-help/mchlp1143/mac), [barra lateral](https://support.apple.com/pt-br/guide/mac-help/mchl83c9e8b8/mac) e [criação de pastas](https://support.apple.com/pt-br/guide/mac-help/mh26885/mac). A implementação e os controles visuais são do Genesis.

Após `make iso`, rode `python3 -B tools/account_checks.py` e `python3 -B tools/folder_views.py` na mesma pasta de saída. O primeiro teste cria a conta, renomeia o perfil, abre a grade com o mouse, cria uma subpasta e testa o duplo clique e o retorno após reiniciar. O segundo muda apenas a resolução na configuração de vídeo de cada cópia temporária da GPT. As capturas com 800 × 600 e 1280 × 720 comparam grade e lista em temas claro e escuro. Os testes usam SeaBIOS e OVMF sem rede.

## Aparência

Selecione o espaço na parte superior. Clique em uma miniatura ou em **Ver todos**. A seleção aparece na prévia. **Salvar alterações** aplica as mudanças ao destino e grava o perfil se houver disco pessoal disponível. O atalho Ctrl + S também salva a aparência quando essa seção está ativa. Com a opção de aplicar a todos, a gravação cobre as cinco posições disponíveis, inclusive as ainda não criadas. Sem disco a mudança dura até desligar a VM.

O tema automático usa a hora do RTC. O modo claro vai de 07h00 até antes de 19h00. O atalho **T** retoma o comportamento simples do tema manual. O brilho varia de 20% a 100%. O alto contraste ignora transparências e prevalece sobre a cor escolhida. O Dock pode ocupar a posição inferior ou superior. Ao movê-lo para cima, as janelas descem para manter os títulos e os controles acessíveis.

O kernel desenha as três paisagens alternativas com aritmética inteira em [scenery.rs](../src/scenery.rs). A montagem reutiliza o mesmo algoritmo para produzir miniaturas RGB em 288 × 162. Isso evita repetir os cálculos de cada paisagem a cada movimento do ponteiro. O lago continua usando a tabela da imagem principal. A prévia usa os próprios ícones do Dock reduzidos com ponderação pela opacidade e segue o tema selecionado, inclusive no modo automático.

## Provas

- [Interação em 1280 × 720 e 800 × 600](../tools/settings_checks.py) usa cliques na coluna, pesquisa, tema, papel, destaque e restauração da mesa. A seção Sistema mostra o firmware real em cada inicialização.
- [Navegação pelas dez seções](../tools/sections_checks.py) compara as capturas, mede o brilho a 50% e confere se o contraste pode ser desativado sem mudar o restante da imagem. O teste abre a galeria com um clique, seleciona Dunas com outro e fecha a janela sem salvar. Ao reabrir, a aparência anterior deve continuar selecionada.
- [Persistência da aparência](../tools/style_disk_checks.py) aplica configurações somente em Pessoal e verifica os bytes escritos e as imagens da mesa ao trocar de BIOS para UEFI.
- [Barra superior](../tools/bar_checks.py) verifica calendário, seletor de teclado e ocultação do relógio. [Espaços](espacos.md) descreve o controle de mesas e janelas.
- [Conferência visual](../tools/settings_layout.py) lê os pixels capturados em 1280 × 720 sem importar a geometria do kernel. Confere o contorno da janela, a divisão da coluna, os dez ícones e rótulos, o realce da seção e as quatro miniaturas. Para cada rótulo, o teste compara a luminância da cor mais frequente do fundo com a do tom claro mais frequente no texto. O valor mínimo estimado mede apenas esses rótulos em tema escuro e não certifica a acessibilidade da interface.
