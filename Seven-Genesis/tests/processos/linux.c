/* Linux x86-64, ET_EXEC estático sem biblioteca de execução. */
#include "calculo.h"

char mensagem[40] = "ELF soma=";

static long syscall3(long nr, long a, long b, long c) {
    __asm__ volatile ("syscall" : "+a"(nr) : "D"(a), "S"(b), "d"(c)
                      : "rcx", "r11", "cc", "memory");
    return nr;
}

__attribute__((noreturn, force_align_arg_pointer)) void _start(void) {
    int inicial = usuario();
    long pid = syscall3(39, 0, 0, 0);
    unsigned soma = somar(10);
    unsigned len = formatar(mensagem, soma, pid);
    long escritos = syscall3(1, 1, (long)mensagem, len);
    syscall3(60, pid > 0 && escritos == len && inicial && usuario() ? soma : 1, 0, 0);
    __builtin_unreachable();
}
