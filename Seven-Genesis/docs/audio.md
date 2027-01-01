# Som de teste no Seven Genesis

A saída aceita o controlador **Intel AC'97 PCI 8086:2415** emulado pelo QEMU. O Genesis inicializa a placa sem tocar som. Em Configurações, a barra de volume passa a usar o dispositivo detectado. Se ele estiver ausente, o painel indica **Sem saída**. O alto-falante na barra superior aparece somente quando o driver está disponível.

## Controles

| Local | Ação |
| --- | --- |
| Alto-falante na barra superior | Abre Visão geral |
| Controle Volume em Visão geral | Clique ou arraste entre 0 e 100%. Soltar o botão testa o nível selecionado |
| Ícone junto a Volume ou tecla M | Silencia ou restaura o último nível não nulo da sessão |
| Teclas + e − em Visão geral | Ajustam em passos de cinco pontos |
| Tecla V em Visão geral ou linha Áudio em Dispositivos | Testa o nível atual |

O nível inicial é 40%. Se houver disco pessoal gravável, mudar o nível grava a preferência global no [perfil](persistencia.md). A opção de testar o nível já salvo não provoca outra gravação. Ao reiniciar com o som salvo em zero, o sistema continua mudo até uma ação do usuário. Nesse caso, M restaura 40%.

## Implementação

O [driver em Rust](../src/audio.rs) valida dois intervalos de portas de E/S, o identificador PCI, a presença do codec e o endereço físico de DMA. A área de 40 KiB abaixo de 4 GiB contém a lista de descritores e as amostras. O dispositivo lê um descritor e não grava na memória da sessão. O driver mantém a captura e as interrupções de áudio desativadas.

Há um único fluxo de teste estéreo de 48 kHz, com amostras inteiras de 16 bits. O sinal de 750 Hz dura 200 ms e inclui duas rampas de 10 ms. O ganho digital varia com o nível selecionado. O modo mudo fornece zeros e ativa o silêncio no mixer. Antes de reutilizar a área, o kernel interrompe o fluxo e confirma a parada. Ao fim da lista, o laço da mesa desativa a saída do controlador. Sem essa intervenção a placa emulada pode continuar transmitindo silêncio indefinidamente.

O teste cobre apenas esse sinal. Ainda faltam uma API de áudio para aplicativos, reprodução de arquivos, mixagem, microfone, dispositivos USB e Bluetooth e suporte a outras placas. Não há medição em alto-falantes físicos.

## Repetir no Cloud

Com as variáveis de ambiente do [método](metodo.md) e os mesmos pré-requisitos do kernel, use uma pasta de saída nova.

```sh
export GENESIS_OUT="$(mktemp -d "$PWD/out/som.XXXXXXXX")"
make unit iso
python3 -B tools/audio_checks.py
python3 -B tools/audio_navigation.py
python3 -B tools/audio_profile_checks.py
```

O gravador `wav` recebe a saída da placa emulada em um arquivo privado de cada VM. Não se abre o áudio físico do computador. O QEMU pode indicar que não conseguiu criar entradas para `ac97.pi` e `ac97.mc`. Essas entradas correspondem à captura de linha e de microfone, indisponíveis no gravador de saída.

O [primeiro ensaio](../tools/audio_checks.py) testa o controle em BIOS e UEFI. A sequência completa é 40%, 80%, 0%, 80% e 0%. Cada ação deve terminar uma transferência. O ensaio lê o WAV finalizado e exige canais iguais, três sinais com frequência de 750 ± 5 Hz, duração ativa de 175 a 225 ms, razão entre os dois primeiros picos de 1,9 a 2,1, recuperação do terceiro pico com desvio de até 5% e pelo menos 100 ms de silêncio após cada ação de silenciar. A ativação e desativação do dispositivo podem omitir intervalos inativos no arquivo.

O [teste de navegação](../tools/audio_navigation.py) usa o alto-falante na barra superior, arrasta o controle de volume até 65%, verifica se há apenas uma reprodução ao soltar, aumenta e reduz o nível pelo teclado, silencia e restaura pelo ícone e aciona o teste pela página Dispositivos.

O [teste de persistência](../tools/audio_profile_checks.py) grava o volume a 80% em BIOS, confere a estrutura e os CRCs do disco, reabre o mesmo perfil em UEFI e compara a barra, o pico do som e os bytes do disco após pressionar V. As capturas e os WAV ficam nas subpastas `audio`, `audio_controles` e `audio_perfil`. O [consolidador](../tools/report.py) recalcula os hashes e as métricas a partir dos arquivos da matriz.
