# Seven Orbit e aplicativos da web

## Instalar e abrir um site

1. Abra o Orbit com **F9**. Digite o endereço de uma página compatível e aguarde a leitura.
2. Clique em **⋮ → Instalar página como app** ou use **Mais ferramentas**. Quando há espaço, o ícone de instalação também aparece ao lado da estrela. Confira a URL, o tipo de conexão e o destino. Pressione **Instalar**. **Esc** cancela.
3. Mostre a mesa com **F8** e dê dois cliques no ícone. Outra opção é pressionar **F1**, pesquisar pelo domínio e selecionar o aplicativo.
4. Mova a janela pela barra de título. Use os controles do sistema para minimizar, maximizar e fechar. O ícone do aplicativo no Dock restaura a janela minimizada. **Tab** também alterna entre janelas em execução.
5. Para desinstalar mesmo sem rede, abra o Orbit, clique na casinha e escolha **⋮ → Apps instalados**. Selecione o endereço, confira o destino e pressione **Remover**. Na página já registrada, o comando de instalação passa a **Desinstalar app**.

O ícone da mesa identifica o domínio. O Genesis desenha uma inicial ou um globo para endereços numéricos. A marca é gerada localmente, sem requisição de favicon. A janela usa o título recebido e identifica o domínio em um indicador sem edição. Se o documento sair da origem, o indicador mostra **Externo**. A janela não tem abas, barra de endereços ou botão de retorno ao navegador.

Cada app tem posição, foco, conteúdo, histórico e rolagem próprios. Uma segunda abertura traz a janela existente para a frente no mesmo espaço. As abas do navegador continuam disponíveis quando o app é minimizado ou fechado. Há quatro posições de aplicativos por espaço. O Dock acrescenta ícones enquanto couberem na largura da tela. Em telas estreitas, use a busca, o atalho da mesa ou **Tab**.

### Limites e segurança

O registro usa uma URL HTTP ou HTTPS de até 128 bytes sem credenciais, consulta nem fragmento. Um novo registro exige que o transporte tenha recebido o documento. A confirmação é vinculada ao endereço exibido. Até quatro URLs cabem no [perfil pessoal](persistencia.md), dependendo do tamanho da nota. Sem disco pessoal, os atalhos duram até desligar. O boot não solicita as páginas automaticamente.

O registro não baixa executáveis. A janela usa o [leitor HTML do Genesis](navegacao.md) e compartilha o transporte de rede com o Orbit. As requisições dos sites aguardam sua vez. A origem é indicada porque um link pode levar a outro domínio. Essas janelas ainda compartilham o kernel. Não há isolamento de processo, execução de JavaScript, CSS completo, manifesto de PWA, service workers, sincronização ou notificações web. Uma página que depende dessas tecnologias pode ficar incompleta. A cópia para leitura offline é um recurso separado.

## Início e navegação

A casinha e **Alt + Home** mostram a tela inicial sem criar uma aba. Ao abrir o navegador sem documentos, a faixa superior contém quatro atalhos. Ao abrir uma página, a faixa passa a mostrar as abas, sempre no topo. O fechamento da última aba recupera os atalhos.

| Ação | Teclas ou controle |
| --- | --- |
| Selecionar o endereço | Ctrl + L ou Alt + D |
| Editar e revisar | Ctrl + A, setas, Home, End, Delete e Backspace |
| Escolher uma sugestão, confirmar ou cancelar | Setas verticais, Enter e Esc |
| Criar ou fechar uma aba | Ctrl + T e Ctrl + W |
| Alternar abas | Ctrl + Tab e Ctrl + Shift + Tab |
| Acessar uma posição ou a última aba | Ctrl + 1 a Ctrl + 6 e Ctrl + 9 |
| Recarregar | Ctrl + R |
| Abrir o menu | Alt + F, Alt + E ou três pontos |
| Abrir Mais ferramentas | Chave no canto superior esquerdo ou menu |
| Acessar histórico, downloads ou favoritos | Ctrl + H, Ctrl + J e Ctrl + Shift + O |

A busca central encaminha a digitação para a barra de endereço. O primeiro resultado conserva a entrada digitada. As demais sugestões vêm de abas, páginas internas, favoritos, histórico e atalhos. As sugestões são locais. Ao confirmar uma pesquisa, o navegador gera uma URL HTTPS do DuckDuckGo com os bytes da consulta codificados. Domínios sem protocolo recebem HTTPS. A abertura do navegador e a digitação dispensam acesso à rede.

