/* Compilado com -mabi=ms. As chamadas indiretas passam pela IAT da KERNEL32. */
#include "calculo.h"

extern void *(*__imp_GetStdHandle)(unsigned);
extern int (*__imp_WriteFile)(void *, const void *, unsigned, unsigned *, void *);
extern unsigned (*__imp_GetCurrentProcessId)(void);
extern void (*__imp_ExitProcess)(unsigned);

char mensagem[40] = "EXE soma=";

__attribute__((noreturn)) void inicio(void) {
    int inicial = usuario();
    unsigned pid = __imp_GetCurrentProcessId();
    unsigned soma = somar(12);
    unsigned len = formatar(mensagem, soma, pid);
    unsigned escritos = 0;
    void *saida = __imp_GetStdHandle((unsigned)-11);
    int ok = __imp_WriteFile(saida, mensagem, len, &escritos, 0);
    __imp_ExitProcess(pid && ok && escritos == len && inicial && usuario() ? soma : 1);
    __builtin_unreachable();
}
