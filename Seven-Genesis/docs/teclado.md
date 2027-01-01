# Teclado PS/2 do Genesis

O driver lê o controlador i8042 por consulta e interpreta os códigos
do conjunto 1. Os testes simulam a sequência física de pressionar e
soltar cada tecla, inclusive durante a leitura de pacotes do mouse.

## Atalhos gráficos

| Tecla | Valor de `Input::Key` | Uso pela interface |
| --- | --- | --- |
| Tab | 9 | Mudar o foco |
| F1 a F6 | 0x11 a 0x16 | Acessar aplicativos |
| F7 | 0x17 | Abrir ou fechar a visão de espaços |
| F8 | 0x18 | Mostrar a mesa ou restaurar as janelas |
| F9 | 0x19 | Abrir o Seven Orbit |
| F10 | 0x1a | Abrir a Lixeira |
| Ctrl + S | 0x1c | Salvar |
| Enter | 10 | Confirmar |
| Esc | 27 | Cancelar ou fechar |
| Backspace | 8 | Apagar |

Ctrl esquerdo e direito geram o mesmo atalho. O código interno de
Ctrl + S é distinto do código de F3. A interface decide quais atalhos
estão ativos em cada tela.

Os [atalhos do Orbit](orbit.md) atuam quando a janela do navegador tem o foco. Nas janelas de sites instalados, Ctrl + R recarrega, as setas verticais percorrem o documento e Esc fecha só o aplicativo. Tab alterna as janelas do espaço.

## Português do Brasil

O driver começa em ABNT2, inclusive no instalador e com um perfil novo.
Uma preferência salva em disco continua válida. A interface pode escolher a disposição americana com
`keys.set_br(false)`. Alternar o layout limpa o acento pendente.
Repetir a opção atual conserva a composição.

| Resultado | Digitação com layout ABNT2 |
| --- | --- |
| ação | A, Ç, til, A, O em minúsculas |
| É | Acento agudo e Shift + E |
| ê | Shift + til e E |
| à | Shift + acento agudo e A |
| ü | Shift + 6 e U |
| ~ | Til e espaço |
| / ou ? | Tecla extra ABNT2 ou AltGr + Q ou W |
| Barra vertical | Shift + barra invertida à esquerda do Z |

Caps Lock e Shift controlam as maiúsculas, inclusive em Ç. Backspace
cancela um acento pendente. Para uma combinação de acento e letra sem
correspondência na tabela, o driver entrega os dois símbolos em sequência.

O texto usa um byte Latin-1 por caractere. A composição atende às
vogais portuguesas com acento agudo, grave, circunflexo ou trema e às
letras A, O e N com til. AltGr cobre um subconjunto das combinações do
ABNT2. O Terminal converte a entrada em UTF-8. A disponibilidade de caracteres
adicionais em aplicativos depende da fonte e do tratamento do texto.

## Reprodução dos testes

```sh
cargo test --locked --offline keyboard::tests
```
