# Espaços da mesa

A marca **Seven OS** e o hexagrama multicolorido do Dock abrem a mesma visão de espaços que **F7**. Uma segunda ativação ou **Esc** volta à mesa anterior. Em cada cartão, a borda destacada e o ponto marcam a seleção. O painel substitui temporariamente os atalhos e as janelas. As capas são ilustrações próprias, sem captura de aplicativos privados.

| Ação no painel | Resultado |
| --- | --- |
| Clique no cartão ou teclas 1 a 5 | Muda para o espaço correspondente, se existir |
| Tab | Avança para a próxima mesa e fecha o painel |
| + ou tecla de igual | Abre um espaço novo, até cinco na sessão |
| Enter | Volta ao espaço ativo |

Pessoal, Desenvolvimento e Jogos vêm disponíveis. Desenvolvimento abre o Terminal na primeira visita. Jogos começa vazio. **F8** ou o separador à esquerda da Lixeira oculta e restaura as janelas sem encerrar a sessão. Ao sair do painel, dois cliques sobre um arquivo à direita da mesa solicitam a abertura.

O gerenciador separa as janelas, o foco, a calculadora, a busca e as sessões do Terminal, Seven Browser e Lixeira. A nota é um documento compartilhado pelo usuário. A troca de espaço é um recurso de organização de janelas. Os espaços usam o mesmo perfil de usuário. As mesas adicionais, os dados do Terminal e as posições das janelas duram até reiniciar.

O fundo do lago foi gerado para o projeto a partir da referência visual do usuário. A imagem em [PNG](../assets/lake.png) tem 1672 × 941 pixels. O comando `bash tools/lake.sh --check` recompõe a tabela RGB888 de 4.720.056 bytes com Cairo e confere o resultado. A composição em Rust usa recorte central proporcional e interpolação bilinear. As barras mostram controles implementados. O estado de teclado é real, sem simular conexão de rede, alto-falantes ou carga da bateria.

A validação usa as [provas de espaços](../tools/spaces_checks.py), os [cliques na barra](../tools/bar_checks.py) e as [capturas nos dois temas](../tools/theme_checks.py). O QEMU injeta os eventos em dispositivos PS/2 em cada VM. As capturas do painel e da área de trabalho saem diretamente do dispositivo de vídeo.
