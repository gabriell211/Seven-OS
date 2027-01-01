/* Programa de console PE32+. Códigos 1, 2 e 3 indicam respectivamente
 * perda do último erro, falha na escrita ou contagem em unidades incorreta. */
extern void *(*__imp_GetStdHandle)(unsigned);
extern void (*__imp_SetLastError)(unsigned);
extern unsigned (*__imp_GetLastError)(void);
extern int (*__imp_WriteConsoleW)(void *, const unsigned short *, unsigned, unsigned *, void *);
extern void (*__imp_ExitProcess)(unsigned);

const unsigned short texto[] = u"São Paulo, Brasil";
enum { UNIDADES = sizeof(texto) / sizeof(texto[0]) - 1 };

__attribute__((noreturn)) void inicio(void) {
    unsigned escritos = 0;
    unsigned retorno = 1;
    __imp_SetLastError(0xC42308AFu);
    if (__imp_GetLastError() == 0xC42308AFu) {
        void *saida = __imp_GetStdHandle((unsigned)-11);
        int ok = __imp_WriteConsoleW(saida, texto, UNIDADES, &escritos, 0);
        retorno = !ok ? 2 : (escritos != UNIDADES ? 3 : escritos);
    }
    __imp_ExitProcess(retorno);
    __builtin_unreachable();
}
