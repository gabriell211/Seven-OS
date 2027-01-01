# Provas de Notas e do disco pessoal

O roteiro [desktop_checks.py](../tools/desktop_checks.py) inicia cinco
máquinas virtuais descartáveis, usando a ISO do projeto e placas VirtIO.
A entrada usa o teclado virtual do QEMU. A verificação combina capturas
da tela, mensagens na porta serial e leitura dos arquivos RAW de teste.

## Reprodução

Com a ISO já montada e as dependências de QEMU disponíveis, execute na
raiz do projeto.

```sh
python3 -B tools/desktop_checks.py
```

O script usa `out/seven-genesis.iso`. A variável `GENESIS_OUT` muda a
pasta da imagem e das evidências. Para uma ISO com outra resolução,
informe também `GENESIS_RESOLUTION` igual ao valor usado na montagem.

## Casos

| Pasta em `out/mesa` | Condição e resultado exigido |
| --- | --- |
| `gravar` | Em BIOS, abrir Notas com F4, digitar `genesis`, salvar com Ctrl + S, fechar e mudar o tema com F6 e T. A primeira geração deve conter o tema escuro, a segunda o tema claro e ambas a mesma nota. |
| `reabrir` | Iniciar em UEFI com o mesmo arquivo RAW. O ambiente claro e a janela de Notas devem reproduzir os pixels das capturas em BIOS. |
| `recuperar` | Em uma cópia, alterar um byte da nota da segunda geração e preservar o CRC original. Ao iniciar em BIOS, o sistema deve escolher a primeira geração íntegra e restaurar a nota no tema anterior. |
| `recusar` | Usar um disco de mesmo tamanho sem o marcador de autorização do Genesis. Após tentar salvar uma nota, o arquivo inteiro deve manter o mesmo SHA-256. |
| `abnt2` | Sem disco pessoal, ativar o layout brasileiro com F6 e B. Em Notas, digitar a sequência de teclas de `ação`, guardar a captura e apagar os quatro caracteres com Backspace. |

Após as duas gravações o script reconstrói no host os bytes esperados
dos dois registros, calcula os CRCs e compara o arquivo inteiro de 8 MiB,
incluindo o espaço reservado. Cada registro contém um cabeçalho e dois
setores de dados. Os 16 bytes úteis de cada geração correspondem a nove
bytes do perfil e sete da nota. Os CRCs ajudam a detectar corrupção
acidental. Eles não autenticam quem modificou os dados.

O diretório de cada caso conserva as capturas PNG e os registros da
serial. O arquivo `out/mesa/resultados.json` reúne os hashes e os casos
aprovados ao concluir a bateria. Os discos temporários são descartados
automaticamente. O teste de teclado verifica a alteração visual e a edição
de quatro caracteres. A confirmação dos códigos exatos em Latin-1 faz
parte dos [testes unitários de teclado](teclado.md).
