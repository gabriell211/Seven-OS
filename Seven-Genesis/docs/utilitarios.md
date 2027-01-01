# Seven Orbit e Lixeira

Na rodada `processos-08`, os testes mediram a interface e a navegação local. Naquela versão, endereços HTTP e HTTPS exibiam a indisponibilidade da rede.

O ícone de fita violeta e rosa fica entre Arquivos e Busca. A Lixeira de vidro fica na extremidade direita do Dock. O botão para mostrar a mesa é o separador à esquerda dela. O atalho F8 tem a mesma função.

## Seven Orbit

F9 abre o navegador. Clique na barra ou comece a digitar um endereço. Enter confirma e Esc cancela a edição. As setas permitem navegar pelo histórico da janela. As [abas, o menu de três pontos e o microfone](orbit.md) funcionam na janela do Orbit. Cada aba guarda até oito entradas de histórico enquanto a janela está aberta.

**O motor Gecko completo ainda não roda no Genesis.** O Seven Orbit usa um [leitor provisório](../src/browser.rs) que reconhece um subconjunto de HTML, incluindo títulos, parágrafos, entidades e links. Exibe até 24 linhas e oito links por página. Não executa JavaScript, não aplica estilos CSS nem baixa imagens da página.

### Abrir uma página da rede

Em uma VM com [RTL8139 e RDRAND](rede-placa.md#configuração-da-vm), abra os Ajustes com F6 e confira se **Rede e Bluetooth** mostra **Ethernet · IPv4**. Volte ao navegador com F9, digite o endereço e pressione Enter. A barra completa nomes de domínio com `https://`. Para usar HTTP, escreva `http://` explicitamente. O leitor aceita respostas de até 64 KiB, incluindo os cabeçalhos. Consulte [Navegação](navegacao.md) para os requisitos de HTTPS e os limites do navegador.

### Abrir um arquivo sem rede

Para testar o conteúdo de um arquivo criado pelo usuário, abra o Terminal com F3 e digite as duas linhas abaixo.

```text
set-content ola.html <h1>Olá!</h1>
add-content ola.html <p>Minha página</p>
```

Abra o Seven Orbit e digite `arquivo:///ola.html`. O documento precisa exibir o título e o parágrafo. Também é possível usar `file:///ola.html`. A leitura de um documento da sessão respeita o limite do sistema de arquivos em RAM de 120 bytes. Páginas internas e arquivos locais funcionam em uma VM sem placa de rede.

## Lixeira

Na mesma sessão, digite `rm ola.html` no Terminal. O ícone da Lixeira passa a mostrar papéis. F10 abre os itens removidos. É possível escolher por clique ou teclas de 1 a 8 e restaurar com Enter. Para excluir definitivamente, clique em **Excluir** e confirme na tela seguinte. Em caso de conflito de nome ou ausência da pasta original, o item permanece na Lixeira.

Os itens ainda ocupam parte dos 15 nós do volume em RAM. Cada espaço admite até oito arquivos na Lixeira e até 255 bytes para os caminhos das respectivas pastas de origem. Quando falta espaço a remoção falha e o arquivo continua no lugar. O conteúdo da sessão se perde ao reiniciar. Esta Lixeira não opera sobre a mídia FAT16 de entrada nem sobre o disco pessoal de notas.

## Validação

[utility_checks.py](../tools/utility_checks.py) usa a ISO da rodada e uma VM de cada firmware, sem interface de rede. O teste visita uma página interna, volta, avança, digita um caminho com teclas do ABNT2, confere os pixels do documento depois de voltar de uma página de falha, remove e recupera o arquivo e compara o conteúdo. Também verifica cancelamento, conflito de nome, exclusão confirmada e preservação do substituto. Os arquivos de evidência ficam em `utilitarios/{bios,uefi}`. [icon_checks.py](../tools/icon_checks.py) confere as variantes de 38 pixels, os controles de janela e os atalhos nos dois temas.

Os [ensaios de rede da matriz](metodo.md#matriz-ampliada) usam servidores locais e uma rede restrita no QEMU. As capturas e os registros da serial ficam em `rede-local/{bios,uefi}` e `rede-defesa/{bios,uefi}` na pasta de saída.
