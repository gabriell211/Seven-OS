# Construção dos ícones

Os 36 vetores em [assets/icons](../assets/icons/) e a [marca do Orbit](../assets/orbit/Seven-Orbit.png) geram 85
variantes usadas pelo Genesis. A compilação habitual do kernel Rust usa
[assets/icones.bin](../assets/icones.bin) já pronto. O gerador em C e as
bibliotecas gráficas são ferramentas de montagem no computador de
desenvolvimento.

| Vetores | Caixa de desenho | Tamanhos no Genesis |
| --- | --- | --- |
| search, files, terminal, notes, calc, settings | 128 × 128 | 20 × 20, 32 × 32, 38 × 38 |
| elf, exe, apk | 96 × 112 | 24 × 28, 36 × 42, 72 × 84 |
| cursor | 24 × 28 | 18 × 21 |
| brand | 128 × 128 | 20 × 20, 24 × 24, 32 × 32, 96 × 96 |
| light, contrast, keyboard, clock, disk | 128 × 128 | 32 × 32 |
| launcher, desktop | 128 × 128 | 38 × 38 |
| Seven Orbit, trash, trashfull | PNG de 1254 × 1254 e dois vetores de 256 × 256 | Lados de 18, 20, 22, 24, 26, 28, 32, 38, 64 e 80 px |
| home, system, network, devices, style, spaces, apps, access, security, updates, bluetooth, gearwhite, transparency, dockposition | 28 × 28 | 28 × 28 |
| development, racing | 504 × 224 | 252 × 112 |

O [hexagrama do sistema](../assets/icons/brand.svg) tem seis pontas facetadas em ciano, azul, violeta, rosa, âmbar e verde. O núcleo tem três faces de cristal. A marca tem fundo transparente, sem halo, sombra ou placa no Dock. O arquivo do [atalho de Espaços](../assets/icons/launcher.svg) usa o mesmo desenho. O [teste de identidade](../tools/brand_checks.py) exige vetores idênticos, mede a transparência e a cor de cada ponta em cinco tamanhos e compara os pixels com capturas de BIOS e UEFI.

O [Seven Orbit](orbit.md) usa uma fita violeta e rosa com abertura central. O Dock, a busca e a página inicial usam a mesma arte. O [arquivo ICO](../assets/orbit/Seven-Orbit.ico) inclui sete tamanhos. A [Lixeira](../assets/icons/trash.svg)
tem paredes translúcidas. A variante [com papel](../assets/icons/trashfull.svg)
mantém o mesmo contorno e desenha as folhas atrás da parede frontal. Os três
desenhos ocupam os índices 34, 35 e 36 no atlas, respectivamente.

As exportações [PNG de 1024 px](../assets/identidade/Seven-Genesis.png) e [ICO com dez tamanhos](../assets/identidade/Seven-Genesis.ico) ficam disponíveis para aplicações do projeto. O kernel lê o atlas gerado diretamente dos vetores.

## Gerar e conferir

Na raiz do repositório, execute a primeira linha para atualizar o binário
após modificar um SVG. A segunda regenera os dados em diretório
temporário e exige que todos os bytes coincidam com o arquivo atual.

```sh
bash tools/icons.sh
bash tools/icons.sh --check
bash tools/orbit_icons.sh --check
bash tools/orbit_sky.sh --check
cargo test --locked --offline icons::tests
```

O gerador aceita vetores autossuficientes de até 1 MiB cada, sem URL
base para importar recursos externos. Se algum arquivo faltar, estiver
inválido ou produzir um ícone totalmente transparente, o script para
antes de substituir o arquivo final.

São necessários Bash, um compilador C11, librsvg 2.46 ou posterior,
Cairo, GLib e GObject. Se disponíveis, os cabeçalhos de desenvolvimento
são localizados com `pkg-config`. Há declarações das funções usadas
para ambientes Linux que possuem somente as bibliotecas compartilhadas.
O teste no Cloud usou librsvg 2.60.0, Cairo 1.18.4 e GLib 2.84.4.
O desenho de Desenvolvimento usa DejaVu Sans Mono. Versões diferentes das
fontes e bibliotecas podem produzir pequenas variações nas bordas.

## Transparência e formato

O [gerador](../tools/icons.c) renderiza cada variante separadamente
com largura e altura quatro vezes maiores que as finais. Cada pixel
corresponde à média de dezesseis amostras de cores pré-multiplicadas
pelo alfa. A conversão para RGB direto ocorre depois da soma. Assim
as regiões transparentes não escurecem o contorno. O alfa de saída é
a média arredondada e o RGB é zero quando o alfa é zero.

O atlas GSI1 contém 672.424 bytes. Números de mais de um byte usam
ordem little-endian.

* Os primeiros oito bytes contêm a assinatura ASCII `GSI1` e a
  quantidade de variantes em um inteiro de 32 bits.
* Cada entrada de oito bytes contém o índice de `Icon`, largura,
  altura, um byte reservado em zero e a posição inicial absoluta
  dos pixels em um inteiro de 32 bits.
* Os pixels são RGBA de oito bits por canal, linha a linha,
  da esquerda para a direita e de cima para baixo.

A função [paint](../src/icons.rs) seleciona pela largura exata e envia
XRGB e cobertura de 0 a 256 a `Canvas::dot`. Uma largura sem variante
fica sem desenho. Os testes verificam a sequência e os tamanhos dos
dados, pixels transparentes, opacos e intermediários, composição,
recorte e a preservação do espaço entre as linhas da tela.
