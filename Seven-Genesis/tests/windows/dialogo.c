/* ABI x64 da Microsoft. Os dois argumentos de texto são cadeias UTF-16LE
 * terminadas com zero. A própria caixa determina o código de saída. */
extern int (*__imp_MessageBoxW)(void *, const unsigned short *, const unsigned short *, unsigned);
extern void (*__imp_ExitProcess)(unsigned);

const unsigned short mensagem[] = u"Olá, ação no Seven!";
const unsigned short titulo[] = u"Diálogo Win64";

__attribute__((noreturn)) void inicio(void) {
    int resposta = __imp_MessageBoxW(0, mensagem, titulo, 0);
    __imp_ExitProcess(resposta);
    __builtin_unreachable();
}
