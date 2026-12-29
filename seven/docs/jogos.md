# Jogos no Seven OS Aura

## Abrir um jogo instalado

Pressione **Super + G** para abrir **Jogos**. A lista reúne apenas os títulos instalados pela Steam. Selecione um jogo para iniciá-lo.

Se a lista estiver vazia, abra a [Seven Store](seven-store.md), procure **Steam** e selecione **Instalar** se necessário. Use **Abrir** no cartão da Steam e instale um título pela biblioteca do cliente. Aguarde o fim da instalação e volte a **Jogos**.

Para escolher uma versão do Proton para um jogo, abra as propriedades do título no cliente da Steam e acesse **Compatibilidade**.

## Conectar o controle

Conecte o controle antes de iniciar a Steam. Se a Steam já estiver aberta, saia pelo menu do cliente e abra-a novamente pela Seven Store.

Por USB, use um cabo de dados. Se o controle só carregar, experimente outro cabo. Para usar Bluetooth, abra **Configurações → Sistema → Controles** e coloque o controle em modo de pareamento.

- **PS4** — Com o controle desligado, segure SHARE e PS até a barra de luz piscar. Procure por Wireless Controller.
- **Xbox** — Em modelos com Bluetooth, ligue o controle e mantenha o botão de pareamento pressionado até o logotipo piscar rapidamente. Os modelos que usam só o receptor proprietário não aparecem na busca Bluetooth.
- **Genéricos** — Se houver seleção de modo, escolha o modo de PC compatível com o jogo. A disposição dos botões pode variar.

Selecione **Buscar controles** ou, se o Bluetooth estiver desligado, **Ativar e buscar**. Escolha **Parear** no dispositivo correto. Confirme o código somente se reconhecer o pedido. Depois, use **Conectar** se o controle ainda estiver desconectado. A tela usa um adaptador por vez e não tem entrada de PIN legado.

## Programas do Windows

Abra o EXE ou MSI pelo gerenciador de arquivos. O mesmo iniciador do Wine atende programas de 32 e 64 bits. A imagem usa as implementações do Wine para DirectDraw, Direct3D, DirectInput, XInput, DirectSound e XAudio. Alguns jogos exigem bibliotecas adicionais do próprio instalador. Direct3D 12 depende de Vulkan e dos recursos da placa e do driver. Proteções de jogos que exigem drivers do Windows podem impedir a execução.

## Escopo da validação

- O script `seven/tests/win-smoke/components/directx/build.sh` gera executáveis PE de 32 e 64 bits. `check-exports.sh` inspeciona símbolos nas duas árvores de DLLs do Wine. Os executáveis dx-* testam o carregamento das bibliotecas e chamadas selecionadas. Os render-* fazem uma prova separada com Direct3D 11.
- A prova com Direct3D 12 cobre a serialização de uma assinatura de recursos. Não inclui a criação de um dispositivo gráfico em hardware.
- `seven/tests/gamepads-guest.py` exercita eventos virtuais de eixos e botões com SDL2 no usuário da sessão. Não substitui testes de rádio, latência, vibração, bateria ou sensores em controles físicos.
- A configuração do kernel está em `seven/configs/gamepads.config`. No pacote de montagem do Cloud, `v3/stage-pad` instala os módulos complementares, as regras de dispositivo, os serviços do BlueZ e a tela Controles da edição Aura.
