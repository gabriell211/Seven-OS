# Como repetir o comparativo

Este protocolo mede uma sessão Live com instrumentação. Use uma máquina de teste. Os scripts rodam sem privilégios administrativos no computador que hospeda as VMs. A sonda de inventário usa os privilégios do sistema convidado e as cargas são executadas com UID e GID 65534, sem grupos suplementares. Não conecte discos pessoais.

## Imagens e preparação

| Arquivo local | Origem | Conferência |
| --- | --- | --- |
| `seven.iso` | [Seven OS Aura 0.4.5, prévia em ZIP](https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/seven-os-aura-0.4.5-x86_64.iso.zip) | [SHA-256 da ISO](https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/seven-os-aura-0.4.5-x86_64.iso.sha256) |
| `ubuntu.iso` | [Ubuntu Desktop 24.04.5.1 amd64](https://releases.ubuntu.com/24.04/ubuntu-24.04.5.1-desktop-amd64.iso) | [Manifesto](https://releases.ubuntu.com/24.04/SHA256SUMS) e [assinatura](https://releases.ubuntu.com/24.04/SHA256SUMS.gpg) |
| `mint.iso` | [Linux Mint 22.3 Cinnamon 64-bit](https://pub.linuxmint.io/stable/22.3/linuxmint-22.3-cinnamon-64bit.iso) | [Manifesto](https://mirrors.kernel.org/linuxmint/stable/22.3/sha256sum.txt) e [assinatura](https://mirrors.kernel.org/linuxmint/stable/22.3/sha256sum.txt.gpg) |

As duas imagens externas são da família de versões com base Ubuntu 24.04 LTS. Na coleta foram conferidas as assinaturas dos manifestos do Ubuntu (`843938DF228D22F7B3742BC0D94AA3F0EFE21092`) e do Mint (`27DEB15644C6B3CF3BD7D291300F846BA25BAE09`). O SHA-256 completo de cada ISO está fixado em [SHA256-ISOS](SHA256-ISOS). Se um espelho substituir a versão, procure o mesmo arquivo em um arquivo histórico e exija o mesmo hash.

Reserve 30 GiB livres. Ferramentas usadas no host x86-64 com glibc incluem Bash, utilitários GNU, GCC 14.2.0, cpio, xorriso, unzip, Python 3.12.14, Pillow 13.0.0 e QEMU 10.0.13 com SeaBIOS. Entre na pasta deste documento. Para conferir apenas as evidências publicadas, pule para a última seção.

1. Salve o ZIP do Seven aqui. Baixe os outros dois arquivos pelos links e dê os nomes da tabela. Opcionalmente, `python3 fetch.py ubuntu 4` e `python3 fetch.py mint 4` baixam por intervalos em espelhos públicos. O número controla as conexões paralelas. Use um diretório sem arquivos parciais de outras versões.
2. Confira o ZIP e extraia a imagem. Os comandos usam Bash e interrompem a preparação em caso de erro.

```bash
set -euo pipefail
z=seven-os-aura-0.4.5-x86_64.iso.zip
echo "6d1caaf76298cab50223f2c41e32b2b48aa112c7a4628348cbfc80f8312633cc  $z" | sha256sum -c -
unzip -p "$z" 'seven-os-aura-0.4.5-x86_64.iso' | dd of=seven.iso bs=1M conv=sparse status=none
sha256sum -c SHA256-ISOS
for sistema in ubuntu mint seven
do
    bash prepare.sh "$sistema" > "$sistema.sha"
done
```

[prepare.sh](prepare.sh) extrai o kernel e o initramfs originais de cada imagem e acrescenta um arquivo cpio à cópia de trabalho. [init-wrap](init-wrap) executa a rotina de inicialização original com uma chamada a [attach](attach) antes de passar para o sistema Live. A chamada copia os testes e o serviço de coleta para a camada gravável em RAM. As ISOs ficam em modo somente leitura. A mídia do Seven mantém a verificação dos blocos da base. Secure Boot, o menu do carregador e a instalação ficam fora desta medição.

## Máquina e ordem de execução

O mesmo host AMD EPYC 9V74 teve cota de quatro CPUs e 16 GiB de memória. Cada VM recebeu duas vCPUs Nehalem, 4.096 MiB, chipset i440fx 10.0, VirtIO VGA, teclado, tablet, rede VirtIO com acesso externo restrito pelo QEMU, áudio Intel HDA com saída silenciosa, USB xHCI e dois discos de prova de 128 MiB. Sem KVM e sem placa gráfica física, o QEMU executou TCG multithread. Não houve login em serviços externos. O host não teve limpeza forçada do cache nem reserva exclusiva de núcleos. Houve uma calibração anterior no Seven para validar as sondas, sem a interface de rede e sem a partida 2D, excluída das medições. Durante parte da sessão do Ubuntu o host também realizou a conferência das fontes do kernel, incluindo extração de arquivos e geração da configuração. A carga do host e a ordem fixa podem afetar os tempos. Para generalizar, repita várias vezes, alterne a ordem e use hardware dedicado.

Execute um sistema por vez, na ordem Ubuntu, Mint e Seven. Cada identificador de execução deve ser novo. A pasta `dados` contém a coleta publicada e a pasta `results` recebe novas execuções.

```bash
python3 run.py ubuntu ubuntu
# Depois de terminar o Ubuntu
python3 run.py mint mint
# Depois de terminar o Mint
python3 run.py seven seven
```

Enquanto cada comando estiver em andamento, acompanhe `results/<nome>/frames/` em um segundo terminal. Localize a primeira captura com **o painel da sessão gráfica e seus controles visíveis**, confirmada pela captura seguinte. Uma tela preta, um logotipo, um fundo isolado ou um cursor são insuficientes. Anote o número do arquivo, em segundos. Marque essa captura assim que a seguinte estiver disponível. Por exemplo, se a primeira válida for `0250.jpg` no Ubuntu, use `python3 marcar.py ubuntu 250`. O programa confere a presença das capturas anterior, escolhida e posterior. Não interaja com a área de trabalho durante a coleta.

### Critérios

- **Inicialização.** O relógio monotônico do host começa imediatamente antes de liberar a CPU em pausa com o comando QMP `cont`. O carregamento dos arquivos pelo processo QEMU já ocorreu. O relógio inclui a passagem da BIOS para o kernel e a preparação da sessão Live. O kernel e o initramfs são carregados diretamente. A verificação integral prévia permite usar `fsck.mode=skip` no Casper. O intervalo publicado começa com a solicitação da captura anterior e termina com a resposta da primeira válida, com amostragem a cada 5 s. Ele indica visibilidade do painel. Não cronometra a primeira interação bem-sucedida com um aplicativo.
- **Memória.** [guest.sh](guest.sh) registra, a cada aproximadamente 5 s do convidado, tempo ligado, MemTotal, MemAvailable, swap usada e contadores de CPU de `/proc/stat`. Cada linha recebe o instante de chegada no host. A RAM é `(MemTotal − MemAvailable) / 1024` em MiB. O primeiro recorte começa 60 s após a marca visual e usa a mediana de seis amostras. Para repouso, [window.py](window.py) seleciona a primeira janela de seis amostras a partir desse ponto com ao menos 80% de CPU ociosa. Calcula-se o delta de idle dividido pelo delta da soma dos oito primeiros contadores. I/O wait fica fora do numerador. Se a condição não ocorrer até a coleta de carga, o repouso fica sem medida. O controlador aguarda no mínimo 100 s e no máximo 360 s após a marca visual. A coluna de swap usa o máximo da janela.
- **Dispositivos.** Verifique a imagem da tela e o registro DRM, os nomes do teclado e do tablet, o controlador de áudio, a interface de rede e os hashes dos primeiros 4.096 bytes de cada disco. Os discos contêm, respectivamente, `bench-usb` e `bench-virtio`, uma quebra de linha e zeros. As duas primeiras linhas dos arquivos `.sha` seguem essa ordem. Detectar um dispositivo é uma evidência mais limitada que executar todas as suas funções em hardware físico.
- **Atualização de pacote.** [transaction.sh](transaction.sh) constrói um pacote simples em duas versões sem dependências ou scripts. Usa uma raiz temporária e um banco de dados isolado do dpkg. Instala a versão 1, rejeita um hash divergente antes de chamar o dpkg, atualiza para 2 e volta para 1. Cada etapa confere estado e conteúdo. O teste com hash inválido avalia a rotina de teste. Não avalia a proteção das lojas. A reversão reinstala uma versão anterior do pacote. A reversão integral do SO com reinicialização exige um ensaio separado em instalações persistentes.
- **Jogo e cena 3D.** [Farol Duplo](partida.md) simula três partidas idênticas de 180 quadros com dois jogadores automáticos. A [cena 3D](graphics.md) mede três rodadas de 20 quadros via EGL e Mesa. As duas cargas desenham fora da tela em 320 × 180 pixels. O resumo compara a mediana de três tempos médios por quadro obtidos dentro do convidado. Menor é melhor para essas cargas. Não há sincronização com monitor, jogo comercial, Proton, anticheat nem GPU física no ensaio.

## Conferência independente

Para validar os arquivos e recalcular o CSV com Python, sem baixar as imagens, execute na pasta do relatório em uma cópia com finais de linha LF.

```bash
sha256sum -c SHA256SUMS
python3 resumo.py dados/ubuntu dados/mint dados/seven | diff -u resumo.csv -
```

Para recalcular a sua coleta use `python3 resumo.py`. O script espera os arquivos `.sha` produzidos pela preparação. A coleta original compilou as duas cargas ao preparar cada imagem e comparou os hashes dos executáveis. Para organizar uma nova publicação, trabalhe em uma cópia separada. Salve a saída do teste complementar abaixo em `ab.log` e execute `python3 coletar.py`. Esse comando substitui as evidências e o CSV na cópia em uso. O código compara a configuração de hardware, verifica os sinais de conclusão e usa as marcas visuais. Veja em cada subpasta os tempos de captura em `frames.tsv`, o comando em `cmd.json`, o início em UTC, a marca `ready`, o instante `go` e a saída em `serial.log`.

Os testes complementares do atualizador do Seven foram executados no host com [o código da revisão fe04e2f](https://github.com/gabriell211/Seven-OS/tree/fe04e2fd9022ad359d848c607d5f891469f7f22f/seven). Em uma cópia dessa revisão, execute `python3 -B seven/tests/test-ab-update.py -v`. Os arquivos do teste e do atualizador foram conferidos contra a revisão. O teste usa diretórios temporários e substitui operações de montagem e acesso a dispositivos. [Saída dos oito testes](dados/ab.log).
