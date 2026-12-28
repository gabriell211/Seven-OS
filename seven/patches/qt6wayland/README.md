# Área de transferência do Seven Desktop

Ao copiar texto com `gtk_clipboard_set_text`, o GTK 3 anuncia a seleção,
oferece `SAVE_TARGETS` e anuncia de novo a mesma fonte com o mesmo número de
série. O Qt Wayland Compositor cancelava a fonte no segundo anúncio. Depois de
receber `cancelled`, o GTK destruía o objeto antes de outra janela conseguir
ler o texto.

O patch mantém a fonte se ela ainda for a mesma. A substituição e a limpeza
continuam cancelando a fonte anterior. O Qt continua enviando as ofertas de
`wl_data_device` ao cliente com foco de teclado. A opção de reter conteúdo
no compositor permanece desligada. Fechar o aplicativo de origem pode
encerrar a oferta.

## Buildroot

A configuração `seven_x86_64_defconfig` define `BR2_GLOBAL_PATCH_DIR`.
O Buildroot 2026.08 aplica o patch ao pacote `qt6wayland` 6.11.1 na
preparação da árvore de fontes. Para uma compilação anterior, execute
`make qt6wayland-dirclean` no ambiente daquele Buildroot e reconstrua
a imagem.

## Debian 13 amd64 com Qt 6.8.2

A base é o [pacote-fonte qt6-wayland 6.8.2-4 do Debian](https://deb.debian.org/debian/pool/main/q/qt6-wayland/qt6-wayland_6.8.2-4.dsc).
O ajuste Debian em `src/client` não afeta o alvo `WaylandCompositor`.
Use as dependências de compilação dessa versão, incluindo os headers privados
de qt6-base e qt6-declarative. O teste também requer GTK 3 e Qt 6 de
desenvolvimento, Qt Wayland, Mesa, Xvfb, xauth, xdotool, dbus-run-session,
wayland-scanner, pkg-config e Python 3.

Na raiz do repositório, com `seven-desktop` já compilado, execute em Bash.
A pasta temporária mantém a biblioteca de teste separada da instalação do
sistema.

```bash
set -eu
repo="$PWD"
desktop="$(realpath /caminho/para/seven-desktop)"
work="$(mktemp -d)"
cd "$work"
file=qt6-wayland_6.8.2.orig.tar.xz
curl -fSLO "https://deb.debian.org/debian/pool/main/q/qt6-wayland/$file"
echo "5e46157908295f2bf924462d8c0855b0508ba338ced9e810891fefa295dc9647  $file" | sha256sum -c -
mkdir src
tar -xf "$file" -C src --strip-components=1
patch -F0 -p1 -d src < "$repo/seven/patches/qt6wayland/0001-preserve-selecting-source.patch"
cmake -S src -B out -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr \
    -DCMAKE_SKIP_RPATH=ON -DQT_BUILD_EXAMPLES=OFF -DQT_BUILD_TESTS=OFF \
    -DFEATURE_wayland_client=OFF \
    -DCMAKE_CXX_FLAGS_RELEASE="-O2 -DNDEBUG -fstack-protector-strong -D_FORTIFY_SOURCE=2 -ffile-prefix-map=$work=." \
    -DCMAKE_SHARED_LINKER_FLAGS="-Wl,-z,relro,-z,now"
cmake --build out --target WaylandCompositor --parallel 2
lib="$work/out/lib/x86_64-linux-gnu"
LD_LIBRARY_PATH="$lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    "$repo/seven/package/seven-desktop/files/tests/run-graphics.sh" "$desktop"
```

O teste abre duas janelas Wayland reais no compositor sob um Xvfb isolado,
alterna o foco com Alt+Tab e verifica texto acentuado nas duas direções.
As marcas de sucesso são `SEVEN_POINTER_OK` e `SEVEN_CLIPBOARD_OK`.
O parâmetro opcional `--pointer-only` restringe o teste aos protocolos de
ponteiro, ícone e entrada de texto.

Na geração de uma imagem Debian, use o arquivo
`libQt6WaylandCompositor.so.6.8.2` no diretório da mesma versão do pacote
`libqt6waylandcompositor6`. Mantenha os demais módulos, plugins e links
simbólicos do Debian. A atualização do pacote pode substituir essa biblioteca.
Ao atualizar o Qt, reaplique a correção na nova árvore, reconstrua e valide a
ABI e a troca de texto. O compositor Qt é distribuído sob a GPL-3.0-only.
Disponibilize o código-fonte correspondente e o patch junto à distribuição.
