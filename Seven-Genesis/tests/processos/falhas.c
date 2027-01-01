/* Pequenas falhas deliberadas e independentes para o processo de teste. */
__attribute__((noreturn)) void _start(void) {
#if defined(INVALIDA)
    __asm__ volatile ("ud2");
#elif defined(LIMITE)
    for (;;)
        __asm__ volatile ("pause");
#elif defined(NULO)
    /* A instrução explícita evita que GCC troque a leitura nula por ud2. */
    unsigned valor;
    __asm__ volatile ("movl (%%rax), %0" : "=r"(valor) : "a"(0UL) : "memory");
    /* Se a leitura retornasse, o programa terminaria com sucesso indevido. */
    __asm__ volatile ("syscall" : : "a"(60L), "D"(0L) : "rcx", "r11", "memory");
#else
#error "Selecione INVALIDA, LIMITE ou NULO"
#endif
    __builtin_unreachable();
}
