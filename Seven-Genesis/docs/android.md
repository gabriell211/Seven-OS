# APKs de laboratório no SevenDroid

O SevenDroid interpreta um subconjunto de Dalvik no próprio kernel. Para verificar a descompressão, coloque [deflate.apk](../tests/android/deflate.apk) no disco de entrada e abra o arquivo com um duplo clique. A amostra envia `APK DEFLATE` para `android.util.Log.i` e devolve **54** ao somar 31 e 23.

## Leitura do APK

O [leitor em Rust](../src/android.rs) aceita exatamente duas entradas, `AndroidManifest.xml` e `classes.dex`. Cada uma pode usar o método ZIP 0, que guarda os bytes diretamente, ou 8, que usa [DEFLATE](https://www.rfc-editor.org/rfc/rfc1951). O manifesto da amostra comprimida usa uma árvore de Huffman dinâmica. O DEX usa uma árvore fixa.

- O arquivo e a soma dos conteúdos expandidos têm limites independentes de 64 KiB.
- Os cabeçalhos locais e o diretório central devem concordar em nome, posição, método, tamanhos e CRC. Este perfil exige sinalizadores zerados e rejeita comentários, descritores de dados, criptografia e ZIP64.
- O descompressor aceita até 256 blocos por entrada, inclusive blocos sem compressão. Cada cópia precisa referenciar bytes já produzidos e caber no tamanho declarado. O bloco final deve terminar no último byte da entrada e produzir o tamanho exato.
- O leitor confere o CRC-32 do conteúdo de cada entrada após a expansão. Em seguida valida o cabeçalho do manifesto binário, o Adler-32 do DEX e as tabelas usadas pelo interpretador.

A função `execute_into` usa 64 KiB temporários na pilha para a expansão. Copia a mensagem para os 96 bytes reservados pelo chamador. A tela do Genesis aceita até 48 caracteres ASCII imprimíveis.

## Alcance

O método de entrada é público, estático, sem parâmetros e retorna um inteiro. O interpretador aceita DEX 039, uma classe, até 16 registradores e 256 unidades de código de 16 bits. A única chamada externa prevista é `Log.i(String, String)`, tratada localmente. Os testes cobrem constantes, operações inteiras, retorno e registro de uma mensagem.

Essas verificações detectam erros de formato e integridade. Elas não autenticam a origem do pacote. O protótipo não oferece instalação de aplicativos, atividades gráficas, ART ou serviços do Android. Restrinja a execução às [amostras do projeto](../tests/android/README.md) na máquina virtual.
