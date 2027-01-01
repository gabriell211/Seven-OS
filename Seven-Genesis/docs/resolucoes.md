# Resoluções no QEMU

A ISO padrão pede 1024 × 768 com profundidade de 32 bits ao Limine. O
pedido fica na cópia de `limine.conf` dentro da ISO. O arquivo de origem
permanece intacto. A escolha ocorre na montagem da imagem e o firmware
determina os modos disponíveis ao iniciar a máquina virtual.

## Como reproduzir

Na raiz do projeto, com as ferramentas de compilação e teste do README,
execute a bateria adicional.

```sh
python3 -B tools/resolutions.py
```

São três resoluções adicionais, 800 × 600, 1280 × 720 e 1280 × 800. Para
cada uma o roteiro monta uma ISO temporária e inicializa quatro VMs,
combinando BIOS ou UEFI com VirtIO GPU ou framebuffer VGA. O padrão é
executar até duas VMs ao mesmo tempo. Use `--jobs 1` para rodar em sequência.

As imagens ISO temporárias são descartadas ao fim de cada rodada. Os hashes
da ISO e do kernel, capturas PNG, transcrições da serial e resultados por
modo ficam em `out/resolucoes/<largura>x<altura>/`. O resumo da bateria
fica em `out/resolucoes/resultados.json`. Para guardar os arquivos em
outro local use `--out` ou altere a pasta de saída com `GENESIS_OUT`.

Para guardar uma ISO específica e testá-la separadamente do build padrão,
use por exemplo o bloco abaixo em Bash.

```sh
(
  export GENESIS_OUT=out/ensaio-720p GENESIS_RESOLUTION=1280x720
  bash tools/image.sh
  python3 -B tools/check.py
)
```

## Critérios

* A serial e a captura do QEMU devem indicar exatamente a dimensão esperada.
* A área de trabalho deve ter mais de 128 cores e duas capturas estáveis.
  Para cada resolução e driver, o hash SHA-256 dos pixels RGB da área de
  trabalho deve coincidir entre BIOS e UEFI.
* O terminal precisa mudar pelo menos 10% da imagem. O comando `exit`
  deve restabelecer os pixels originais.
* A partir do centro da tela, o mouse PS/2 percorre os três ícones com
  movimentos relativos. Cada programa exige um duplo clique. A prova
  verifica na serial as coordenadas e o retorno da execução, além da
  mudança visual com o painel de saída.

## Limite observado em 1366 × 768

A montagem aceita `GENESIS_RESOLUTION=1366x768`. No ensaio com VGA padrão,
o SeaBIOS voltou a 1024 × 768. O OVMF informou 1366 × 768 na serial e
o QEMU capturou 1360 × 768. Ambos os casos falharam no critério de
dimensão exata. Por esse motivo, esse modo fica fora da bateria padrão.
Para investigar em outro ambiente use
`python3 -B tools/resolutions.py --resolution 1366x768 --out out/ensaio-1366`.
