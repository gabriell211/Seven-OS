# Catálogo de aplicativos em FAT16

O [controlador IDE](../src/disk.rs) procura um volume FAT16 no primeiro disco IDE do chipset PIIX3 do QEMU. Use a máquina `pc`, com setor lógico de 512 bytes e imagem descartável de entrada. O [leitor](../src/fat.rs) reconhece o volume no início do disco ou na primeira partição FAT16 do MBR. O driver usa identificação e leitura PIO com endereçamento LBA28. Não há gravação no disco de entrada.

## Limites

| Formato do nome curto | Limite por arquivo | Entradas candidatas |
| --- | ---: | ---: |
| ELF ou sem extensão | 3 MiB | 8 |
| EXE | 128 KiB | 8 |
| APK | 128 KiB | 8 |

A raiz do volume é varrida uma vez. A seleção considera a ordem do diretório e ignora nomes curtos repetidos. As extensões da tabela devem estar em maiúsculas no registro FAT. O catálogo não percorre subpastas nem interpreta nomes longos. Cada carregador confere o conteúdo e aplica os próprios limites de memória, formato e funções. Conseguir ler um arquivo inteiro não garante que ele será executado.

A carga das entradas compartilha 8 MiB. A conta usa páginas inteiras de 4 KiB, inclusive para arquivos com tamanho menor que uma página. Cópias com nomes diferentes consomem reservas separadas, mesmo quando os bytes são iguais. O driver deixa pelo menos 16 MiB da reserva física para o restante da inicialização. Qualquer pedido que exceda a cota ou a memória disponível é recusado antes de ler a carga. Arquivos vazios também são recusados. A cota é própria da entrada IDE. As imagens do instalador, os módulos do carregador de inicialização, o perfil pessoal e os arquivos do Terminal têm regras distintas.

## Verificação da mídia

O leitor valida a geometria e a extensão declarada do volume. Para cada arquivo monta uma cadeia com o número exato de clusters exigido pelo tamanho e exige o marcador de fim no último elo. Uma cadeia de 3 MiB com um setor por cluster ocupa no máximo 6.144 identificadores. Cada setor consultado da FAT é guardado na memória durante a varredura. A leitura repetida da mesma entrada retorna sempre o mesmo elo, de modo que um ciclo não pode alcançar o marcador de fim. Com duas cópias da FAT, os valores de cada entrada usada precisam coincidir.

Só depois da validação da cadeia o controlador reserva as páginas de destino. Se a leitura de dados falhar, a entrada não é exposta ao aplicativo. As páginas já concedidas continuam debitadas porque o alocador físico é linear. A próxima entrada pode ser lida se couber no espaço restante.

Para conferir os limites, o tratamento de falhas e a contagem de leituras da FAT, execute na raiz do projeto com o ambiente do [método](metodo.md).

```sh
cargo test --locked --offline fat::tests
```

O caso de 3 MiB gera os setores em memória, compara a carga inteira e exige uma única leitura de cada um dos 25 setores usados em cada cópia da FAT. Outros testes cobrem volume particionado, cadeia fragmentada, ciclos, divergência entre cópias, reserva recusada, estouro de cota e falha após o primeiro setor de dados.
