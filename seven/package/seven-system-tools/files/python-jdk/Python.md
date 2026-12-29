# Ícone do Python 3

O cartão **Python 3** instala a versão nativa para Linux pelo pacote `python3-full`. O desenho da janela de terminal com as duas serpentes vem de `python.exe` do [instalador oficial do Python 3.15.3 para Windows x64](https://www.python.org/ftp/python/3.15.3/python-3.15.3-amd64.exe). A extração foi estática, sem executar o instalador ou o programa.

O SHA-256 do instalador, `fe13ff24929b14629d05df373260205465162c847e940ecd00afe7a30b182403`, coincide com o publicado pela [Python Software Foundation](https://www.python.org/downloads/release/python-3153/). O teste consultou os registros locais de validação das assinaturas da PSF e dos carimbos de tempo do instalador e do MSI, sem consulta de revogação.

## Imagens

- `python.ico` reúne os 12 recursos de imagem originais. O cabeçalho e o índice do arquivo foram reconstruídos a partir do grupo `RT_GROUP_ICON` nº 1. Cada imagem conserva todos os bytes do recurso `RT_ICON` correspondente. O grupo inclui imagens de 16, 24, 32, 48, 64 e 256 pixels em duas profundidades de cor.
- `python.png` é a cópia direta do recurso nº 7, um PNG transparente de 256 × 256 pixels com 32 bits por pixel. A loja incorpora esse PNG em `python3-full.svg`, sem redimensionar nem recodificar os dados.

Python e o símbolo de duas serpentes são marcas da Python Software Foundation. O uso identifica o Python disponível na loja e não implica endosso do Seven OS pela fundação. Consulte a [política de marcas da PSF](https://www.python.org/psf/trademarks/) e a [licença do CPython](https://docs.python.org/3.15/license.html).

## Reproduzir a extração

Com o instalador oficial, 7-Zip e Python 3, use os comandos abaixo. Os valores de deslocamento e comprimento pertencem à versão identificada pelo SHA-256 acima.

```sh
sha256sum python-3.15.3-amd64.exe
dd if=python-3.15.3-amd64.exe of=payload.cab iflag=skip_bytes,count_bytes skip=902784 count=34942332 bs=1M
7z x -so payload.cab a3 > exe.msi
7z x -so exe.msi python.exe > python.exe
python3 -I extrair-ico.py python.exe
7z x -so python.exe .rsrc/ICON/7 | cmp - python.png
sha256sum python.ico python.png
```

O arquivo `verificacao.log` registra a comparação das imagens, a origem dos recursos e os valores SHA-256.
