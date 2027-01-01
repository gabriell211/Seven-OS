# Terminal Genesis

Pressione **Enter** na tela inicial. A mesma sessão recebe caracteres do teclado PS/2 no [mapa selecionado](teclado.md) e da porta serial COM1. A serial usa 115200 8N1. Envie LF para começar e LF para confirmar uma linha. **Esc** ou `exit` retorna ao catálogo. Os arquivos em RAM continuam disponíveis até reiniciar a VM. Cada espaço mantém uma sessão própria do terminal, com histórico, variáveis e arquivos em RAM. A serial compartilha os eventos de teclado com o aplicativo em foco.

## Comandos

Os nomes aceitam maiúsculas ou minúsculas. Cada operação tem um nome. O teclado padrão é o brasileiro ABNT2. As linhas em memória usam UTF-8 dentro do repertório imprimível Latin-1. Os comandos foram implementados em Rust e têm a sintaxe e os limites documentados abaixo. Ele não incorpora o interpretador Bash, o PowerShell, o .NET ou módulos externos.

| Área | Operações |
| --- | --- |
| Sessão | `help` mostra o resumo. `history` lista até 12 comandos. `clear` limpa a tela. `exit` volta ao catálogo. |
| Máquina | `uname` mostra versão, CPU alvo e firmware. `free` informa a área gerenciada pelo alocador. `lspci` lista os drivers PCI ativos. A variante `lspci windows` executa os diagnósticos isolados de EDU e vídeo VirtIO e exibe a presença ou ausência dos dispositivos. |
| Programas | `apps` exibe os formatos e tamanhos da página atual do catálogo. `run elf [argumentos]`, `run exe [argumentos]` ou `run apk` abre o arquivo correspondente dessa página. |
| Pastas | `pwd`, `cd [pasta]`, `ls [caminho]`, `mkdir pasta`, `rmdir pasta`. Sem argumento, `cd` volta à raiz. |
| Arquivos | `touch arquivo`, `cat arquivo`, `cp origem destino`, `mv origem destino`, `rm arquivo`. Sem remoção recursiva. Cópia e movimentação recusam sobrescrita. |
| Conteúdo | `Set-Content arquivo texto` grava. `Add-Content arquivo texto` acrescenta uma linha. `Test-Path caminho` informa se existe. |
| Caminhos | `basename caminho` mostra o último nome. `dirname caminho` mostra a parte anterior. |
| Dados | `echo texto` emite uma linha. `printf texto` divide no escape `\n`. `seq inicio fim` gera até 12 números crescentes. `expr A operador B` calcula com inteiros de 64 bits e aceita `+ - * / % = < >`. |
| Variáveis | `Set-Variable nome valor`, `Get-Variable [nome]`, `Remove-Variable nome`. Use `$nome` nos argumentos. Até seis variáveis com nomes de até 16 caracteres. |
| Roteiros | `source arquivo` processa até 12 linhas do arquivo em RAM. Ignora linhas em branco e comentários iniciados por `#`. Não permite chamar outro roteiro. |
| Filtros após `|` | `sort` ordena, `uniq` remove repetições adjacentes, `head [n]` e `tail [n]` extraem as primeiras ou últimas linhas. `grep texto` busca uma sequência literal. |
| Edição após `|` | `cut inicio fim` usa posições a partir de 1, inclusive. `tr a b` troca um caractere por outro. `rev` inverte a linha. |
| Agregação após `|` | `Measure-Object` conta linhas, palavras e bytes. `Join-String [separador]` reúne linhas. `Group-Object` conta ocorrências sem diferenciar a caixa das letras. |

As etapas de um encadeamento são separadas por `|`. O máximo é de seis etapas e 12 linhas de 48 caracteres por etapa. A entrada aceita até 48 caracteres. O sistema em RAM permite 15 arquivos ou pastas no total, nomes de até 16 bytes e 120 bytes por arquivo. O comando `rm` envia o arquivo para a [Lixeira](utilitarios.md) da sessão. Abra com F10 e pressione Enter para restaurar o item selecionado. `test-path` retorna `Verdadeiro` ou `Falso`. A árvore em RAM e o catálogo de programas são independentes. Os comandos não oferecem aspas de shell, expansão de curingas, processos em segundo plano, objetos do PowerShell ou scripts Bash arbitrários.

## Argumentos de programas EXE

Use `run exe` para iniciar o EXE da página atual pelo terminal. O programa recebe um caminho virtual, como `C:\ARGS.EXE`. O [ambiente Win64](windows.md#ambiente-do-processo) expõe a linha inteira ao aplicativo. O próprio aplicativo interpreta aspas e espaços. A expansão de variáveis e os filtros com `|` pertencem ao terminal e ocorrem antes dessa etapa.

O [teste de argumentos](../tools/win_args_checks.py) monta um EXE em C que devolve a linha recebida. Por exemplo, `run exe "ação sete" 42` deve mostrar `C:\ARGS.EXE "ação sete" 42` com acentos e aspas. O terminal limita a linha digitada a 48 caracteres. O duplo clique envia apenas o caminho do executável.

## Argumentos de programas ELF

Na tela do catálogo, use **Espaço** para mudar de página e **Enter** para abrir o terminal. O comando `run elf` usa o mesmo arquivo que o duplo clique no ícone ELF da página. O programa recebe o nome em minúsculas ASCII, sem o sufixo `.elf`. Assim, um executável como o BusyBox pode escolher sua função pelo nome. O duplo clique passa somente esse nome em `argv[0]`.

Depois de `run elf` cabem até 15 argumentos adicionais, dentro do limite de 48 caracteres da linha inteira. O terminal expande as variáveis antes de chamar o programa. A [ABI de ELF](elf.md) separa os argumentos pelos espaços em branco ASCII e preserva a caixa das letras. O caractere `*` é literal. A barra vertical `|` inicia um filtro do terminal. O perfil APK recusa argumentos adicionais.

Para reproduzir os exemplos abaixo, prepare o [disco de ensaio do BusyBox](busybox.md) e selecione a página de `BUSYBOX.ELF`. Esse arquivo fica fora da ISO padrão.

```text
run elf expr 7 * 6
run elf uname -m
run elf id -u
```

As saídas esperadas são `42`, `x86_64` e `1000`. Quando o programa termina, o terminal mostra a primeira linha de texto, limitada a 48 caracteres, e o código de saída em outra linha, por exemplo `Retorno 0`. O processo ELF recebe fim de arquivo ao ler a entrada padrão. Ele não tem acesso aos arquivos em RAM do terminal. O ambiente contém apenas `TZ=UTC0` e `LANG=C`.

## Exemplos reproduzíveis

```text
mkdir docs
cd docs
Set-Content lista beta
Add-Content lista alfa
cat lista | sort | head 1
Set-Variable x 7
expr $x * 6
seq 1 3 | Join-String +
Set-Content roteiro echo inicio
Add-Content roteiro expr 3 + 2
source roteiro
run apk
```

A ordenação entrega `alfa`, a conta devolve `42` e a junção produz `1+2+3`. O roteiro imprime `inicio` e `5`. O comando final lê o APK de laboratório presente na mídia.
