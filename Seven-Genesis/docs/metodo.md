# Como conferir o Genesis

## Build e verificações

A matriz atual também exige FFmpeg, o módulo ALSA de áudio do QEMU e as [dependências dos ensaios de voz do Orbit](orbit.md#como-reproduzir). As gravações humanas são opcionais e não entram na ISO.

Use o Rust 1.101.0 com Cargo, rustfmt e Clippy e as ferramentas do [README](../README.md). Com essa versão ativa, execute a preparação uma vez com acesso à internet na raiz do projeto.

```sh
rustup component add rust-src
bash tools/kernel.sh preparar
```

O [script do kernel](../tools/kernel.sh) usa o alvo [x86_64-genesis](../boot/x86_64-genesis.json) e o código-fonte do Rust para compilar `core`, `alloc` e `compiler_builtins` com a mesma configuração x86-64/SSE2 do kernel e do TLS. A preparação executa `cargo check` e preenche o cache de dependências. Conserve esse cache para executar `make check` ou `make matrix` sem acesso à internet. O Cargo usa `--offline --locked` nessas verificações.

As provas pequenas acompanham o código. O comando `make samples` as recria. A bateria básica usa as nove amostras originais. A matriz ampliada exercita mais oito, incluindo três casos de falha deliberada.

O alvo `unit` verifica a formatação, executa o Clippy no host e no destino sem sistema operacional e roda os testes Rust no host. Os testes incluem arquivos incompletos, índices fora de faixa, acessos desalinhados a registradores, cadeias FAT inválidas, tamanhos de framebuffer, códigos de teclado e transições de clique. A conferência adicional do Android com Androguard é opcional e está documentada em [tests/android](../tests/android/README.md).

`tools/image.sh` confere os hashes dos componentes do carregador antes de chamar o compilador. O kernel é um ELF estático. A imagem óptica usa entradas El Torito para BIOS e UEFI. As datas incluídas pelo gerador de ISO podem mudar entre montagens. Para validar o arquivo distribuído, use `(cd out && sha256sum -c SHA256SUMS)`.

## ISO de instalação e perfil de testes

Use `make estrutura` para conferir o instalador sem sessão, os testes de recusa e o [ensaio de memória e ZFS](zfs.md). A ISO padrão exige um disco instalado para abrir a mesa. A montagem usa o GNU strip para remover as tabelas de símbolos apenas da cópia destinada à mídia. O arquivo produzido pelo Cargo permanece intacto. Os identificadores GPT e as datas podem variar entre compilações. As baterias de aplicativos das etapas anteriores usam uma compilação separada com o recurso Cargo `laboratorio`. O Makefile mantém os resultados delas na subpasta `laboratorio` de `GENESIS_OUT`. O recurso só pode ser habilitado na compilação.

O [método do instalador](instalacao.md#verificações-automáticas) usa a mesma imagem de sistema para a instalação, a retomada e os testes de configurações. Os modos de 800 × 600 e 1280 × 720 remontam a mídia com outra resolução. A verificação cobre a abertura animada, o menu, a escolha entre dois destinos, a revisão, a confirmação e o cancelamento, sem instalar nessas duas resoluções. Em 1024 × 768, percorre o fluxo completo. Para o [ensaio de identidade](../tools/brand_checks.py), são necessárias as capturas das três resoluções.

## Máquinas virtuais do perfil de laboratório

Os programas [check.py](../tools/check.py), [console_checks.py](../tools/console_checks.py) e [file_checks.py](../tools/file_checks.py) comandam o QEMU por QMP. As sete VMs da bateria básica usam TCG, uma CPU virtual `qemu64`, rede desligada e uma cópia limpa das variáveis de firmware quando necessário. A ISO é a mesma nas sete inicializações.

| Firmware | Máquina | RAM | Vídeo | EDU | Origem dos arquivos |
| --- | --- | ---: | --- | --- | --- |
| BIOS | pc | 128 MiB | VirtIO VGA | Sim | ISO |
| UEFI | q35 | 256 MiB | VirtIO VGA | Sim | ISO |
| BIOS | pc | 64 MiB | VGA com framebuffer | Não | ISO |
| UEFI | q35 | 192 MiB | VGA com framebuffer | Sim | ISO |
| BIOS | pc | 128 MiB | VirtIO VGA | Sim | FAT16 com outros arquivos e duas páginas |
| BIOS | pc | 128 MiB | VirtIO VGA | Sim | FAT16 com programas menores |
| BIOS | pc | 128 MiB | VirtIO VGA | Sim | FAT16 com arquivos cortados após 32 bytes |

### O que caracteriza aprovação

1. A porta COM1 registra a entrada no kernel e o firmware correto, o tamanho da reserva de memória, os arquivos, o vídeo e os drivers. A placa EDU devolve o complemento de padrões de teste. A máquina sem EDU deve completar a inicialização sem vincular esse driver.
2. A captura do monitor deve conter uma imagem colorida de 1024 × 768. O teste compara o SHA-256 dos pixels RGB da tela inicial de BIOS e UEFI com o mesmo driver. O registro serial informa o vídeo ativo. O RTC do teste inicia em 30 de dezembro de 2026 às 10h07 e avança com o relógio virtual.
3. Nas quatro máquinas com programas da ISO, o teclado PS/2 abre o terminal com Enter, digita e corrige `help` com Backspace. A serial envia as demais linhas. O teste confere os nomes dos 43 comandos exercitados e os resultados previstos para a sequência de operações. Avalia o teclado ABNT2 de fábrica, fecha o Terminal, restaura os dois arquivos pela Lixeira e confere a mesa inicial pixel a pixel.
4. O mouse virtual se desloca para cada ícone. Um clique deve apenas registrar a posição. O segundo clique abre o arquivo. O teste compara a saída do programa na serial e verifica a alteração dos pixels do painel. Esc fecha cada painel. O QMP injeta eventos de entrada e obtém capturas. O despacho do arquivo é feito pelo Genesis.
5. Nos três boots com disco, um volume FAT16 de 16 MiB é criado em pasta temporária pelo mtools. O QEMU usa `snapshot=on`. O SHA-256 da imagem é comparado antes e depois. O teste alterna duas páginas do catálogo quando há mais de um arquivo por perfil. Os três arquivos cortados devem ser recusados após o duplo clique, permitindo fechar a mensagem e seguir com os demais.

## Matriz ampliada

Use `GENESIS_OUT="$PWD/out/ensaio-novo" make matrix` em uma pasta de saída nova. A montagem precisa do mtools. A prova de recusa de HTTPS usa o comando `openssl` para criar um certificado temporário. A interface usa uma tabela de glifos incluída no código. O gerador opcional [fonts.py](../tools/fonts.py) usa o Pillow e DejaVu Sans com a [licença das fontes](../assets/FONT-LICENSE).

A matriz inclui 108 inicializações, 99 sem placa de rede e nove com [RTL8139](rede-placa.md) em rede restrita. Para estas últimas, o QEMU usa `-cpu qemu64,+rdrand,vendor=GenuineIntel` para disponibilizar RDRAND. A opção `restrict=on` restringe o tráfego e as regras `guestfwd` encaminham as requisições aos serviços de teste locais. A matriz dispensa acesso à internet. A opção `--public` de [network_checks.py](../tools/network_checks.py) pertence a um ensaio separado, descrito em [Navegação](navegacao.md).

| Etapa | VMs | Evidência exigida |
| --- | ---: | --- |
| [Orbit](orbit.md) | 24 | Abas no topo, comandos em dois tamanhos, menu, edição de endereço, leitura, animação, cópias offline, microfone virtual e vocabulário local |
| [Instalação de sites](../tools/orbit_install_checks.py) | 3 | Instalar em BIOS, testar a janela ao lado de uma aba preservada em UEFI e confirmar em BIOS que o atalho removido não voltou |
| [Ícones](icones-build.md) | 2 | Verificar pixels opacos do Dock, rótulos, cliques, atalhos e restauração em dois temas |
| [Espaços](espacos.md) | 2 | Verificar as mesas, o cálculo preservado e os controles de mostrar e restaurar janelas |
| [Barra](../tools/bar_checks.py) | 2 | Operar as duas barras e reiniciar em outro firmware com preferências persistentes |
| [Relógio](relogio.md) | 1 | Virada de 28 para 29 de fevereiro de 2028, serial e pixels no canto superior |
| [Configurações](configuracoes.md) | 4 | Capturas e controles de Visão geral e Aparência nas duas modalidades de firmware em 800 × 600 e 1280 × 720 |
| [Seções](../tools/sections_checks.py) | 2 | Diferenciar as dez seções, medir o efeito do brilho, restaurar o contraste, abrir a galeria e descartar uma seleção sem salvar |
| [Áudio](audio.md) | 2 | Validar o ganho, o mudo, a frequência e o encerramento das cinco transferências em cada VM equipada com AC'97 |
| [Controles de áudio](../tools/audio_navigation.py) | 2 | Exercitar arraste, volume pelo teclado, alto-falante da barra, mudo pelo mouse e a página Dispositivos |
| [Perfil de áudio](../tools/audio_profile_checks.py) | 2 | Gravar o nível em BIOS, comparar o sinal e a imagem do controle em UEFI e conferir a integridade do perfil |
| [Aparência persistente](../tools/style_disk_checks.py) | 2 | Gravar preferências por espaço em BIOS e conferir o disco e a imagem restaurada em UEFI |
| [Repouso](repouso.md) | 2 | Medir CPU, amostrar HLT, testar F3 e Esc e conferir a restauração da mesa |
| [Processos](processos.md) | 8 | Conferir CPL 3, PID e escrita em dois novos programas em C. Após três tipos de falha ELF, abrir o EXE e o APK na mesma VM |
| [Seven Browser e Lixeira](utilitarios.md) | 2 | Navegação local com ABNT2, histórico, cancelamento, restauração, conflito e exclusão |
| [HTTP local](../tools/network_checks.py) | 2 | Conferir DHCPv4, a requisição GET e os pixels do título, parágrafo e link em BIOS e UEFI |
| [Redirecionamento e recusa de HTTPS](../tools/network_negative.py) | 2 | Seguir um redirecionamento relativo, ler UTF-8 dividido entre blocos, recusar um emissor não confiável antes de enviar dados HTTP e voltar à página em ambos os firmwares |
| Básica | 7 | Os critérios de terminal, PCI, vídeo, arquivos e duplo clique descritos acima |
| [Outros perfis](novos-perfis.md) | 2 | Mesmo kernel e módulos alternativos, incluindo confirmação do diálogo gráfico do EXE |
| [Notas e preferências](desktop-tests.md) | 5 | Duas gerações, CRC, reabertura em outro firmware, recuperação após dano, recusa de mídia e texto ABNT2 |
| [Janelas](../tools/window_checks.py) | 2 | Mover Notas, comparar 6 × 7 com 42 no visor, minimizar, restaurar e maximizar, abrir EXE e APK a partir da interface e restaurar a tela original |
| [Instalação](instalacao.md) | 8 | Cancelar, gravar, reiniciar sem CD, abrir arquivos, salvar e recuperar uma nota e impedir instalação em destino ocupado |
| [Resoluções](resolucoes.md) | 12 | Repetição dos quatro casos básicos da ISO em cada modo adicional |
| [Temas](../tools/theme_checks.py) | 8 | Troca de tema, duas janelas visíveis e restauração exata da imagem inicial em quatro resoluções com os dois firmwares |

O [consolidador](../tools/report.py) cruza os hashes de cada ISO regular ou do kernel nas montagens temporárias, confere as capturas de referência, reanalisa o PCM e conta os eventos de duplo clique nas transcrições. Gera `matriz.json` e `evidencias.sha256`. O ensaio opcional com gravações humanas acrescenta duas inicializações. As provas adicionais da busca e da remoção offline têm relatórios separados. A soma de execuções inclui a repetição de amostras, testes negativos e várias inicializações com o mesmo conteúdo.

O teste de Configurações em 1280 × 720 inclui AC'97 e usa um relógio virtual iniciado às 21h48, conforme a referência visual. Ele conserva a ISO correspondente em `configuracoes/painel-1280x720.iso`. O teste compara os canais da captura a 75% de brilho com três quartos do valor original, arredondando para baixo. No cartão de brilho, que muda de valor, a verificação mede a posição do controle e a cor do trilho. Em 800 × 600 a VM permanece sem placa de áudio.

## O que os resultados significam

A bateria básica cobre nove programas mínimos criados para o laboratório, três por formato, e três arquivos truncados. Há várias execuções das mesmas amostras. Nenhum número de testes representa uma porcentagem de compatibilidade com o mercado. A matriz não cobre navegação externa, jogo, pacote comercial, APK com Activity ou driver de hardware real. A interface do EDU usa um driver de teste compilado para os dois ambientes, com execução no Genesis. O teste do kbuild é independente de `make check` e está documentado em [drivers.md](drivers.md).

As provas de rede usam endereços IPv4 numéricos. Elas verificam o leitor provisório do Seven Browser, que reconhece um subconjunto de HTML. A resolução pública de nomes e a aceitação de um certificado de site externo ficam fora dessas provas. O Gecko ainda não é executado no Genesis.

O protótipo trabalha em uma CPU e usa o temporizador para sair do repouso e consultar as entradas. Um programa de cada vez entra em modo de usuário. O relógio interrompe os processos x86-64 com um orçamento limitado de tempo. Os componentes da interface e o interpretador SevenDroid continuam no kernel. O diretório em RAM não tem persistência. Este estágio serve para desenvolver e verificar o caminho de abertura, o terminal, os drivers e as interfaces de cada formato.

## Versões estáveis

O [arquivo do rustup](../rust-toolchain.toml) seleciona a versão exata do compilador, o código-fonte das bibliotecas, rustfmt e Clippy. O [script de compilação](../tools/kernel.sh) usa a distribuição estável. O alvo JSON do Genesis e a reconstrução de bibliotecas ainda dependem dos recursos experimentais do Cargo `json-target-spec` e `build-std`, ativados apenas no comando do kernel. O projeto não exige uma instalação nightly.

Use uma pasta de saída nova para cada rodada. Instale as dependências do ambiente indicadas no início desta página, incluindo `curl`, OpenSSL e Python com suporte a TOML. Tanto a saída de `tools/image.sh` com o instalador quanto a pasta temporária dos ensaios que criam discos devem ser diretórios regulares fora de `/dev`.

```sh
export GENESIS_OUT="$PWD/out/validacao-nova"
rustc -Vv
bash tools/kernel.sh preparar
make validar
(cd "$GENESIS_OUT" && sha256sum --quiet -c validacao.sha256)
```

### O que é conferido

1. O alvo `make stable` roda os testes isolados do verificador e compara o resultado de `rustc -Vv`, inclusive o identificador da revisão, com o [manifesto do canal estável](https://static.rust-lang.org/dist/channel-rust-stable.toml) e sua soma de verificação. O [verificador](../tools/stable_check.py) compara as sete dependências diretas e os hashes do arquivo de versões do Cargo com o índice do crates.io. Ignora pré-lançamentos e versões retiradas. Registra o momento da consulta em UTC e os valores em `stable.json`.
2. A verificação seleciona a versão estável mais recente para cada dependência direta. A exceção de compatibilidade é `getrandom`. O `ring` requer a série 0.2 e o Genesis habilita a fonte RDRAND nessa mesma biblioteca para o destino sem sistema hospedeiro. O verificador exige a revisão mais nova dessa série e registra a versão geral separadamente. O grafo completo continua fixado no [Cargo.lock](../Cargo.lock). O teste de atualidade não cobre cada dependência transitiva, o firmware, o carregador de inicialização, os demais compiladores ou o simulador.
3. A referência de ELF é o [BusyBox estático do Alpine](busybox.md) no ramo `latest-stable`. O pacote mais antigo cobre o formato de endereços fixos. Os dois ficam fora da imagem do sistema. A verificação inclui a assinatura oficial dos pacotes e as somas de verificação dos executáveis. O processo de obtenção usa a rede do hospedeiro.
4. Se um canal mudar, se um hash divergir ou se a fonte não responder, o alvo retorna erro. Antes de adotar uma versão nova, confira a procedência, ajuste as referências versionadas e repita os testes. Um relatório anterior não comprova a versão atual de um canal.
5. `make musl` inclui a conferência de versões e o conjunto `make windows`. Repete as quatro sessões do BusyBox e consolida as 46 inicializações em `elf.json`. Com o cache previamente preparado, `make musl-offline` permite repetir essas provas sem consultar as versões disponíveis na internet.
6. `make validar` estende esse ensaio com seis inicializações de discos FAT16, quatro de rede local restrita, oito de interface e dezoito testes de inicialização e instalação. Cada disco de entrada é compartilhado entre os testes BIOS e UEFI com a controladora IDE do chipset PIIX3. Duas imagens trazem executáveis e uma traz arquivos truncados dos três formatos. O teste compara as imagens de saída dos painéis, as respostas na serial e o hash do disco antes e depois de cada sessão. O [consolidador](../tools/stable_report.py) exige o mesmo kernel, compara a origem das imagens, os registros e os pixels das capturas nos dois firmwares. Os testes de rede não enviam tráfego à internet. O laboratório testa recusa de emissor desconhecido, redirecionamento e recuperação da navegação. Os de interface conferem os temas claro e escuro, o painel de espaços, duas janelas e a restauração da mesa em quatro tamanhos. O relatório `validacao.json` separa os grupos. A lista `validacao.sha256` permite reconferir os arquivos da rodada.

As provas de compatibilidade, processos e temas podem montar ISOs auxiliares com outras amostras ou resoluções. Os caminhos das bibliotecas do Rust e do cache de pacotes podem aparecer no ELF. Preserve esses caminhos ao comparar o kernel byte a byte. Uma ISO regenerada pode incluir datas diferentes. O manifesto local serve para verificar os arquivos específicos de cada rodada. A bateria de 82 inicializações e a matriz geral `make matrix` têm coberturas diferentes.

## Memória no boot UEFI

A prova adicional de memória inicia o QEMU TCG com OVMF, uma CPU virtual qemu64, máquina pc, placa de vídeo VirtIO, dispositivo EDU, disco IDE com as duas páginas de arquivos e a ISO completa. Usa 128, 160, 192 e 256 MiB em sequência com o mesmo disco de entrada. A meta é alcançar `GENESIS_READY`. Não há medição de consumo em repouso ou teste de capacidade de trabalho nessa prova.

```sh
GENESIS_OUT=out/validacao-nova python3 -B tools/uefi_memory.py
```

O roteiro grava os quatro registros e o arquivo `memoria-uefi/resultados.json` antes de retornar erro se algum tamanho falhar. A bateria principal usa 256 MiB para comparar o mesmo volume FAT16 em BIOS e UEFI. A validação completa inclui as quatro tentativas de diagnóstico, seis inicializações de instalação e persistência com 128 MiB e oito com o módulo da [mídia V2](instalacao.md#o-que-é-gravado) inválido ou ausente. O [conferidor](../tools/boot_report.py) extrai e compara o kernel e o módulo da ISO com o ELF e o pacote regenerado a partir do disco de referência.

O [alocador de páginas](../src/memory.rs) aceita até 128 faixas contíguas úteis do mapa do Limine entre 1 MiB e 4 GiB. Recusa sobreposições com a memória reservada. Para cada pedido contíguo, seleciona a menor faixa suficiente. O campo `MEM pool` da serial informa a soma inicial das faixas aceitas. Os fundos do desktop e do Orbit são descompactados em páginas separadas após a entrada do núcleo. O valor de `MEM pool` inclui essas páginas e as já destinadas ao heap. Não representa memória livre para aplicativos.
