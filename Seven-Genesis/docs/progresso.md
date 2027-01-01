# Estado do Seven Genesis no Cloud

O Genesis continua em desenvolvimento. As provas de cada rodada ficam em pastas separadas. A imagem inicial em `out/seven-genesis.iso` foi preservada. As compilações de laboratório servem para testes locais em máquinas descartáveis.

## Mapa de formatação, marca e primeiro acesso · etapa 19

Em 31 de dezembro de 2026, o Genesis passou por **62 inicializações** de instalação e armazenamento no QEMU 10.0.13, com 31 por BIOS e 31 por UEFI. A bateria gerou 340 capturas. O manifesto `out/estrutura-19/estrutura.sha256` cobre 471 arquivos. Passaram também 332 testes Rust, os oito testes do gerador de disco, os seis do empacotador e os sete boots de regressão de `make check` em uma compilação de laboratório separada. As imagens e registros ficam no Cloud.

O [instalador](instalacao.md) exibe um disco ilustrado sobre um painel de vidro e um mapa circular proporcional à capacidade. Passar sobre uma linha destaca a fatia de inicialização, resgate, Seven A, Seven B ou dados. Os testes conferem as cinco interações e a restauração do mapa. O usuário confirma o destino na tela seguinte. Durante a gravação, a porcentagem acompanha a passagem atual do driver.

O [hexagrama](icones-build.md) tem seis cores, uma ponta de cada cor e um núcleo facetado. Os ícones são transparentes. A arte do lago foi refeita sem o algarismo central. O teste confrontou o atlas com a saída da GPU em 26 posições. O fundo ao redor da marca nas boas-vindas e na formatação continua igual ao restante da mesma linha do painel. O ensaio confere também a cor das pontas de 20 a 96 pixels.

| Passagem no Cloud | Boots | Evidência |
| --- | ---: | --- |
| GPT e retomada | 12 | Oito sessões e quatro reinícios. Cada instalação em disco preparado gravou 6.700.544 bytes. A retomada gravou 5.032.448. A recusa de conteúdo divergente preservou todos os bytes |
| Primeiro acesso | 10 | Duas instalações adicionais. Em cada firmware o mesmo arquivo foi iniciado quatro vezes sem CD. O diário recebeu 1.536 bytes só após confirmar. No reinício, a mesa e Notas mantiveram os pixels. Uma cópia válida foi recuperada em modo de leitura com o segundo registro incompleto |
| Resoluções adicionais | 8 | Menu, recuperação, reinício, escolha, mapa e cancelamento em 800 × 600 e 1280 × 720. A instalação completa usou 1024 × 768 |
| Mídia inválida e destino FAT16 | 18 | Oito recusas e dez verificações do modo anterior de 8 MiB |
| Leitor ZFS e carga | 14 | Doze verificações da GPT e duas VMs com oito páginas de três amostras repetidas. O arquivo ELF de 3 MiB exigiu 890 operações de leitura e 6.153 setores em cada abertura |

A execução inicial sob carga perdeu um clique simulado de curta duração na retomada UEFI. O ensaio PS/2 agora aguarda a confirmação do botão pelo convidado antes de soltá-lo e nunca repete o clique de instalação. Os oito cenários GPT passaram na nova execução. O ensaio BIOS em disco protegido registra uma tentativa de escrita recusada antes da primeira tela. O teste exige que o contador de falhas não aumente durante a sessão e que o arquivo inteiro permaneça igual.

| Arquivo da etapa 19 | SHA-256 |
| --- | --- |
| `genesis.elf` | `2a2f1cf505b095a97fefc01a71ca70ac725e20146befbeece3fc1a685c4bffce` |
| `seven-genesis.iso` | `9463cb6f49cc1344b26cd8bae6645a0285a54c954719a72bd8e09d2a39b05bdd` |
| `sistema-gpt.raw` | `28f3978d5d16de362c8b1585aa2ecb4387a8a1efae53f2797f787afa7cc8c9cf` |
| `estrutura.sha256` | `0bb9a707161cb588362917877f28ea01aee505eec7b44a845025ec3f1fbaeef1` |

