# Dados do parser de HTML do Gecko

Origem na árvore oficial [mozilla-firefox/firefox](https://github.com/mozilla-firefox/firefox/tree/release/parser/html). A consulta da ramificação release retornou a versão 162.0.3 em browser/config/version.txt. Os identificadores Git dos conteúdos obtidos são:

| Arquivo | Objeto Git |
| --- | --- |
| nsHtml5NamedCharactersInclude.inc | 1d178937a44cf474bcb5021613e832e05e815078 |
| nsHtml5NamedCharacters.cpp | 75b9bc66562d41dc2ec8446ba3d37ed325f379dd |
| version.txt | 0b9a63bb1ea1257aca0cb6381fbe409f2b536547 |

Os arquivos foram conservados com seus avisos. O gerador `tools/gecko_chars.py` valida o SHA-256 antes de extrair as tabelas de referências de caracteres e os 32 mapeamentos de substituição para referências numéricas. Não compila o C++ do Gecko. A biblioteca encoding_rs 0.8.44 é a mesma versão declarada no [manifesto do Firefox](https://github.com/mozilla-firefox/firefox/blob/release/third_party/rust/encoding_rs/Cargo.toml), objeto ae7767509ade577e02dd5400c8fbf89f67630963. O Cargo verifica o pacote pelo hash em Cargo.lock. A integração destes componentes não equivale a executar o Gecko completo.
