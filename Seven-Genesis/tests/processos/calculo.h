/* Exercita .data, .bss e a pilha. O vetor volátil exige as leituras e escritas
 * mesmo com otimização, sem embutir a resposta no arquivo. */
volatile unsigned termos[12];

/* O próprio binário confere a permissão antes e depois de chamar o kernel. */
static int usuario(void) {
    unsigned short cs;
    unsigned long flags;
    __asm__ volatile ("mov %%cs, %0; pushfq; popq %1"
                      : "=r"(cs), "=r"(flags) : : "memory");
    return (cs & 3) == 3 && (flags & 0x3200) == 0x200;
}

static unsigned somar(unsigned n) {
    unsigned soma = 0;
    for (unsigned i = 0; i < 12; ++i)
        if (termos[i]) return 0;
    for (unsigned i = 0; i < n; ++i)
        termos[i] = i + 1;
    while (n)
        soma += termos[--n];
    return soma;
}

static char *decimal(char *p, unsigned valor) {
    char digitos[10];
    unsigned n = 0;
    do {
        digitos[n++] = '0' + valor % 10;
        valor /= 10;
    } while (valor);
    while (n)
        *p++ = digitos[--n];
    return p;
}

static unsigned formatar(char *texto, unsigned soma, unsigned pid) {
    char *p = decimal(texto + 9, soma);
    *p++ = ' ';
    *p++ = 'p';
    *p++ = 'i';
    *p++ = 'd';
    *p++ = '=';
    return decimal(p, pid) - texto;
}
