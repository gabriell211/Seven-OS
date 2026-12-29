# Janelas individuais no Seven OS Aura

A edição Aura com Qt 6.8.2 usa o patch da área de transferência em `seven/patches/qt6wayland` e depois o patch desta pasta. O segundo anuncia a segunda versão do protocolo de janelas, dá nomes persistentes às saídas da sessão e permite liberar recursos de saída. A integração usa o Xwayland Satellite 0.8 para apresentar cada janela X11 separadamente. A biblioteca do compositor precisa ser recompilada com os mesmos parâmetros da imagem.

O utilitário `seven-win-x11` inicia o servidor local de cada aplicativo com um arquivo de autorização privado. O diretório `/usr/libexec/seven-x11` contém o executável `xwayland-satellite` e o script `Xwayland` instalado a partir de `seven/package/seven-win/files`. A imagem inclui a origem, as licenças e o arquivo de código-fonte da versão utilizada em `/usr/share/doc/xwayland-satellite`. Os arquivos de composição do Cloud incluem os detalhes da verificação do pacote.

Esta adaptação destina-se à versão do Qt fornecida no Aura. Outras edições podem usar versões diferentes do compositor. Se a ponte individual estiver ausente, o lançador mantém o modo de tela X11 isolada para compatibilidade.
