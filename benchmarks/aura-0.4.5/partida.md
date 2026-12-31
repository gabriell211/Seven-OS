# Farol Duplo

Dois jogadores automáticos disputam uma partida de raquetes em uma quadra
de 320 × 180 pixels. A bola vale dois pontos quando cruza a passagem amarela
em movimento, até a próxima defesa. Os dois jogadores têm velocidades e
tempos de reação diferentes. A partida termina após 180 quadros.

## Reprodução

Use o mesmo binário nas três máquinas com arquitetura e
libc compatíveis. A partida dispensa rede, janela, áudio e placa de vídeo.

```sh
gcc -O2 partida.c -o partida
sha256sum partida.c partida
./partida
```

Cada execução repete a partida três vezes. A física inteira avança dois
passos por quadro. O relógio monotônico mede as decisões dos jogadores,
as colisões, a pontuação e o desenho completo no framebuffer RGB de 24 bits.
Fora do intervalo medido, o programa calcula uma soma FNV-1a de 32 bits
sobre os bytes de todos os quadros na ordem em que foram desenhados.

Cada repetição deve produzir vitória turquesa por 6 a 5, duas defesas,
um bônus e a soma `ccdd575b`. O teste só termina com sucesso quando
imprime `PARTIDA OK quadros_validados=540` e devolve código zero.

Registre as três medições de `ms_quadro` e compare as medianas. Menor tempo
significa menor custo por quadro nesta partida em memória. O resultado
não mede a apresentação na tela nem prevê o desempenho de jogos comerciais.
