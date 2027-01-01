# Temporizador e uso de CPU em repouso

O [temporizador](../src/timer.rs) assume o controle de uma CPU x86-64 de teste após a inicialização dos dispositivos. Ele instala uma GDT própria, uma IDT com 256 entradas e configura o PIC para aceitar apenas IRQ0. O canal 0 do PIT usa divisor 4773 para uma frequência nominal de 250 Hz. A calibração do duplo clique usa o canal 2.

Antes de adotar o repouso, o kernel precisa receber três interrupções dentro de um intervalo limitado. Se essa confirmação falhar, ele mascara o PIC e mantém a consulta dos dispositivos. O log distingue os dois caminhos. O laço de eventos executa a sequência `sti`, `hlt`, `cli` quando as filas de entrada de PS/2 e COM1 estão vazias. O tratador de IRQ0 incrementa um contador, reconhece a interrupção e retorna com `iretq`. As outras interrupções ficam mascaradas. Uma exceção inesperada leva a uma parada com diagnóstico, sem tentativa de retomar um estado desconhecido.

O relógio da barra vem do RTC. A frequência do PIT não determina a hora de calendário. Os aplicativos ainda compartilham um laço de eventos. O repouso entre consultas não implementa escalonamento preemptivo, proteção de memória entre aplicativos, suporte a múltiplos núcleos ou recuperação de falhas por processo.

## Medição reproduzível

Uma execução isolada de [idle_checks.py](../tools/idle_checks.py) usa uma VM por vez. O roteiro lê o tempo de CPU do processo do QEMU e da thread de vCPU em `/proc` no host por 2,5 segundos. O indicador é uma porcentagem do tempo de um núcleo lógico. Após a medição, nove consultas pelo monitor do QEMU verificam o estado HLT. O roteiro envia F3 e Esc, mede o intervalo até a confirmação na serial e exige que a janela apareça e que a mesa volte a ser idêntica à inicial. Esses intervalos não incluem o custo de exibir o último quadro.

Na raiz do projeto, com a ISO já construída na saída indicada, execute uma das opções.

```sh
python3 -B tools/idle_checks.py
python3 -B tools/idle_checks.py --baseline out/espacos-03/seven-genesis.iso
```

A segunda opção exige a imagem de laboratório anterior à inclusão do temporizador. Acrescenta um boot de referência por firmware. As duas máquinas usam a mesma configuração dentro de cada par. O ensaio compara duas compilações do Genesis, não outros sistemas operacionais. Versões do kernel, emissão de vídeo e carga do host podem variar. Uma observação curta não substitui medições repetidas de fluidez, consumo elétrico ou tempo de bateria.
