# Seven Browser

O navegador de fábrica do Seven OS usa GTK 3 e a API 4.1 do WebKitGTK.
O desktop abre o aplicativo em Wayland. A tela inicial usa o relógio local,
a fonte Cantarell e uma paisagem incluída no pacote. O navegador só envia
a busca ao provedor escolhido quando você confirma o texto.

## Uso

- Use a estrela para salvar a página atual. O painel de favoritos também permite remover páginas.
- Em **Personalizar**, escolha Google, DuckDuckGo ou Bing. A seleção inicial é Google.
  Você pode ocultar o relógio e os atalhos ou escurecer a paisagem.
- Escolha **Adicionar** para criar um atalho. Clique com o botão direito para editar ou remover.
- Endereços sem protocolo usam HTTPS. Para servidores locais em localhost, 127.0.0.1 ou [::1], o padrão é HTTP.
- Antes de salvar um download, confirme o nome e o destino. Arquivos baixados permanecem no disco, inclusive em janelas privadas.

| Atalho | Ação |
| --- | --- |
| Ctrl+Alt+B | Abrir o navegador no desktop Seven |
| Ctrl+L | Selecionar a barra de endereços |
| Ctrl+T, Ctrl+W | Abrir ou fechar uma aba |
| Ctrl+Shift+T | Reabrir o último endereço fechado na janela normal |
| Ctrl+Tab, Ctrl+Shift+Tab | Próxima aba ou anterior |
| Ctrl+1 a Ctrl+8, Ctrl+9 | Selecionar aba por posição ou ir à última |
| Ctrl+N, Ctrl+Shift+N | Nova janela ou janela privada |
| Ctrl+Shift+G | Abrir o Seven Guard |
| Ctrl+D, Ctrl+B | Alternar o favorito ou abrir os favoritos |
| Ctrl+H, Ctrl+J | Consultar histórico ou downloads |
| Ctrl+F | Procurar na página |
| Ctrl+R, F5 | Recarregar |
| Ctrl++, Ctrl+-, Ctrl+0 | Ampliar, reduzir ou restaurar zoom |
| Alt+←, Alt+→ | Voltar ou avançar |
| F11 | Alternar tela cheia se o compositor permitir |

## Seven Guard no navegador

Clique no escudo ao lado da barra de endereços, escolha **Seven Guard** no menu
ou pressione **Ctrl+Shift+G**. O painel mostra os bloqueios da aba atual até
99 e indica 99+ a partir do centésimo. Fechar a aba descarta o contador.

- **Bloquear rastreadores** vem ativado. A lista local em `files/src/guard.cpp`
  inclui domínios conhecidos e seus subdomínios. A lista é atualizada com o
  pacote. Desligar esta opção preserva a prevenção de rastreamento do WebKit.
- O painel mostra bloqueios por categoria. É possível conceder exceção de
  rastreamento a um host exato. O bloqueio manual e o modo HTTPS continuam
  valendo. O sinal de privacidade global `Sec-GPC: 1` expressa a preferência
  do usuário aos sites HTTP e HTTPS. A resposta depende de cada site.
- Um clique em um link de e-mail abre o aplicativo padrão para revisão.
  Redirecionamentos automáticos para o aplicativo são recusados.
- **Somente HTTPS** recusa solicitações HTTP, inclusive em redes locais e
  localhost. Vem desligado para permitir serviços locais. Endereços públicos
  digitados sem protocolo já usam HTTPS por padrão.
- Em **Domínios bloqueados**, informe um domínio sem protocolo, caminho ou porta,
  como `exemplo.com`, e clique em **Bloquear**. A regra abrange também os
  subdomínios. Endereços IP são tratados individualmente. Use o × para remover
  a regra. Há espaço para 128 entradas no perfil.

As alterações valem para novas solicitações de todas as janelas. Uma janela
privada usa as mesmas regras e só permite consulta. Recarregue a página para
testar as mudanças. Recursos já baixados e conexões abertas podem continuar
em uso. Bloquear certos serviços pode afetar o funcionamento de alguns sites.

A extensão nativa `seven-guard.so` avalia as solicitações HTTP e HTTPS de páginas
que o WebKit apresenta ao sinal `send-request`, incluindo scripts, imagens e
redirecionamentos. A interface também verifica os destinos de navegação. O
contador registra decisões de bloqueio, não rastreadores únicos. O filtro não
intercepta certificados nem envia endereços a um serviço de reputação. Outros
aplicativos, consultas DNS e protocolos fora dessas solicitações não são
controlados pelo módulo do navegador.

## Perfil e integração

A configuração fica em `$XDG_CONFIG_HOME/seven-browser/perfil.ini`, normalmente
`~/.config/seven-browser/perfil.ini`. O histórico guarda até 300 endereços
distintos. A opção **Limpar histórico** apaga a lista de endereços. Os cookies
e dados dos sites têm armazenamento separado. A janela privada usa um contexto
efêmero, permite consultar os favoritos e mantém o histórico fora do perfil.
O navegador solicita isolamento de processos e prevenção de rastreamento ao WebKit.
A política de TLS rejeita certificados inválidos.

O registro `seven-browser.desktop` recebe um endereço HTTP ou HTTPS por chamada.
O pacote inclui `xdg-open` para esse fluxo e respeita a preferência definida
pelo usuário no GIO. O navegador também pode ser iniciado pelo terminal.

```sh
seven-browser
seven-browser --new-window https://example.org/
seven-browser --private
```

## Testes e limites

Execute `bash seven/tests/test-seven-browser.sh` na raiz do projeto em um host
Linux com as dependências do job `browser-test`. O script cria um perfil
temporário e usa Xvfb. Se o host impedir a criação de namespaces por Bubblewrap,
a parte de navegação em localhost é marcada como ignorada. Com isolamento
disponível, o teste permite um script local, inclui o domínio na lista pelo
painel e verifica que novos scripts e redirecionamentos bloqueados deixam
de alcançar o servidor, inclusive na janela privada.

O Seven OS usa o WebKitGTK fornecido pelo Buildroot 2026.08. O pacote desativa
WebRTC e geolocalização. A reprodução de mídia depende dos codecs do GStreamer
e serviços que exigem DRM precisam de validação separada. As atualizações do
motor chegam pela recompilação da imagem do sistema.