O Orbit conserva até seis abas e oito entradas de histórico por aba. Os favoritos e as quatro cópias de HTML de até 16 KiB ficam na memória do espaço. Para ver uma cópia sem rede, use **Downloads → Salvar esta página para ler offline** e selecione a entrada. O endereço começa com `orbit://salvas/`. Os links da cópia ainda podem precisar de conexão.

## Animação e voz

A marca violeta e rosa se desfaz em partículas que se cruzam e voltam ao desenho original. Clique na marca para repetir. **Personalizar → Reduzir movimento** desativa a animação. Alto contraste também impede a reprodução.

O microfone abre uma faixa de 310 × 46 px. A entrada PCM AC’97 da VM fornece os níveis das 32 barras. A captura dura até 2,5 s. O quadrado e a barra de espaço interrompem a gravação. **X**, **Esc** ou clique fora descartam a entrada. A seta e **Enter** enviam o trecho para reconhecimento local. Um resultado de menor confiança pode aparecer para edição antes de confirmar. Uma busca confirmada transmite texto ao provedor, sem enviar áudio.

O reconhecedor compara a fala com 14 expressões curtas do [conjunto de referências](../tools/voice_pack.py). **Personalizar → Ensinar pesquisa por voz** associa até oito exemplos pessoais a destinos no espaço atual, em memória. Há uma opção para apagar os exemplos. A prova usa áudio virtual. Ditado livre e microfone físico não foram validados.

## Como reproduzir

Prepare o ambiente conforme o [método](metodo.md). Use Python, Pillow, FFmpeg, QEMU com saída e entrada ALSA, firmware OVMF e o carregador do eSpeak NG para as referências sintéticas. Use uma pasta de saída nova e temporários comuns fora de /dev. Não conecte discos de uso pessoal.

```sh
python3 -m pip install --target .local/voz --no-deps --only-binary=:all: espeakng-loader==0.2.4
export PYTHONPATH="$PWD/.local/voz:$PYTHONPATH"
export GENESIS_OUT="$PWD/out/ensaio-orbit"
python3 -B tools/voice_pack.py --check
make matrix
python3 -B tools/orbit_capture.py
python3 -B tools/orbit_offline_apps.py
python3 -B tools/orbit_search_apps.py
```

Para a instalação isolada, execute `make unit iso` e depois `python3 -B tools/orbit_install_checks.py`. A rede virtual restrita entrega uma página HTML de teste. A VM BIOS cancela a primeira tentativa e verifica o disco antes de instalar. A VM UEFI retoma o perfil, abre a Documentação no navegador, mostra a mesa, abre o aplicativo, minimiza, restaura e fecha. O roteiro compara os pixels do documento e da aba preservada, confere o ícone do Dock e desinstala pelo Início. O terceiro boot em BIOS verifica a ausência do atalho e de requisições. Os roteiros de busca e remoção offline são provas adicionais.

A prova opcional de fala usa os arquivos originais listados em [voz-fontes.json](../tests/voz-fontes.json), com autor, licença e SHA-256. Coloque-os em uma pasta local indicada por AMOSTRAS. As gravações não são incorporadas à ISO. Os limiares foram ajustados com esse material, portanto os resultados não estimam a precisão em pessoas desconhecidas.

```sh
python3 -B tools/orbit_voice_human.py --amostras "$AMOSTRAS" --host
python3 -B tools/orbit_voice_human.py --amostras "$AMOSTRAS"
python3 -B tools/report.py
(cd "$GENESIS_OUT" && sha256sum -c --quiet evidencias.sha256)
```

O [teste público administrado](navegacao.md) precisa de uma compilação separada. O script de captura grava o framebuffer de uma VM BIOS em 1280 × 720, sem trilha sonora.

## Referências de interação

- [Instalação de aplicativos da web no Chrome](https://support.google.com/chrome/answer/9658361?hl=pt-BR), [integração com o sistema](https://web.dev/learn/pwa/installation) e [gerenciamento de janelas](https://web.dev/learn/pwa/windows). O Chrome documenta a instalação dentro de **Transmitir, salvar e compartilhar**. No Orbit, o comando fica diretamente no menu e em **Mais ferramentas**.
- [Página inicial no Chrome](https://support.google.com/chrome/answer/95314?hl=pt-BR), [pesquisa e endereços](https://support.google.com/chrome/answer/95440?hl=pt-BR), [atalhos](https://support.google.com/chrome/answer/157179?hl=pt-BR), [abas](https://support.google.com/chrome/answer/2391819?hl=pt-BR) e [campo de endereço do Chromium](https://www.chromium.org/user-experience/omnibox/).
- [Dados do analisador de HTML do Firefox](../third_party/gecko/README.md). O gerador confere os arquivos originais antes de extrair as 2.231 referências nomeadas. O motor Gecko completo continua pendente.
