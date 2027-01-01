/* Verifica o contrato visível a um aplicativo pela ABI x64, sem CRT. */
typedef unsigned int DWORD;
typedef unsigned long long U64;
typedef unsigned short W;
typedef unsigned char U8;

extern DWORD (*__imp_GetCurrentProcessId)(void);
extern DWORD (*__imp_GetCurrentThreadId)(void);
extern void *(*__imp_GetProcessHeap)(void);
extern DWORD (*__imp_GetLastError)(void);
extern void (*__imp_SetLastError)(DWORD);
extern W *(*__imp_GetCommandLineW)(void);
extern char *(*__imp_GetCommandLineA)(void);
extern void *(*__imp_GetModuleHandleW)(const W *);
extern void *(*__imp_GetModuleHandleA)(const char *);
extern DWORD (*__imp_GetModuleFileNameW)(void *, W *, DWORD);
extern DWORD (*__imp_GetModuleFileNameA)(void *, char *, DWORD);
extern void (*__imp_OutputDebugStringW)(const W *);
extern void (*__imp_ExitProcess)(DWORD);

const W mensagem[] = u"Ambiente Win64 válido";
const char arquivo[] = "C:\\AMBIENTE.EXE";
const W nome[] = u"ambiente.exe";
#define TAM (sizeof(arquivo) - 1)

static DWORD conferir(void) {
    U8 *teb;
    __asm__ volatile ("movq %%gs:0x30, %0" : "=r" (teb) : : "memory");
    if (!teb || *(U8 **)(teb + 0x30) != teb) return 1;
    U8 *peb = *(U8 **)(teb + 0x60);
    if (!peb) return 2;
    U8 *params = *(U8 **)(peb + 0x20);
    U8 *base = *(U8 **)(peb + 0x10);
    if (!params || !base || base[0] != 'M' || base[1] != 'Z') return 3;
    W full[64];
    if ((U64)full < *(U64 *)(teb + 0x10) || (U64)(full+64) > *(U64 *)(teb + 8)) return 4;
    if (__imp_GetCurrentProcessId() != *(U64 *)(teb+0x40)) return 5;
    if (__imp_GetCurrentThreadId() != *(U64 *)(teb+0x48)) return 6;
    if (__imp_GetProcessHeap() != *(void **)(peb+0x30)) return 7;
    __imp_SetLastError(0xa7b90583);
    volatile DWORD *last = (volatile DWORD *)(teb+0x68);
    if (*last != 0xa7b90583) return 8;
    *last = 0x521379;
    if (__imp_GetLastError() != 0x521379) return 9;
    char *cmd = __imp_GetCommandLineA();
    W *wide = __imp_GetCommandLineW();
    if (!cmd || !wide || *(W **)(params + 0x78) != wide) return 10;
    if (*(W *)(params+0x60) != 2*TAM || *(W *)(params+0x70) != 2*TAM) return 11;
    W *image = *(W **)(params+0x68);
    if (__imp_GetModuleHandleA(0) != base || __imp_GetModuleHandleW(0) != base) return 12;
    if (__imp_GetModuleHandleA(arquivo) != base || __imp_GetModuleHandleW(nome) != base) return 13;
    if (__imp_GetModuleFileNameW(base,full,64) != TAM) return 14;
    for (unsigned i=0; i<=TAM; ++i)
        if (cmd[i] != arquivo[i] || wide[i] != (W)arquivo[i] ||
            image[i] != wide[i] || full[i] != wide[i]) return 15;

    char short_name[5] = {0,0,0,0,0x31};
    if (__imp_GetModuleFileNameA(0, short_name, 4) != 4 || __imp_GetLastError() != 122) return 16;
    if (short_name[0] != 'C' || short_name[1] != ':' || short_name[2] != '\\' ||
        short_name[3] != 0 || short_name[4] != 0x31) return 17;
    __imp_OutputDebugStringW(mensagem);
    return 42;
}

__attribute__((noreturn)) void inicio(void) {
    __imp_ExitProcess(conferir());
    __builtin_unreachable();
}
