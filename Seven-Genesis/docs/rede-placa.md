# Ethernet e transporte IPv4 do Seven Browser

O Genesis dispõe de [drivers Ethernet para Realtek, Intel e VirtIO](hardware.md). Este guia detalha o modelo PCI RTL8139 legado do QEMU em x86-64. A configuração
prevista tem uma CPU, uma placa de rede e um barramento PCI raiz. O firmware
precisa atribuir ao BAR0 uma faixa de 256 portas de E/S. O driver confere o ID
`10ec:8139`, a faixa de portas e o endereço MAC antes de iniciar o tráfego.

## Configuração da VM

Para habilitar a [navegação](navegacao.md) com saída pela rede do host,
substitua as opções `-cpu qemu64` e `-nic none` da VM pelas opções abaixo.
Use o relógio da VM em UTC com a data correta para a validação de HTTPS.

```sh
-cpu qemu64,+rdrand,vendor=GenuineIntel -nic user,model=rtl8139
```

O cliente usa a instrução RDRAND para obter aleatoriedade. Se a leitura
falhar, a rede fica desativada e a serial registra `REDE indisponivel fonte=RDRAND`.
O QEMU fornece DHCPv4 e saída por NAT. Não é preciso abrir portas de entrada.
Com `-nic none` a placa fica ausente e as páginas locais continuam disponíveis.

Os [ensaios da matriz](metodo.md#matriz-ampliada) usam outra configuração.
O QEMU conecta `-device rtl8139,netdev=eth0` à rede de usuário com
`restrict=on`. As regras `guestfwd` encaminham as conexões do navegador
apenas aos servidores de teste em `127.0.0.1` no host. Os endereços na VM
são `10.0.2.90:8080` para HTTP e, na prova de recusa do certificado,
`10.0.2.91:8443` para HTTPS. Esses serviços duram só o tempo do ensaio.

A presença da placa, o sinal do enlace, a aquisição de endereço e a resposta
de um servidor são condições distintas. O sinal do PHY não confirma acesso
à internet. DNS depende de um servidor informado pelo DHCP. Um endereço
IPv4 numérico dispensa essa consulta. Destinos fora da sub-rede também
precisam de uma rota padrão. Na serial, `PROBE rtl8139 OK` indica que o driver
assumiu a placa. `REDE ipv4=ativo` indica enlace e concessão DHCPv4.

## Driver e DMA

O [driver da placa](../src/net_card.rs) usa E/S por portas, com as
interrupções da RTL8139 mascaradas. A CPU de inicialização consulta os
registradores e controla os buffers. O código não pressupõe remoção a quente,
múltiplas CPUs nem operação simultânea por outro driver.

| Área reservada | Tamanho | Uso |
| --- | --- | --- |
| Recepção | 32 KiB | Anel de quadros com cabeçalho de quatro bytes |
| Transmissão | 4 × 2 KiB | Um buffer por descritor de transmissão |

O alocador fornece dez páginas contíguas e exclusivas abaixo de 4 GiB.
O driver valida a faixa física inteira antes de ativar DMA. As barreiras de
memória separam a entrega dos dados ao controlador da reutilização pela CPU.
Ao descartar a placa, o driver interrompe recepção e transmissão. As páginas
continuam reservadas pelo alocador linear.

- A recepção aceita unicast para o MAC da placa e broadcast. A cada consulta,
  `receive` examina no máximo um quadro. Confere a posição do produtor, o
  estado e o comprimento, inclusive na volta do anel. Descarta os quatro
  bytes do FCS e só entrega o quadro se ele couber inteiro no destino.
- A transmissão aceita entre 14 e 1.514 bytes, com o cabeçalho Ethernet e
  sem FCS. O driver completa quadros pequenos com zeros até 60 bytes.
  `send` informa a conclusão local do descritor. A entrega ao destino
  depende da rede.
- O limite de espera é de 4.096 consultas por reset ou transmissão. Em caso
  de transbordamento, erro de transmissão ou oito consultas consecutivas
  com cabeçalho incompleto, o driver tenta reiniciar a placa. Isso descarta
  a fila. Se o reset falhar, o enlace passa a ser informado como indisponível.

## Interface para o navegador

O [adaptador](../src/net_device.rs) implementa `smoltcp::phy::Device`
para Ethernet. Usa dois buffers de 1.514 bytes, separados da memória DMA.
A MTU IPv4 é de 1.500 bytes. A pilha calcula e valida as somas de verificação
de IPv4, TCP e UDP em software.

O [transporte](../src/transport.rs) requer smoltcp 0.14.0 com
`medium-ethernet`, `proto-ipv4`, `socket-dhcpv4`, `socket-dns` e
`socket-tcp`. O kernel precisa disponibilizar um alocador antes de construir
`transport::new(card, seed)`. A inicialização reserva os três sockets, uma
vaga de consulta DNS e dois buffers TCP de 32 KiB. A memória acompanha a
vida do kernel. Cada navegação reutiliza esses recursos.

| Chamada | Comportamento |
| --- | --- |
| `poll(ms)` | Recebe o tempo monotônico em milissegundos. Processa até 12 quadros de entrada e uma rodada de saída. Gerencia a aquisição e a renovação do DHCP. |
| `linked()` | Consulta o enlace físico da placa virtual. |
| `ready()` | Verifica se há enlace e uma concessão IPv4. |
| `start(host, port)` | Cancela a sessão anterior e inicia uma consulta DNS A ou uma conexão TCP para um IPv4 numérico. Usa uma porta de origem entre 49.152 e 65.535. |
| `connected()` | Indica uma sessão estabelecida ou dados pendentes de leitura após o encerramento remoto. |
| `read` e `write` | Retornam a quantidade efetivamente transferida, inclusive zero se a operação ainda não puder avançar. |
| `closed()` | Permanece falso durante DNS e abertura TCP. Após FIN, só indica fim quando os dados recebidos tiverem sido lidos. |
| `error()` | Distingue falhas de configuração, resolução ou conexão do encerramento normal. |
| `stop()` | Cancela a consulta ou a conexão, descarta a sessão e limpa o erro. |

O transporte permite uma sessão TCP de saída por vez. A aplicação solicita
cada conexão com `start`. O navegador controla o prazo da operação, o TLS e
o HTTP. A pilha não abre um servidor TCP. O [cliente](../src/internet.rs)
entrega a página a um [leitor provisório de HTML](../src/browser.rs)
com suporte limitado. O Gecko ainda não roda no Genesis.
