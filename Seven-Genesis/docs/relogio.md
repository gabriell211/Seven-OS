# Relógio da área de trabalho

O [relógio do Genesis](../src/clock.rs) lê a data e a hora do RTC CMOS
da máquina virtual. A indicação segue a hora configurada no dispositivo.
O driver não converte fusos, não usa rede e não ajusta o relógio.

A interface recebe a hora em formato de 24 horas, como `07:05`, e o
calendário em português, como `Quarta-feira, 30 de dezembro`. O dia da
semana é calculado a partir da data gregoriana. O registro de século
usado no QEMU é 0x32. Quando ele está ausente e retorna zero ou 0xFF,
o intervalo adotado é de 2000 a 2099.

## Regras de leitura

- Cada atualização tem um limite de 512 tentativas. Duas leituras
  consecutivas devem concordar, inclusive no segundo e no modo de
  operação. Leituras durante uma atualização do RTC são descartadas.
- O driver interpreta valores binários e BCD e converte o modo de
  12 horas, incluindo meia-noite e meio-dia. Valida os dígitos, os
  limites de cada mês e os anos bissextos.
- Se o RTC não responder de forma consistente ou indicar dados
  inválidos, a hora e a data ficam vazias até a próxima leitura válida.
  A função `refresh()` informa se o texto exibido mudou.
- O registro de dados 0x71 é usado apenas para leitura. O seletor 0x70
  mantém o bit NMI observado no início da consulta e recebe o byte
  original ao final, mesmo em caso de falha. O driver não lê o registro
  C, que reconheceria interrupções pendentes.

Este protótipo usa uma CPU virtual e um único consumidor do seletor.
Em computadores cujo seletor 0x70 seja apenas de escrita, a leitura não
garante o estado real anterior da máscara NMI. Esse caso precisa de
validação e de controle compartilhado do seletor antes de usar o driver
em hardware físico.

## Como verificar

Execute `cargo test --offline --locked clock::tests`. Os testes usam dados
em memória e não acessam portas de hardware no computador anfitrião.
Para comparar capturas entre VMs, é possível definir uma referência no
QEMU com `-rtc base=2026-12-30T14:30:00,clock=vm`. Essa opção determina
o instante inicial da VM e o relógio continua avançando. As capturas
comparadas devem ser obtidas no mesmo minuto do relógio virtual.
