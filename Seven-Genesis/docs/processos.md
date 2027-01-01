# Processos de usuário no Seven OS Genesis

## Caminho do arquivo

O [catálogo](../src/apps.rs) reconhece o formato pelo conteúdo. Um clique isolado deixa o módulo inativo. O segundo clique, os atalhos da janela de arquivos e o comando `run` usam o mesmo despacho. O [carregador ELF64](elf-carga.md) ou o [carregador PE32+](pe-carga.md) produz um [plano de segmentos](../src/image.rs). Os interpretadores antigos de x86 ficam nos testes do host, fora da imagem de inicialização. Os APKs ainda passam por uma implementação parcial de DEX, separada desse caminho.

O [disco de entrada FAT16](fat16.md) admite arquivos ELF de até 3 MiB e EXE ou APK de até 128 KiB. A cota de 8 MiB cobre o catálogo do disco, com arredondamento por arquivo para páginas de 4 KiB. O limite da imagem carregada inclui também áreas sem bytes no arquivo, como a BSS.

## Memória e isolamento

O [gerenciador](../src/process.rs) mantém um processo x86-64 ativo por vez. No primeiro uso, reserva uma [arena](../src/address.rs) de 5.124 KiB e passa a reutilizá-la. O plano admite até 16 segmentos por imagem. Cada página mede 4 KiB.

| Área | Limite |
| --- | --- |
| Imagem ELF64 | 768 páginas, incluindo o preenchimento para alinhar os segmentos |
| Imagem PE32+ de aplicativo ou driver | 256 páginas, incluindo os cabeçalhos |
| Pilha de usuário | 256 KiB |
| Tabelas de paginação | 64 páginas |
| Dados dinâmicos de ELF64 | 512 KiB para `brk` e 1 MiB para `mmap` anônimo |
| Chamadas PE32+ | Uma página de código com as funções vinculadas e a saída |
| Memória dinâmica de aplicativo Win64 | 64 KiB privados |

A pilha e os segmentos recebem páginas próprias, separadas do catálogo. O kernel limpa as tabelas e os quadros usados ao encerrar a tarefa ou interromper a carga. Um diálogo pendente mantém o processo suspenso com a memória preservada até a resposta.

A entrada por `IRETQ` seleciona CPL 3 e mantém IOPL zero. A TSS aponta para uma pilha de interrupção do kernel e oferece pilhas dedicadas para NMI, dupla falha e falha de máquina. A instrução `SYSCALL` transfere o controle ao kernel. O [código de troca](../src/privilege.rs) instala a raiz de paginação e a base de FS do processo. Ao retornar ao kernel, restaura CR3, a base de FS, os registradores do chamador e o estado x87/SSE. O acesso direto à base de FS por instruções FSGSBASE fica desabilitado.

A metade superior do espaço virtual só admite acesso de supervisor. Na metade inferior, o código é executável sem permissão de escrita. A pilha e os dados têm execução desabilitada. Cada buffer de uma chamada precisa caber inteiramente em uma região autorizada. O mapeador também impede que os serviços escrevam em páginas já protegidas por [RELRO](elf-carga.md) ou acessem a página de guarda de `brk`.

## Serviços disponíveis

| Formato | Serviços implementados |
| --- | --- |
| ELF64 estático, incluindo PIE | [Subconjunto da ABI Linux x86-64](elf.md) com argumentos, ambiente, saída de texto, identidade, relógios, memória, base de FS, máscara de sinais e encerramento |
| PE32+ x64 | [33 funções Win64](pe-carga.md) para diálogo, console, escrita, último erro, memória dinâmica, identificadores, relógios, argumentos e caminho do EXE |
| Native x64 | [Quatro funções](drivers.md) para as duas sondagens PCI incorporadas, em perfil separado |

As [pontes de serviços](../src/services.rs) separam as chamadas por perfil. Em ELF, `write` e `writev` aceitam até 4.096 bytes por chamada. O painel mostra uma linha com até 48 caracteres. O diálogo Win64 suspende o programa até a confirmação pelo usuário. No comando de console a confirmação é automática. A resposta volta a EAX e o programa calcula seu próprio código de saída.

## Provas

Execute `make unit iso`, `python3 -B tools/process_checks.py` e `python3 -B tools/compat_checks.py` na mesma pasta de trabalho com `GENESIS_OUT` apontando para uma saída nova. As [fontes de prova](../tests/processos/README.md) usam o GCC e o rust-lld da toolchain Rust. As duas aplicações em C leem CS e as flags da própria CPU antes e depois de chamar o sistema. O êxito exige nível 3, IOPL zero, interrupções habilitadas, BSS zerado e o tamanho correto da escrita. A sequência no arquivo de log também precisa registrar o PID impresso pelo programa.

| Caso de prova | Resultado exigido nas VMs BIOS e UEFI |
| --- | --- |
| ELF com cálculo | Soma 55, PID coerente, saída 55 |
| Win64 com cálculo | Soma 78, PID coerente, saída 78 |
| Instrução inválida | Exceção 6 do processo e retorno à mesa |
| Leitura de endereço nulo | Exceção 14 do processo e retorno à mesa |
| Laço sem saída | Encerramento após 50 interrupções de relógio |
| Diálogo de Win64 | Suspensão, confirmação, retomada e só então saída 1 |

Depois de cada falha induzida, o teste abre o PE e o APK na mesma VM. O painel fecha e os pixels da mesa precisam coincidir com os iniciais. O consolidador separa os programas que iniciaram e falharam dos arquivos truncados recusados antes da entrada em CPL 3.

O [ensaio do BusyBox](busybox.md) exercita separadamente um aplicativo ELF com musl estática, tanto com endereços fixos quanto em PIE. O roteiro verifica os efeitos do nome recebido por duplo clique e dos argumentos enviados pelo [Terminal](terminal.md).

## Restrições

Este é um mecanismo experimental com uma CPU virtual e paginação de quatro níveis. A entrada nativa depende de TSS, NX, SYSCALL, FXSAVE e PIT funcionais. Há limites de 50 interrupções do PIT de 250 Hz e 512 chamadas de sistema por processo. O laço que atende o programa é síncrono. Esses limites restringem a execução das amostras, sem garantir a duração total em segundos. O perfil ELF permite que a biblioteca estática inicialize TLS para a única thread. Ainda faltam escalonamento concorrente, criação de threads, carregamento de bibliotecas compartilhadas, processos gráficos gerais, revisão independente de segurança e testes em hardware físico. Não use arquivos de origem desconhecida.
