# Ensaio de renderização 3D por software

Use executáveis x86-64 idênticos nas três máquinas virtuais e confira o SHA-256.
Cada sistema fornece as bibliotecas `libEGL.so.1` e `libGLESv2.so.2` (com alternativa `libGL.so.1` se faltar a segunda).
O perfil Mesa deve permitir a criação de uma superfície EGL fora da tela.

```sh
gcc -O2 graphics.c -o graphics -lm -ldl
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 ./graphics
```

O teste usa cinco cubos com projeção em perspectiva, iluminação por face,
rotação e deslocamento. A superfície tem 320 × 180 pixels e profundidade de
pelo menos 16 bits. O programa solicita uma linha de execução de trabalho
ao llvmpipe e desativa o cache de shaders em disco.

Após um quadro de aquecimento, cada uma das três rodadas repete os mesmos
20 quadros. O tempo monotônico cobre as transformações, os comandos de desenho
e a espera pelo término de cada quadro em `glFinish`. A leitura de todos os
pixels ocorre fora do intervalo cronometrado. O programa rejeita imagens com
cobertura insuficiente ou excessiva e somas idênticas em quadros consecutivos.
Essas verificações ajudam a detectar cenas vazias ou congeladas.

Aceite apenas saídas com código zero e `GRAPH OK quadros_validados=61`.
Compare a mediana das três medições de `ms_quadro`. Valores menores indicam
menor tempo por quadro neste ensaio. Registre também o renderizador, a versão
da biblioteca, a profundidade e as três medições originais. Se um sistema
não oferecer o componente solicitado, registre o erro e deixe a medição em
branco.

O resultado caracteriza esta cena sintética no processador virtualizado.
Não permite estimar a taxa de quadros de um jogo, a aceleração de uma placa
de vídeo física ou a fluidez da área de trabalho.
