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
| Ctrl+D, Ctrl+B | Alternar o favorito ou abrir os favoritos |
| Ctrl+H, Ctrl+J | Consultar histórico ou downloads |
| Ctrl+F | Procurar na página |
| Ctrl+R, F5 | Recarregar |
| Ctrl++, Ctrl+-, Ctrl+0 | Ampliar, reduzir ou restaurar zoom |
| Alt+←, Alt+→ | Voltar ou avançar |
| F11 | Alternar tela cheia se o compositor permitir |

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
a parte de navegação em localhost é marcada como ignorada.

O Seven OS usa o WebKitGTK fornecido pelo Buildroot 2026.08. O pacote desativa
WebRTC e geolocalização. A reprodução de mídia depende dos codecs do GStreamer
e serviços que exigem DRM precisam de validação separada. As atualizações do
motor chegam pela recompilação da imagem do sistema.