A referência de instalação foi a separação entre [instalação](https://support.apple.com/pt-br/102655), [recuperação](https://support.apple.com/pt-br/guide/mac-help/mchl82829c17/mac) e [assistente de configuração](https://support.apple.com/pt-br/guide/macbook-pro/apd831707cb3/2025/mac/26). O desenho e o comportamento são próprios do Genesis. A estrutura GPT permanece experimental. As áreas reservadas não implementam ainda resgate ou atualização A/B. O acesso inicial não autentica uma conta.

## Instalação GPT e pressão de memória · etapas 15 a 18

A etapa 15 implementou a cópia nativa do modelo de 500 MiB, testes de retomada e as [melhorias de memória do leitor ZFS](zfs.md). A etapa 16 separou seleção, revisão, autorização e primeiro acesso. Nas duas versões o carregador esgotou a memória antes de iniciar o núcleo em Q35 com UEFI, 128 MiB, ISO e GPT conectadas. A etapa 17 removeu símbolos de depuração da cópia do núcleo e adotou a cápsula V4. A mídia atual guarda 918.528 bytes no módulo. Reutiliza 918 setores do dicionário V2 e 894 repetidos da GPT, com 381 setores novos. O teste comparou todos os 1.024.000 setores da GPT em ordem e por acesso aleatório, além dos 16.384 setores do modo antigo. O caso com as duas mídias passou na mesma configuração de 128 MiB.

A etapa 18 ampliou o ensaio para reinícios em disco protegido e recuperação de preferências após uma interrupção simulada. A etapa 19 substituiu a tela de revisão e retirou o halo das boas-vindas. O leitor atual usa 4.608 bytes de alocações temporárias no pico do ensaio de 3 MiB, ante 131.072 no leitor da etapa 14. Esta medição não inclui toda a memória da VM.

## Instalador exclusivo e memória do leitor ZFS · etapa 14

Em 31 de dezembro de 2026, a [bateria da estrutura](zfs.md) conferiu 36 inicializações no QEMU, 18 por BIOS e 18 por UEFI. O registro em `out/estrutura-14/estrutura.sha256` abrange 205 arquivos, incluindo 128 capturas. Os 304 testes Rust, as oito verificações do gerador GPT, o Clippy e as sete VMs de regressão separadas passaram. O núcleo e o RAW recompilados tiveram o mesmo SHA-256 dos testados.

| Prova | Inicializações | Resultado |
| --- | ---: | --- |
| Instalação e persistência | 10 | ISO sem destino, destino preparado, cancelamento, instalação e dois inícios por disco em cada firmware. A nota salva sobreviveu. A ISO diagnosticou o disco instalado sem permitir a sobrescrita |
| Resoluções adicionais | 4 | Menu e diagnóstico em 800 × 600 e 1280 × 720, com reinício observado por QMP. A resolução principal é 1024 × 768 |
| Recusa da mídia inválida | 8 | Módulo ausente, truncado, alterado ou duplicado. Sem acesso à mesa. Os destinos mantiveram seus hashes |
| GPT com ZFS | 12 | Disco sem CD, ISO com disco reconhecido e recusa de etiquetas corrompidas por IDE e VirtIO |
| Catálogo de 24 arquivos | 2 | Oito páginas percorridas em cada VM, 48 aberturas no total. As três amostras se repetem |

A ISO normal abre somente o ambiente gráfico de instalação e recuperação. A sessão de diagnóstico das baterias anteriores requer compilação separada. O ZFS lê arquivos a pedido e confere as réplicas. O pico de alocação do leitor caiu 73,7% nos dois volumes pequenos. As medições de memória ficam em `memoria/antes.json` e `memoria/depois.json`. O teste de carga de 24 arquivos é separado.

| Arquivo local da etapa 14 | SHA-256 |
| --- | --- |
| `genesis.elf` | `e36fff23c2ce05be285ff690f6a971438a0e0f953b0d237fedb37418e116ef02` |
| `seven-genesis.iso` | `8911617bf3adea5af785cb2450629c96a5d7f5c31b710e1df0252eb465d130a7` |
| `sistema.raw` | `11d2608fc1f9ebe851e13a1602ba60e5142bcd4e235de05c51b6afca70c4dbf3` |

O instalador gráfico ainda grava somente o disco marcado de 8 MiB. A GPT com ZFS é gerada pelo hospedeiro e lida pelo Genesis. A gravação nativa ZFS, a proteção criptográfica, a troca A/B e o reparo estão pendentes. As limitações anteriores de compatibilidade, do navegador e do teste de áudio seguem em aberto. Estas imagens são locais e experimentais.

## Boot com 128 MiB e ambiente Win64 · etapa 13

Em 31 de dezembro de 2026, a bateria principal do Genesis passou em 82 inicializações no QEMU, 37 em BIOS e 45 em UEFI. Os 514 itens de `out/nucleo-13/validacao.sha256` incluem 305 capturas. Na pasta desse manifesto, `sha256sum --quiet -c validacao.sha256` conferiu o conjunto. O kernel recompilado ficou idêntico. A rodada inclui 279 testes Rust, formatação, Clippy nos dois destinos, conferência dos quatro APKs e do canal estável do Rust 1.101.0, BusyBox 1.38.0-r13 e das sete dependências diretas, com a exceção documentada de série do getrandom.

| Arquivo de laboratório | SHA-256 |
| --- | --- |
| `genesis.elf` | `76b4e52266fcf1f6f5daa1ac9679b11fdaf9403e54164a88324585c14b32457b` |
| `seven-genesis.iso` | `ff7b7ee548767151340e1e3a35d89375805c2fbd2b427b1d1bab414f1c61b0dc` |
| `sistema.raw` | `0239bcfc0647e8e56abb2c9bd58c495af8aeba7b49dcce7169cdea69292ba9cd` |

A falha de memória da etapa 12 foi reproduzida com i440FX e IDE em UEFI. Dividir a carga em quatro partes ainda esgotava a memória do carregador. A [mídia V2](instalacao.md) usa 587.776 bytes para representar uma imagem de 8 MiB, reutilizando o ELF fornecido pelo próprio Limine. Os dois fundos passaram a ocupar páginas após a entrada no kernel e o alocador utiliza múltiplas faixas. A sondagem com o disco IDE chegou à mesa em 128, 160, 192 e 256 MiB. A instalação em UEFI com VirtIO Block e 128 MiB passou em i440FX e Q35, incluindo dois reinícios sem CD, a nota e o duplo clique nos três formatos por máquina. Os oito testes com mídia incompleta ou inválida recusaram a instalação e mantiveram o disco idêntico. O QEMU contabilizou uma operação de escrita antes da primeira tela, de 512 bytes em BIOS e 4.096 em UEFI. Nenhuma escrita adicional foi registrada após os cliques.

O [perfil Win64](windows.md) ganhou seis funções, um TEB e um PEB parciais por processo, argumentos no terminal e troca da base de GS. O EXE aberto pelo mouse em cada firmware retornou 42 após conferir 16 chamadas. As seis execuções adicionais via teclado ABNT2 e porta serial mantiveram os acentos, as aspas e os espaços. A bateria também repetiu o isolamento e as falhas de processo, as 48 entradas de diagnóstico Native, o BusyBox, a rede virtual restrita e os temas em quatro resoluções. Consulte o [método](metodo.md#versões-estáveis) para repetir os ensaios.

Os testes extras de recuperação de perfil, reprodução AC’97, janelas e instalação, busca e remoção de sites passaram fora da contagem principal. A entrada de áudio sintética no Orbit perdeu o clique de cancelamento em duas tentativas sob carga e precisa de revisão. O suporte a DLLs externas, o ambiente Android, programas gráficos gerais das três plataformas, Gecko, persistência completa e uso diário seguem em desenvolvimento. O conjunto não foi publicado.

## ELF externo e versões estáveis · etapa 12

Em 31 de dezembro de 2026, o [verificador de versões](metodo.md#versões-estáveis) confirmou Rust 1.101.0 do canal estável, com a revisão do compilador publicada em 24 de dezembro. Passaram os seis testes offline do verificador. O índice do crates.io confirmou a versão e a soma SHA-256 das sete dependências diretas. Atualizamos smoltcp para 0.14.0 e heapless para 0.9.4. Seis dependências diretas usavam a versão estável geral mais nova. O ring 0.17.14 exige getrandom 0.2, então a compilação usa a revisão 0.2.17 com RDRAND. A geral era 0.4.4. Os utilitários de compilação, o firmware e as dependências indiretas não passaram por uma comparação geral de atualidade.

### O que mudou

O [carregador de ELF](elf-carga.md) aceita dois perfis estáticos de x86-64, incluindo PIE com autorrealocação. A [ABI](elf.md) prepara argumentos, ambiente e informações da imagem, troca a base de FS para o armazenamento da thread e atende operações limitadas de memória, relógios, identidade e saída. As páginas de código permanecem sem escrita. O [catálogo FAT16](fat16.md) aceita até 3 MiB por ELF. EXE e APK continuam limitados a 128 KiB por arquivo.

A entrada externa foi o [BusyBox oficial do Alpine](busybox.md) com musl, conferido por assinatura e hashes. O perfil principal foi 1.38.0-r13 PIE. A revisão 1.37.0-r24 cobre regressão de ET_EXEC. Cada arquivo foi copiado com três nomes para selecionar funções do mesmo binário. Nas primeiras tentativas, `expr` falhou ao pedir memória e `printf` terminou com erro ao consultar o descritor de saída. Após implementar `brk`, a página de guarda e as consultas de `fcntl`, os dois casos retornaram zero. O núcleo também reutiliza intervalos liberados em ordem diferente da alocação.

### Evidências verificadas

A pasta local `out/elf-12` contém `stable.json`, `elf.json`, `validacao.json` e `validacao.sha256`. Os 427 itens do manifesto incluem 269 capturas. As imagens repetidas compartilham armazenamento após comparação dos bytes. O kernel da rodada tem SHA-256 `863ea606cd538e4d29fa91cca8496fc4cae5452f2b437b52f67c408c2dcd3f74`. A ISO de laboratório tem SHA-256 `e9be846988a09d4eca184183b2d455272ffab4207ab83ca36e3b5dcf7c73067d`. A troca de diretório do Rust alterou o binário, que contém caminhos de arquivos-fonte. Com o mesmo caminho do compilador e a compilação em uma pasta de saída nova, o kernel ficou idêntico byte a byte.

Passaram a formatação, Clippy e 268 testes Rust. A bateria principal em QEMU passou em 60 inicializações, 31 em BIOS e 29 em UEFI. As 42 inicializações da comparação preliminar com o compilador anterior não entram nessa soma.

| Ensaio | Inicializações | Evidência |
| --- | ---: | --- |
| Regressões | 38 | Quatro EXEs em C ou C++, 48 entradas dos diagnósticos Native na prova de drivers, recusas de arquivos, isolamento, instalação, reinicialização sem CD e persistência de nota |
| BusyBox | 4 | 28 execuções em CPL 3 com sete processos por sessão, oito por duplo clique e vinte via terminal. As funções foram date, uname, expr, id e printf. O texto de date mantém as abreviações em inglês do ambiente C |
| FAT16 | 6 | Cada firmware recebeu os mesmos três discos com arquivos de prova ou truncados, 18 duplos cliques e seis recusas antes de iniciar o programa. Os discos mantiveram os hashes originais |
| Rede virtual restrita | 4 | Orbit leu a página local, seguiu redirecionamento, recusou um emissor TLS não confiável e recuperou a navegação |
| Aparência | 8 | Temas claro e escuro, áreas de trabalho e janelas de Notas e Calculadora em 800 × 600, 1024 × 768, 1280 × 720 e 1280 × 800 |

### Limites e pendências

A [sondagem adicional de memória](metodo.md#memória-no-boot-uefi) com i440FX e disco IDE encontrou falta de memória no Limine antes do kernel em UEFI com 128 MiB. Uma compilação experimental que adiou a alocação do papel de parede também falhou no carregador e ficou fora do projeto. O mesmo teste chegou à mesa com 160, 192 e 256 MiB. Os quatro resultados constam em `out/elf-12/memoria-uefi/resultados.json`. A recomendação para repetir a bateria FAT16 é de 256 MiB.

O resultado abrange um utilitário ELF externo em dois perfis e funções delimitadas de laboratório nas demais plataformas. As entradas ELF e PE ainda executam um programa por vez. Executáveis dinâmicos, aplicativos gráficos completos de terceiros, drivers Windows arbitrários, o ambiente completo do SevenDroid, navegação com Gecko e os demais requisitos de uso diário continuam em aberto. A troca de janela entre os aplicativos internos não comprova escalonamento de processos externos. A imagem não foi publicada.

## Integração da ABI Windows no kernel

Os resultados de `out/win64-11` se referem à etapa 11 do Genesis. O kernel compilado de novo foi idêntico byte a byte e tem SHA-256 `72ec2a2862b9a8e2ab794f362d25ff357bf3b0e1c6af7f05f73dea9ee67ba610`. A imagem de laboratório dessa rodada tem SHA-256 `884926096b3ae508a7569564b6fb3c9e851633417bb6cadb8af90a12f92e6caa`. A pasta contém `windows.json` e um manifesto `windows.sha256` com 236 itens conferidos após a cópia. Consulte o [método](windows.md) para repetir.

Passaram 250 testes de Rust, formatação, Clippy e 38 inicializações no QEMU sem rede, 20 em BIOS e 18 em UEFI. Dez inicializações usaram imagens temporárias com amostras diferentes e o mesmo kernel. Quatro iniciaram do disco instalado sem CD. A conferência com o kernel anterior recusou os dois novos EXEs de Unicode. A compilação integrada executou os programas e os testes compararam os glifos recebidos por QMP. As primeiras tentativas de montagem em memória usaram uma pasta recusada pelo instalador. A montagem com instalador foi refeita em diretório de arquivos comum antes dos ensaios.

| Ensaio | Inicializações | Resultado |
| --- | ---: | --- |
| Quatro EXEs novos com duplo clique | 6 | Diálogo e console em português, memória dinâmica em C++ e consultas de ID e tempo em C, todos em CPL 3 |
| Dois diagnósticos Native | 8 | 48 entradas DriverEntry com e sem os dispositivos, incluindo duas repetições por boot pelo terminal |
| Recusa de Native pelo caminho EXE | 2 | Quatro recusas seguidas de uso normal do console Win64 nas duas VMs |
| Três perfis e falhas de processo | 10 | Retomada após diálogo e continuidade após instrução inválida, página ausente e limite de tempo |
| Instalação | 8 | Cancelamento, recusa de destino ocupado, gravação e leitura de nota após novo boot por disco |
| Verificações básicas | 4 | Terminal e aplicativos em VGA e VirtIO com os dois firmwares |

A [ABI de aplicativos](pe-carga.md) oferece 27 funções parciais e um heap de 64 KiB por processo. A [ABI Native](drivers.md) atende quatro funções exclusivamente para os dois diagnósticos próprios. Não há garantia de compatibilidade geral, drivers arbitrários, suporte a EXEs x86 de 32 bits, DLLs dinâmicas, .NET, DirectX ou execução de aplicativos comerciais. A matriz completa da etapa 10 pertence àquela versão. As 38 inicializações desta etapa não repetem toda a cobertura de áudio, navegação e aparência. Ainda faltam as demais metas de uso diário, o suporte amplo a ELF e APK e o isolamento de produção. A entrega final do Genesis permanece em aberto.

## Seven Orbit e aplicativos de sites · b0feff6

A etapa 10, em `out/orbit-10`, passou em 234 testes de Rust e nas 110 inicializações registradas na matriz, 60 BIOS e 50 UEFI. As resoluções foram 800 × 600, 1024 × 768, 1280 × 720 e 1280 × 800. Esse número inclui duas sessões com áudio humano gravado. A sequência de referência do repouso e os ensaios extras de busca e remoção sem rede ficam fora da contagem. As primeiras execuções concorrentes não passaram em quatro verificações de entrada ou de tela. Repeti os dois tamanhos dos controles do Orbit, os ícones e a voz com menos concorrência, sem alterar a imagem ou relaxar as comparações. Não há garantia de confiabilidade das entradas sob carga elevada.

O [método](orbit.md) cobre abas no topo, a casinha, o menu de ferramentas, a instalação do site e a abertura por duplo clique em janela própria sem botão de retorno ao navegador. O teste de rede local preservou o documento aberto na outra janela. A busca e a remoção sem rede passaram em duas sessões independentes. O acesso a example.com em BIOS e UEFI usou uma imagem separada de laboratório. Ainda faltam Gecko completo, JavaScript, aplicativos complexos e ditado livre. O conjunto de gravações ajudou no ajuste do reconhecedor e não mede a precisão com falantes inéditos.

A imagem normal dessa etapa tem SHA-256 `15a1b25f0de87eedce4706e725837ffbb0248751937b2ed5f8e8085186a5b287`. A matriz inclui 979 capturas e 1.278 itens em `evidencias.sha256`. Para validar os arquivos locais, faça uma cópia da pasta para um diretório temporário, extraia `provas.tar.xz` nessa cópia e rode `sha256sum --quiet -c SHA256SUMS -c evidencias.sha256 -c provas.sha256`. A gravação sem áudio em `orbit-video/Seven-Orbit.mp4` mede 1280 × 720 e dura 4,6 segundos.

## Rede no Seven Browser · b31dc5d

A rodada 09 passou em 182 testes de Rust e nas 81 inicializações da matriz, 45 em BIOS e 36 em UEFI. Os dois boots de referência de repouso são adicionais. Os 77 boots de regressão com rede desligada foram repetidos com o novo alvo e o heap. Quatro inicializações usaram a RTL8139 em rede restrita, com redirecionamento, recepção em blocos, recusa de emissor desconhecido e recuperação. As 622 capturas de tela, relatórios e logs foram verificados pelos 848 itens de `evidencias.sha256`. A imagem normal tem SHA-256 `d20941fcd802c1f960184f8a1090dec60d88d64bc45fb55231893f1baa7a4e16`. As provas da matriz estão em `provas.tar.xz` para economizar espaço. Extraia em pasta temporária para conferir o manifesto.

Em mais dois boots da variante de laboratório, o Seven Browser exibiu o título e o primeiro parágrafo retornados por example.com via HTTPS. Os glifos comparados em BIOS e UEFI tiveram zero divergências. Os arquivos de `rede-publica` e o [método](navegacao.md) distinguem essa visita da ISO normal. O código da navegação é provisório. Não há medição de superioridade sobre outro navegador.

O alvo padrão anterior sem SSE2 era inadequado ao provedor TLS. Ensaios intermediários expuseram corrupção de cópias e uma falha na primeira negociação TLS. Foram descartados como candidatos de uso. A configuração que passou recompila core, alloc e compiler_builtins com a ABI do alvo próprio em vez de misturar opções de compilador incompatíveis.

## Histórico da rodada processos-08

| Verificação | Resultado observado |
| --- | --- |
| Rust e compilação | 161 testes aprovados, formatação e Clippy no host e em x86_64-unknown-none sem alertas |
| QEMU TCG, uma CPU, sem rede | 77 inicializações da matriz, 43 com BIOS e 34 com UEFI, além de dois boots de referência para medir repouso |
| Instalação | Dois destinos VirtIO Block de laboratório, inicialização sem CD e persistência da nota no segundo boot de cada disco |
| Vídeo | 800 × 600, 1024 × 768, 1280 × 720 e 1280 × 800. Capturas nos temas claro e escuro. Alto contraste exercitado em 1024 × 768 |
| Entrada e interface | Dock, busca, foco, arraste, minimizar, maximizar, restaurar, fechar, terminal, calculadora de inteiros, notas com ABNT2, relógio e troca de espaço |
| Configurações | As dez seções produziram imagens distintas em cada firmware. O painel de 970 × 568 começou em (155, 58) na tela de 1280 × 720. Os dez ícones da coluna estavam presentes e o menor contraste estimado dos rótulos foi 6,41 para 1 |
| Aparência | Mudança de tema, destaque, papel, brilho, contraste e posição do Dock. A leitura em UEFI recuperou o estilo de Pessoal salvo em BIOS sem alterar o espaço Jogos |
| Som em AC'97 | Teste PCM nas duas modalidades de firmware, com arraste, teclas, mudo, restauração do nível em 80% após a reinicialização e conferência do disco |
| Duplo clique | 97 eventos. Houve 24 retornos ELF, 32 EXE e 32 APK, seis falhas induzidas em processos ELF e três recusas para arquivos truncados |
| Cobertura | 17 programas distintos do laboratório, incluindo três programas de falha. Há oito ELF, cinco PE e quatro APKs. O Androguard conferiu os quatro APKs separadamente no host |
| [Processos](processos.md) | 30 entradas ELF e 32 entradas Win64 em CPL 3 por duplo clique. O identificador de processo, a escrita, a interrupção por tempo e o diálogo com retomada foram exercitados nos dois firmwares |
| [Seven Browser e Lixeira](utilitarios.md) | Navegação HTML local, histórico, edição de endereço, arquivo em RAM, cancelamento, restauração, conflito e exclusão. Não há acesso à internet na rodada 08 |
| Localização | ABNT2 de fábrica, digitação de “ação” no Terminal e em Notas, símbolos na barra do navegador e escolha persistente de US. Oito aplicativos no Dock, 32 cliques e 32 atalhos entre os dois temas e os dois firmwares |
| Artefatos | `matriz.json`, `testes.log`, `androguard.log`, registros seriais, dados de testes via QMP, 602 capturas PNG, arquivos WAV, `evidencias.sha256` e `SHA256SUMS` |

As telas de referência ficam em `configuracoes/{bios,uefi}/visao-geral.png` e `configuracoes/{bios,uefi}/aparencia.png`. As duas modalidades de firmware produziram os mesmos pixels nessas telas. O [painel](configuracoes.md) apresenta disponibilidade de hardware e uso da nota de acordo com o protótipo. Nenhuma rede, conexão Bluetooth, carga de bateria, capacidade de armazenamento ou atualização foi presumida a partir das imagens de referência. O perfil Gabriel é demonstrativo. O Dock contém as ferramentas implementadas.

O teste em 1280 × 720 usou a placa AC'97 virtual e o relógio da VM a partir das 21h48. A captura `configuracoes/bios/brilho-75.png` mostra o controle de brilho em 75% e o volume em 40%. Na captura padrão o brilho está em 100%. A imagem em `configuracoes/painel-1280x720.iso` contém o mesmo kernel da matriz e foi usada nessas provas com os dois firmwares.

Na [prova de som](audio.md) a frequência medida foi de 750 Hz. Os picos em 40%, 80% e após a restauração de 80% foram 3577, 7153, 7153 nas duas modalidades de firmware. A razão entre o segundo e o primeiro pico foi 1,9997. Cada silenciamento produziu pelo menos 7168 quadros estéreo verificados em silêncio. O teste usa o gravador WAV do QEMU. As entradas de microfone e linha ficaram indisponíveis.

## Repouso e resposta

O [ensaio de repouso](repouso.md) usou uma VM de cada vez com uma vCPU, vídeo VirtIO e 2,5 segundos de amostragem por execução. A referência foi a imagem de `out/espacos-03` sem repouso por interrupção. A tabela indica o tempo de CPU de todo o processo do QEMU como percentual de um núcleo lógico do host. As amostras HLT foram obtidas após esse intervalo.

| Firmware | CPU anterior | CPU atual | HLT anterior | HLT atual |
| --- | ---: | ---: | ---: | ---: |
| BIOS | 98,695% | 5,181% | 0/9 | 9/9 |
| UEFI | 99,845% | 3,199% | 0/9 | 9/9 |

F3 abriu o Terminal e Esc restaurou a mesa nas quatro execuções. A medição curta compara só essas duas compilações no Cloud. Não mede energia, tempo de bateria ou desempenho em hardware real.

## Correções e histórico

- A rodada `desktop-01` registrou 99 testes de host e 44 inicializações. O primeiro registro de caractere repetido na serial motivou uma espera adicional pelo esvaziamento da UART.
- A rodada `espacos-03` registrou 110 testes e 51 inicializações. O coletor da serial passou a registrar os bytes recebidos por um par de sockets. O log interno do dispositivo virtual podia incluir tentativas repetidas de escrita quando o buffer enchia. O coletor conserva o fluxo inteiro, sem deduplicar texto.
- Em `controle-05`, o clique em **Ver todos** podia abrir a galeria e também escolher o papel sob o ponteiro no mesmo evento. Em `ajustes-06`, abrir e selecionar exigem ações distintas. Há teste Rust e [prova em VM](../tools/sections_checks.py) da seleção e do descarte sem gravação.
- A rodada `ajustes-06` registrou 117 testes, 61 inicializações da matriz e 465 capturas. Em `som-07` as miniaturas do Dock passaram a usar os ícones reais. O piloto de som evidenciou que a saída ficava transmitindo silêncio após o teste. A versão atual encerra a transferência ao confirmar o fim do descritor. Os testes contam os encerramentos e verificam o sinal gravado.
- A rodada `som-07` reuniu 126 testes Rust, 67 inicializações e 507 capturas. Em `processos-08`, o controle de mostrar a mesa passou para o divisor junto à Lixeira. No primeiro piloto, o cartão Privacidade do Seven Browser pedia uma variante de 32 pixels indisponível. O desenho passou a usar os 28 pixels originais. A prova do navegador confere a presença dos três desenhos.
- Uma segunda montagem local reproduziu os bytes de `genesis.elf` e `sistema.raw`. A data da montagem pode alterar os bytes da ISO óptica. Uma passagem completa não exclui falhas intermitentes. O [modo 1366 × 768](resolucoes.md) permanece fora da matriz porque os firmwares testados divergiram da geometria solicitada.

## Como repetir

Consulte o [método](metodo.md) e use uma pasta nova. No ambiente de desenvolvimento atual, os dois scripts de ambiente selecionam as ferramentas locais.

```sh
cd /workspace/Seven-Genesis
source .local/env
source /workspace/scratch/qemu-env
export GENESIS_OUT="$(mktemp -d "$PWD/out/rodada.XXXXXXXX")"
make matrix
if test -f out/espacos-03/seven-genesis.iso; then
    python3 -B tools/idle_checks.py --baseline out/espacos-03/seven-genesis.iso
fi
PYTHONPATH="$PWD/.local/apk/pkg" python3 -B tests/android/verify.py > "$GENESIS_OUT/androguard.log"
python3 -B tools/report.py
(cd "$GENESIS_OUT" && sha256sum -c SHA256SUMS && sha256sum -c --quiet evidencias.sha256)
```

| Arquivo de laboratório | SHA-256 da execução registrada |
| --- | --- |
| seven-genesis.iso | `2f82834d69b639d62621230aae1f40894fd32ff338faea42d0b38b5e8db0a33f` |
| configuracoes/painel-1280x720.iso | `780f7e6e8628d2a310d779d9075fc5ee6dc58453e4bd1031ab21c59bcb198310` |
| genesis.elf | `2dec37bc4f18ee2a1674e3e4231405cb91a4cba0c58e6cd14e42339463c9e091` |
| sistema.raw | `cf331d52ff81b74de094efcb0ae3c877fedb86a972358f2851fbf8a75d0930fe` |

## O que ainda falta

1. Ampliar o tratamento de exceções e de interrupções de dispositivos. Implementar escalonamento concorrente e ampliar as chamadas de sistema. O isolamento atual cobre somente um processo x86-64 de cada vez. Hoje as janelas compartilham o laço do kernel. O ensaio com duas janelas mede interação e preservação de estado, sem provar multitarefa entre processos isolados.
2. Ampliar o carregamento ELF e PE, bibliotecas, eventos e APIs gráficas. O diálogo Win64 cobre apenas uma chamada de botão único. O SevenDroid lê uma parte de APK e DEX com suporte a DEFLATE. Faltam o ambiente Android atual, ART, Binder e Activity. O valor da API no manifesto das amostras não comprova a presença da plataforma. A abertura direta de programas gerais permanece sem validação.
3. Implementar armazenamento geral de arquivos e aplicativos, gestão de usuários, login seguro, permissões, proteção dos dados, atualização autenticada, reversão e recuperação do sistema. O modo FAT16 mantém uma nota e preferências de até cinco espaços. A GPT persiste só as preferências da máquina. Os dois registros estão em texto simples. O instalador tem geometria fixa para a VM.
4. Completar rede, áudio de aplicativos, captura, mixagem, drivers, navegador, e-mail, loja, notificações, acessibilidade e comandos do terminal. O terminal tem 43 comandos testados e não executa scripts Bash e PowerShell arbitrários. A busca filtra os apps do Dock e os arquivos da página atual.
5. Medir fluidez, latência, consumo, estabilidade prolongada e usabilidade com cenários comparáveis. O acabamento visual é próprio do Genesis. Não foi demonstrada superioridade em relação ao macOS. Continuar testando aplicações reais, falhas de E/S, encerramento, reinício, atualizações e recuperação nas duas modalidades de firmware antes de entregar.

## Continuidade local

A prioridade seguinte é a navegação de internet no Seven Browser. O trabalho requer driver Ethernet, DHCP, DNS, TCP, HTTP e HTTPS com certificados válidos. Manter as verificações de domínio e de cadeia de confiança. Registrar as diferenças entre o ensaio em ambiente de laboratório, a internet pública e a navegação local. As indicações de Wi-Fi e Bluetooth devem continuar refletindo a presença e o estado de adaptadores reais.

A identidade atual combina o lago ao pôr do sol, o hexagrama de seis cores sem sombra ou fundo, duas barras suspensas, o painel de espaços e as janelas **Visão geral** e **Aparência**. O painel precisa evoluir junto com os serviços. Ainda faltam os aplicativos de correio e mídia que constam no Dock da imagem, além de ajustes finos de tipografia, cor personalizada e correspondência visual. Manter os desenhos próprios do Terminal, das seções e dos demais aplicativos em múltiplos tamanhos. Não usar uma captura estática como substituto dos controles.
