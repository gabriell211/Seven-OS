# Seven OS Aura, Linux Mint e Ubuntu em modo Live

[Como repetir](METODO.md) · [Resultados em CSV](resumo.csv) · [Kernel e configuração](kernel/) · [Hashes das imagens](SHA256-ISOS) · [Integridade do relatório](SHA256SUMS)

**O Seven OS Aura 0.4.5 exibiu o painel primeiro.** A primeira captura com os controles da sessão foi feita aos 135 segundos, contra 595 no Mint e 1.095 no Ubuntu. **O Mint usou menos RAM em repouso**, cerca de 434 MiB a menos que o Seven. O Ubuntu não atingiu o critério de repouso e apresentou um erro no assistente de instalação.

A coleta ocorreu no Cloud em 30 e 31 de dezembro de 2026, em UTC. Cada imagem teve uma inicialização medida em uma VM nova no mesmo host, com **2 vCPUs e 4 GiB de RAM**, uma de cada vez. O QEMU emulou as CPUs por software. Os valores descrevem este ensaio e não permitem prever os tempos em PCs físicos, classificar a segurança dos sistemas ou declarar um vencedor geral.

## Abertura da sessão e memória

| Sistema e versão | Painel visível | RAM a partir de +60 s | RAM em repouso | CPU ociosa na janela de repouso |
| --- | ---: | ---: | ---: | ---: |
| Seven OS Aura 0.4.5 | 130–135 s | 1.118 MiB | 1.342 MiB | 80,2% |
| Linux Mint 22.3 Cinnamon | 590–595 s | 908 MiB | 908 MiB | 98,0% |
| Ubuntu Desktop 24.04.5.1 | 1.090–1.095 s | 1.146 MiB | Sem medida | Sem medida |

A tela foi capturada a cada cinco segundos. Os intervalos são arredondados. Cada intervalo mostra o tempo entre a última captura sem painel e a primeira com painel. No Seven, o fundo e os atalhos terminaram de aparecer na captura de 140 s. No Mint, o fundo já aparecia aos 455 s. A instalação do Ubuntu não foi iniciada pelo operador.

A coluna de +60 s usa a mediana das primeiras seis amostras após esse prazo. Para repouso, exigimos pelo menos 80% de CPU ociosa em seis amostras consecutivas. O Mint atingiu o critério entre 659,6 e 685,0 s de execução. O Seven atingiu entre 273,5 e 298,7 s. Nenhum deles utilizou swap nessas janelas. A memória do Seven continuou subindo depois de o painel aparecer, o que explica a diferença entre as duas colunas.

**Atenção ao Ubuntu.** O assistente [exibiu um erro](dados/ubuntu/sessao.jpg) após a abertura do painel. A sessão também registrou falha de `snapd.seeded.service` e estado `degraded`. Houve ainda avisos de leitura do disquete virtual vazio durante a partida. A causa do erro do assistente não foi determinada. A CPU seguiu ocupada até o limite de 360 s após o painel. As cargas do Ubuntu ocorreram nessas condições e não servem para classificar seu desempenho típico.

## Jogo automatizado e renderização 3D

Tempos em **milissegundos por quadro**. Menor é melhor. Cada valor é a mediana de três rodadas na mesma sessão. Entre parênteses estão o menor e o maior tempo médio dessas rodadas.

| Sistema | [Partida 2D](partida.md) | [Cena 3D](graphics.md) |
| --- | ---: | ---: |
| Seven OS Aura | 0,0360 (0,0270–0,0658) | 16,02 (14,11–19,09) |
| Linux Mint | 0,0406 (0,0343–0,0576) | 16,78 (14,32–18,02) |
| Ubuntu sob carga | 0,2133 (0,1659–0,3189) | 60,34 (47,96–96,79) |

O Seven registrou as menores medianas. Os intervalos do Seven e do Mint se sobrepõem nas duas cargas. Na cena 3D, a diferença entre as medianas foi de 0,76 ms. Uma sessão por imagem é insuficiente para demonstrar que a vantagem se repete.

A partida de raquetes validou 540 quadros por sistema. O placar foi 6 a 5 e a soma RGB foi `ccdd575b` em todas as rodadas. A cena 3D validou 61 quadros por sistema e produziu a mesma soma final `9b26fc89`. As três sessões usaram Mesa llvmpipe, com acesso direto a `/dev/dri/card0` negado ao usuário de teste. As cargas medem o trabalho de CPU e a renderização fora da tela. Jogos comerciais, GPU física, anticheat, áudio e latência do monitor ficaram fora da medição.

## Dispositivos, atualização e reversão

| Verificação | Seven | Mint | Ubuntu |
| --- | --- | --- | --- |
| Saída gráfica, painel e conexão do monitor virtual | Sim | Sim | Sim |
| Registro de teclado e tablet VirtIO | Sim | Sim | Sim |
| Controlador Intel HDA detectado | Sim | Sim | Sim |
| Link de rede VirtIO ativo em rede restrita | Sim | Sim | Sim |
| Leitura com hash correto de USB e VirtIO Block | 2 de 2 | 2 de 2 | 2 de 2 |
| Instalação, atualização e retorno do pacote local | Passou | Passou | Passou |
| Reversão integral do SO após reiniciar | Não medida | Não medida | Não medida |

A detecção dos dispositivos não garante funcionamento de periféricos físicos ou acesso à internet. O QEMU registrou [dois avisos de entrada VirtIO](dados/seven/qemu.log) no Seven. Não houve teste de digitação ou de movimento. A verificação de armazenamento leu os primeiros 4 KiB de cada disco de prova.

O pacote foi da versão 1 para a 2 e voltou para a 1 em uma pasta temporária. A conferência incluiu o conteúdo e o estado registrado pelo dpkg. O próprio teste rejeitou uma tentativa com hash incorreto. Em separado, passaram [oito testes de lógica e integridade do atualizador A/B do Seven](dados/ab.log), com operações em disco simuladas. Uma comparação de reversão persistente requer instalações em discos separados, uma atualização real de cada sistema e verificação de dados após reiniciar.

## Evidências para conferir a medição

| Sistema | Antes do painel | Primeira captura | Confirmação | Sequência | Registro da VM |
| --- | --- | --- | --- | --- | --- |
| Seven | [130 s](dados/seven/antes.jpg) | [135 s](dados/seven/painel.jpg) | [140 s](dados/seven/confirmacao.jpg) | [Índice](dados/seven/indice.jpg) | [Serial](dados/seven/serial.log) |
| Mint | [590 s](dados/mint/antes.jpg) | [595 s](dados/mint/painel.jpg) | [600 s](dados/mint/confirmacao.jpg) | [Índice](dados/mint/indice.jpg) | [Serial](dados/mint/serial.log) |
| Ubuntu | [1.090 s](dados/ubuntu/antes.jpg) | [1.095 s](dados/ubuntu/painel.jpg) | [1.100 s](dados/ubuntu/confirmacao.jpg) | [Índice](dados/ubuntu/indice.jpg) | [Serial](dados/ubuntu/serial.log) |

Cada índice contém as miniaturas desde o início até a confirmação visual. O [método](METODO.md) inclui as versões, os comandos, os scripts das sondas e a forma de recalcular o CSV. Os arquivos estão disponíveis no repositório independentemente da classificação da prévia no GitHub Releases.
