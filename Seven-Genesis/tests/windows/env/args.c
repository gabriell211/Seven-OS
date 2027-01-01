/* Imprime os dados reais que o Genesis entregou ao processo. */
typedef unsigned short W;
extern const W *(*__imp_GetCommandLineW)(void);
extern const unsigned char *(*__imp_GetCommandLineA)(void);
extern unsigned int (*__imp_GetLastError)(void);
extern void (*__imp_SetLastError)(unsigned int);
extern void (*__imp_OutputDebugStringW)(const W *);

unsigned int inicio(void) {
    if (__imp_GetLastError() != 0) return 1;
    const W *w = __imp_GetCommandLineW();
    const unsigned char *a = __imp_GetCommandLineA();
    if (!w || !a || !*w) return 2;
    for (unsigned i = 0; i < 48; ++i) {
        if (a[i] != w[i]) return 3;
        if (!a[i]) {
            /* A próxima execução deve começar com o erro zerado. */
            __imp_SetLastError(0x1234abcd);
            __imp_OutputDebugStringW(w);
            return 42;
        }
    }
    return 4;
}
