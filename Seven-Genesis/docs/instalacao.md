# Instalação e primeiro início do Seven Genesis

**Use somente uma máquina virtual descartável e um arquivo de disco novo.** A ISO padrão abre o instalador em português do Brasil com teclado ABNT2. A área de trabalho exige inicialização pelo disco instalado. Não há modo de uso ao vivo ou janela de terminal durante a instalação. A opção **Reparar o sistema** mostra o estado da mídia, do destino e do sistema encontrado. Com uma imagem válida e um destino GPT preparado, **Retomar instalação** leva à escolha do disco. A retomada verifica os setores já gravados. Ainda não há reparo de volumes danificados.

O perfil principal usa GPT e uma base ZFS de leitura em disco virtual de 500 MiB. O [ensaio legado de 8 MiB](#ensaio-legado-de-8-mib) usa FAT16 e tem regras próprias de persistência. O instalador mostra até dois destinos preparados do mesmo perfil. Não há suporte a discos físicos NVMe ou SATA.

## Preparar uma VM com GPT

Siga os pré-requisitos do [método de testes](metodo.md). Os comandos abaixo são executados no hospedeiro, na raiz do projeto, em uma única sessão Bash. Para a execução interativa, o QEMU precisa de saída gráfica. As [verificações automáticas](#verificações-automáticas) dispensam monitor gráfico.

```sh
set -eo pipefail
pasta=$(mktemp -d)
export GENESIS_OUT="$pasta/midia"
make iso
(cd "$GENESIS_OUT" && sha256sum -c SHA256SUMS)
python3 -B tools/personal_disk.py --gpt "$pasta/destino.raw"
```

O [preparador](../tools/personal_disk.py) cria exclusivamente um arquivo novo, com permissão de leitura e escrita para o proprietário. Recusa arquivos existentes, links no destino e caminhos em `/dev`. O arquivo esparso tem 500 MiB lógicos e dois marcadores com CRC-32 nos setores 0 e 1.024. Um disco comum de 500 MiB sem os marcadores não serve para esse ensaio. A ferramenta não instala o sistema.

O exemplo inicia pelo CD com SeaBIOS, chipset i440FX, uma CPU virtual, 128 MiB, vídeo VirtIO e rede desligada. O disco requer VirtIO Block moderno, escrita habilitada e suporte a FLUSH.

```sh
vm_genesis=("${QEMU:-qemu-system-x86_64}" -machine pc -accel tcg
    -cpu qemu64 -smp 1 -m 128 -nic none -vga none -device virtio-vga
    -drive "file=$pasta/destino.raw,if=none,id=alvo,format=raw"
    -device virtio-blk-pci,disable-legacy=on,drive=alvo)
"${vm_genesis[@]}" -cdrom "$GENESIS_OUT/seven-genesis.iso" -boot order=d
```

Para testar dois destinos, prepare mais um arquivo com `--gpt`. Antes de iniciar a VM, acrescente à lista `vm_genesis` uma segunda unidade com outro identificador e guarde a ordem dos discos.

```sh
python3 -B tools/personal_disk.py --gpt "$pasta/segundo.raw"
vm_genesis+=(-drive "file=$pasta/segundo.raw,if=none,id=outro,format=raw"
    -device virtio-blk-pci,disable-legacy=on,drive=outro)
```

### Escolher o destino e conferir a instalação

1. Escolha **Instalar o Seven OS**. A primeira tela pergunta **Onde instalar o Seven OS?**, mesmo quando há um único destino. Nenhum cartão começa selecionado.
2. Clique no disco ou use Tab e Enter. O contorno azul, a marca de seleção e o aviso indicam o destino. Com dois discos, o endereço PCI distingue as unidades virtuais de mesma capacidade. O botão **Revisar instalação** só é habilitado depois da escolha.
3. Clique em **Revisar instalação**. O título **Formatar o Disco 0?** ou **Formatar o Disco 1?** acompanha o destino. **Voltar** ou Esc retorna à seleção e remove a autorização. **Cancelar** leva ao menu. Para prosseguir, confira o número, marque a autorização e clique em **Formatar e instalar**.
4. Aguarde a conferência do destino, a cópia e a verificação. O anel acompanha os setores percorridos nas três passagens, sem reiniciar a porcentagem. A etapa de gravação não admite cancelamento.
5. Após a confirmação de que a instalação terminou, escolha **Desligar**. Depois que o QEMU encerrar, inicie pelo mesmo arquivo, sem a ISO. Se o CD continuar em primeiro lugar na ordem de inicialização, o instalador voltará a aparecer.

```sh
"${vm_genesis[@]}" -boot order=c
```

Se instalou no segundo disco, selecione-o na ordem de boot da VM ou conecte apenas esse destino ao reiniciar. Um disco de teste ainda vazio pode continuar conectado. Se duas instalações do mesmo tipo estiverem conectadas, o Genesis bloqueia a abertura da sessão por segurança. Desligue a VM e mantenha apenas o disco de sistema desejado.

A [tabela de partições](zfs.md#organização-do-disco) continua disponível na documentação técnica. As reservas para resgate, Seven B e dados ainda não implementam recuperação completa, atualização A/B ou armazenamento de documentos.

### Primeiro início

O [assistente](../src/welcome.rs) aparece quando a inicialização vem da instalação GPT reconhecida, a base está íntegra e o diário de ajustes marcado está vazio e gravável. Use o mouse ou avance com Enter. Esc fecha o menu aberto ou retorna à etapa anterior e preserva as escolhas.

1. Em **Olá**, escolha **Começar**.
2. Em **Primeiro acesso**, digite um nome ou apelido de até 24 caracteres. O avatar usa a inicial desse nome. O idioma é português do Brasil e o teclado padrão é o brasileiro ABNT2. Para escolher o teclado dos Estados Unidos, use Tab para chegar a **Teclado**, Enter para abrir, as setas para escolher e Enter para confirmar. O foco retorna ao nome. Com o cursor no nome, Enter avança.
3. Crie e confirme um PIN de quatro dígitos. O teclado numérico também funciona. Zero inicial é válido. Use Tab ou Enter para ir à confirmação. Se os valores divergirem, preencha os dois campos novamente.
4. Em **Acessibilidade**, escolha o contraste padrão ou alto. Nesta etapa e em **Aparência**, Tab ou Espaço alternam as opções.
5. Em **Aparência**, selecione Escuro, Claro ou Automático. A seleção inicial vale para todos os espaços.
6. Confira o resumo e clique em **Concluir**. A gravação das escolhas só começa nessa confirmação. Se falhar, o assistente mantém o resumo e oferece nova tentativa. Após o sucesso, a área de trabalho abre e o próximo início restaura os ajustes.

**O apelido fica salvo em texto simples no disco.** Use um apelido que possa ser lido por outra pessoa com acesso à mídia. O sistema usa o nome em Configurações e no Seven Orbit. O PIN é obrigatório para entrar após o cadastro em ambos os modelos. Super + L bloqueia a tela imediatamente. Ctrl + Alt + Delete permite encerrar a sessão depois de um aviso sobre alterações não salvas. Esc cancela a saída. Depois de cinco erros, a tela aguarda 30 segundos. O contador vale até o reinício.

Se o disco instalado estiver em modo somente leitura e ainda faltar o cadastro do PIN, a sessão fica bloqueada. Reinicie a VM com o disco gravável para concluir o primeiro acesso. O mesmo vale para perfis antigos que precisam cadastrar um PIN. Um perfil já cadastrado continua aceitando o PIN em modo somente leitura.

O PIN protege apenas a interface local. Quatro dígitos têm 10 mil combinações. Quem tem acesso ao disco pode copiar ou modificar os registros. O nome e os ajustes permanecem legíveis. O cadastro é obrigatório também no ensaio FAT16. Uma GPT sem marcador válido não libera a sessão.

## Como a instalação protege o destino de teste

O [núcleo](../src/store/deploy.rs) confere as duas tabelas GPT da imagem, exige as quatro etiquetas do pool e verifica os arquivos do catálogo um a um antes de copiar. O instalador reproduz um pool já exportado. Não cria um pool ZFS do zero nem altera os metadados do pool em uso.

| Passagem | Operação no disco virtual |
| --- | --- |
| Conferência | Lê até o último setor antes de iniciar qualquer cópia. Aceita setores vazios ou idênticos ao modelo e exige os dois marcadores. Dados divergentes interrompem a operação. |
| Cópia | Relê os lotes necessários e escreve somente trechos ausentes em setores zerados. Preserva o marcador do setor 1.024. Solicita FLUSH. |
| Verificação | Relê o conteúdo e exige igualdade com o modelo, considerando o marcador preservado e o setor 0 ainda reservado. Só então grava o MBR protetor no setor 0, solicita outro FLUSH e relê o MBR e o marcador. |

A operação trabalha em lotes de até 64 setores de 512 bytes. Uma cópia interrompida pode ser retomada **com a mesma imagem** se os dois marcadores permanecerem intactos e cada setor já gravado corresponder ao modelo. Gerar outra imagem pode mudar os identificadores GPT. A recusa de um destino divergente protege os dados existentes. Não há garantia de recuperação de uma gravação parcial de setor ou de uma queda de energia real.

### Diário de ajustes

O [diário](../src/store/settings.rs) usa duas posições de três setores cada, nos endereços lógicos 1.025 a 1.027 e 1.028 a 1.030. Ambas ficam no espaço de alinhamento anterior à primeira partição, fora do pool. O [registro de preferências](../src/personal.rs) de 136 bytes usa a assinatura `S7PREF03`. Os primeiros 40 bytes incluem assinatura e ajustes. Os próximos 48 contêm o apelido UTF-8 com preenchimento de zeros. Os 48 finais guardam um sal de 16 bytes e um verificador PBKDF2-HMAC-SHA256 de 32 bytes com 600.000 iterações. O cadastro usa a fonte de aleatoriedade do sistema. Na ausência dela, deriva o sal público do UUID e do contador da CPU. O diário não contém os quatro dígitos em texto simples. Os registros antigos de 40 e 88 bytes continuam legíveis e exigem cadastro na próxima inicialização gravável.

Cada alteração efetiva alterna a posição do registro. A rotina confere a GPT, escreve os dois setores de dados, solicita FLUSH, relê os dados, publica o cabeçalho com geração e CRC e solicita novo FLUSH. Por fim, confere o registro. O transporte autoriza apenas a próxima operação de escrita ou sincronização prevista e volta ao modo de leitura ao terminar.

| Condição ao iniciar pela GPT reconhecida | Comportamento |
| --- | --- |
| Uma primeira geração íntegra e a outra posição vazia, ou duas gerações consecutivas íntegras | Restaura a geração mais recente. Pode salvar alterações se o disco for gravável e suportar FLUSH. |
| Disco somente leitura ou sem FLUSH | Restaura um registro válido em **Só leitura**. Sem PIN cadastrado, mantém a sessão bloqueada. |
| Uma posição válida e outra com gravação incompleta ou CRC incorreto | Recupera a cópia válida em **Só leitura**, sem consertar nem sobrescrever a outra. Mudanças posteriores valem apenas para a sessão. |
| Nenhuma cópia válida em diário não vazio, gerações incompatíveis, campos inválidos ou erro de leitura | Bloqueia a entrada e registra a falha. Não interpreta os bytes como preferências confiáveis. |

O acesso ao diário depende de uma base íntegra com as duas tabelas GPT e quatro etiquetas válidas, da marca do setor 1.024 e do transporte VirtIO. Uma inicialização com leitura degradada da própria base não habilita o diário. Os CRCs ajudam a detectar corrupção acidental e não autenticam a mídia.

## Cápsula de instalação V5

O [gerador da ISO](imagem.md) fornece o núcleo em `Seven/Instalacao/Genesis.elf` e a cápsula em `Seven/Instalacao/instalar.bin`. O [carregamento](../src/boot.rs) exige quatro módulos e reserva o quarto à instalação. O Limine também entrega o arquivo executável do núcleo para que os setores inteiros do ELF sejam reutilizados.

O [empacotador V5](../tools/pack_gpt.py) combina o módulo legado V2, um mapa dos setores da GPT, um índice por grupos de 512 setores, referências de 16 bits e um dicionário de setores novos. Os setores iguais aos da V2 ou a outros já inseridos são referenciados. Os setores nulos podem ser reconstruídos sem ocupar um bloco no dicionário. O [leitor](../src/install_media.rs) verifica limites e SHA-256 sobre o cabeçalho sem o campo de resumo, a carga e o ELF. Reconstrói os setores sem manter uma segunda imagem de 500 MiB em RAM. Essa conferência não equivale a uma assinatura de origem ou a Secure Boot.

A V5 mantém a leitura de setores da V4 e compacta apenas o mapa e o índice com DEFLATE cru. O comprimento de 32 bits em ordem little-endian precede o fluxo, seguido por zeros até o limite de setor. O núcleo reserva 129 KiB uma vez na abertura da mídia para reconstruir essas duas tabelas. Os setores de dados não passam por essa alocação.

O formato admite até 3 MiB para o módulo combinado. O [teste da cápsula](../tools/check_capsule.py) aplica também um orçamento de 940 KiB para a VM com 128 MiB. Extrai o módulo e o ELF da ISO e compara com as imagens de referência os 1.024.000 setores GPT por acesso sequencial e direto, além dos 16.384 setores da V2. O arquivo `capsula.json` registra tamanho, reúso e hashes daquela montagem.

## Ensaio legado de 8 MiB

Para testar o caminho FAT16, repita o preparo em outra pasta nova trocando apenas o comando de criação do destino por este.

```sh
python3 -B tools/personal_disk.py --instalacao "$pasta/destino.raw"
```

Use os mesmos comandos QEMU e selecione **Instalar o Seven OS**. Na tela **Onde instalar o Seven OS?**, escolha o disco de 8 MiB e clique em **Revisar instalação**. Marque a autorização, clique em **Formatar e instalar**, aguarde a conclusão e desligue. Inicie de novo sem CD. O modelo legado exige o mesmo assistente com PIN. Guarda o sal e o verificador do PIN em um [perfil próprio](persistencia.md). A nota em texto simples admite até 887 bytes em UTF-8 e divide espaço com as demais preferências e sites. Arquivos do terminal permanecem temporários.

O [módulo V2](../tools/load_image.py) embutido na V5 guarda um cabeçalho de 512 bytes com identificador `GENESIS-IMAGE-V2`, tamanho, CRC-32 da imagem completa e posição e comprimento do ELF. Um mapa de 2.048 bytes identifica os setores armazenados em ordem de endereço. A reconstrução combina esses setores, os setores inteiros do ELF e zeros. O instalador exclui a região do perfil da gravação e publica o MBR por último.

## Verificações automáticas

Para uma bateria completa em uma pasta nova, execute os comandos abaixo na raiz do repositório. Os ensaios usam arquivos descartáveis, QEMU sem rede e, em UEFI, cópias privadas das variáveis do OVMF sem Secure Boot.

```sh
export GENESIS_OUT="$(mktemp -d)"
make estrutura
(cd "$GENESIS_OUT" && sha256sum -c estrutura.sha256)
```

Para repetir só a instalação GPT e o primeiro acesso após `make iso`, use a mesma pasta de saída da montagem e execute os comandos seguintes.

```sh
python3 -B tools/check_capsule.py
python3 -B tools/setup_gpt_checks.py
python3 -B tools/first_run_checks.py
python3 -B tools/dual_disks.py
python3 -B tools/first_clicks.py --energia
python3 -B tools/session_checks.py
```

- O [teste GPT](../tools/setup_gpt_checks.py) usa SeaBIOS com i440FX e 64 MiB e OVMF com Q35 e 128 MiB. Verifica seleção, retorno, cancelamento, autorização, progresso, cópia integral e retomada. Confere a recusa de um byte ocupado no fim do disco e de uma divergência em FAT32. Após instalar, inicia sem ISO com o disco em leitura e verifica o bloqueio do cadastro. O teste de primeiro acesso confere os três duplos cliques após autenticar no reinício. Resultados em `instalacao-gpt/resultados.json`.
- O [teste de primeiro início](../tools/first_run_checks.py) executa outra instalação em cada firmware e mantém aberto o mesmo arquivo temporário. Retira a ISO e verifica o assistente, o resumo, a gravação de três setores após confirmar e a restauração da aparência da mesa e de Notas no reinício. Repete a leitura com a mídia protegida e simula a interrupção da segunda geração do diário antes da publicação do cabeçalho. Resultados em `primeiro-acesso/resultados.json`.
- O [teste com dois discos](../tools/dual_disks.py) troca o destino por teclado e mouse, compara ambos os arquivos antes da autorização e verifica os contadores de escrita desde o menu. Confere o Disco 0 intacto, o conteúdo final do Disco 1 e a recusa de uma cópia divergente. Testa também o reinício sem ISO, com duas unidades e com dois clones da instalação.
- A [prova de interação](../tools/first_clicks.py) usa uma cópia anônima da GPT com o marcador de teste. Verifica os controles do primeiro acesso por mouse, a edição do apelido com teclado ABNT2, o avatar, o resumo e a gravação. A opção `--energia` inclui reinício e desligamento.
- O [ensaio legado](../tools/setup_checks.py) compara a imagem completa, reinicia duas vezes sem CD e confere a nota salva. O [ensaio de recusa](../tools/install_reject.py) verifica mídias com módulo ausente, truncado, corrompido ou duplicado.
- Os testes correlacionam hashes, registros da porta serial, capturas e contadores de E/S do QEMU. Os contadores usam a primeira tela como referência. Antes do menu, a sondagem de firmware pode reescrever o bloco inicial, inclusive mais de uma vez com dois discos em UEFI. Em mídia protegida pode haver uma tentativa recusada. A igualdade dos hashes finais não prova ausência de tentativas de escrita.
