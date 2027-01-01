# Configurações do Seven Genesis

Pressione **F6** ou clique na engrenagem do Dock. O título **Configurações** identifica o painel. **Ajustes** continua sendo o nome curto na busca, no rótulo do Dock e nos registros de teste.

No modo de 1280 × 720 a janela abre em (155, 58), com 970 × 568 pixels e uma coluna de navegação de 265 pixels. Em outras resoluções a composição usa os mesmos cálculos para o desenho e os cliques. A figura do computador, os ícones e os controles vêm de código e vetores do projeto. O fundo do lago vem da imagem criada a partir da referência do usuário.

## Como usar

Clique em **Buscar ajustes** ou pressione a tecla de barra, digite parte do título e confirme com Enter. A busca aceita `aparencia` sem acento. Esc cancela a pesquisa e uma segunda pressão fecha o painel. Quando a busca está fechada, as teclas de 0 a 9 escolhem as seções na ordem da coluna.

| Seção | Ação ou informação |
| --- | --- |
| Visão geral | Abrir informações do sistema, ajustar o brilho da imagem, testar o [volume de saída](audio.md) com AC'97 e consultar o uso do espaço reservado à nota. A imagem é escurecida no compositor. Não há controle físico de retroiluminação. |
| Sistema | Versão do protótipo, firmware, relógio, resolução, bloco de notas e estado do perfil. |
| Rede e Bluetooth | Mostra a indisponibilidade das interfaces. O estado não simula nenhuma rede ou dispositivo conectado. |
| Dispositivos | Português do Brasil e teclado ABNT2 por padrão, com opção de teclado US. Identificação do mouse, vídeo, disco pessoal e saída de áudio. Clique na linha Áudio para testar o som quando houver placa compatível. |
| Aparência | Escolher o espaço, o tema, uma das sete cores, um dos quatro fundos, a transparência das barras e a posição do Dock. |
| Espaços | Alternar entre os espaços já criados na sessão. |
| Aplicativos | Abrir as oito ferramentas da mesa. |
| Acessibilidade | Alternar contraste, relógio e tema claro. |
| Privacidade e segurança | Consultar os limites de proteção do protótipo. |
| Atualizações | Conferir a versão local. Não há serviço de atualizações nem confirmação de que esta seja a versão mais recente. |

**Gabriel** vem da referência visual e é o nome de exibição do perfil de demonstração. Não existe autenticação de contas. O acesso ao perfil é local na VM. A RAM usada pelo terminal é independente do armazenamento da nota.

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
