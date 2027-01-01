# SevenDroid no Seven Genesis

As quatro amostras exercitam o [perfil SevenDroid](../../docs/android.md). Cada APK contém um manifesto binário e um DEX 039. A amostra `normal.apk` usa `org.seven.math.Calc.calcular()I`. As demais usam `org.seven.genesis.Probe.run()I`.

| Amostra | Instruções | Saída | Retorno |
| --- | --- | --- | --- |
| `prova.apk` | Dois `const/16`, `add-int` e `return` | Nenhuma | 19 + 23 = 42 |
| `saida.apk` | Dois `const-string` e um `invoke-static`, seguidos do mesmo cálculo | `Ola do APK` | 19 + 23 = 42 |
| `normal.apk` | Registro de mensagem e multiplicação com `const/4`, `const`, `mul-int` e `return` | `Outro APK` | 7 × 5 = 35 |
| `deflate.apk` | Manifesto e DEX comprimidos, uma chamada a `Log.i` e uma soma | `APK DEFLATE` | 31 + 23 = 54 |

A segunda amostra chama `android.util.Log.i("Seven", "Ola do APK")`. O interpretador resolve o tipo, o nome e a assinatura do método nas tabelas DEX. Ao executar a chamada, lê as duas strings dos registradores e encaminha somente a mensagem ao serviço de saída do Genesis. O código de teste descarta o retorno de `Log.i`. A amostra calcula o próprio resultado em seguida.

Nos testes unitários, a troca do primeiro operando por −32 produz −9. Alterar o texto do DEX também muda a saída. Ao retirar as instruções de registro de mensagem, a saída fica vazia, mesmo com o texto e a referência a `Log.i` ainda presentes no DEX. Os testes também rejeitam instruções truncadas, registradores inválidos, caracteres de controle e chamadas com assinatura incorreta.

## Reprodução

Execute na raiz do projeto. O gerador usa somente a biblioteca padrão do Python 3. O primeiro comando reconstrói as quatro amostras em memória, confere o ZIP, o Adler-32 e o SHA-1 de cada DEX e compara os bytes com os APKs salvos. O segundo testa a interpretação em Rust no computador de desenvolvimento.

```sh
python3 tests/android/build.py --check
cargo test --offline --locked sevendroid
```

Para recriar os quatro arquivos, execute `python3 tests/android/build.py` sem argumentos. Para uma conferência independente e opcional dos quatro manifestos e das instruções, use um ambiente Python com `androguard==4.1.3` e execute `python3 tests/android/verify.py`. O kernel não depende desse pacote.

## Limites

- Os manifestos declaram SDK mínimo 28 e SDK alvo 37. O alvo identifica a versão de referência das amostras. Ele não comprova a execução do Android 17.
- Os APKs de laboratório não têm assinatura de distribuição, atividade inicial ou interface gráfica.
- O leitor aceita ZIP com duas entradas gravadas diretamente ou comprimidas por DEFLATE. Tanto o arquivo como a soma dos conteúdos descomprimidos têm limite de 64 KiB. Compara os diretórios e confere o CRC-32 dos dados, o cabeçalho do manifesto binário e o Adler-32 do DEX. O verificador opcional no computador de desenvolvimento lê os atributos do XML.
- A resolução exige uma classe com um único método direto público e estático, sem parâmetros, que retorne inteiro. O nome do método pode variar. São aceitas também operações aritméticas e lógicas inteiras dos códigos de operação de 0x90 a 0x9a. O interpretador admite até 16 registradores, 256 unidades de código de 16 bits, strings ASCII imprimíveis de 1 a 96 bytes e uma chamada a `Log.i(String, String)`. Não há saltos, chamadas arbitrárias ou execução de código nativo.
- Integridade estrutural não autentica a origem dos APKs. O protótipo não inclui ART, Binder, serviços do Android, instalação de aplicativos ou isolamento de processos. O uso se restringe às amostras próprias na VM.

## Referências

- [DEFLATE, RFC 1951](https://www.rfc-editor.org/rfc/rfc1951)
- [Formato DEX](https://source.android.com/docs/core/runtime/dex-format)
- [Instruções Dalvik](https://source.android.com/docs/core/runtime/dalvik-bytecode)
- [Método Log.i](https://developer.android.com/reference/android/util/Log#i(java.lang.String,%20java.lang.String))
- [Declaração de SDK no manifesto](https://developer.android.com/guide/topics/manifest/uses-sdk-element)
