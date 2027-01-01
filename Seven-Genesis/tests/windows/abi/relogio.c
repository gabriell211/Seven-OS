/* Prova de integração da ABI Win64 com o RTC da VM em UTC. */
typedef unsigned int DWORD;
typedef unsigned long long U64;
typedef long long I64;
typedef void *HANDLE;
typedef struct { DWORD low, high; } FILETIME;

extern HANDLE (*__imp_GetCurrentProcess)(void);
extern DWORD (*__imp_GetCurrentProcessId)(void);
extern HANDLE (*__imp_GetCurrentThread)(void);
extern DWORD (*__imp_GetCurrentThreadId)(void);
extern DWORD (*__imp_GetProcessId)(HANDLE);
extern DWORD (*__imp_GetThreadId)(HANDLE);
extern int (*__imp_QueryPerformanceCounter)(I64 *);
extern int (*__imp_QueryPerformanceFrequency)(I64 *);
extern U64 (*__imp_GetTickCount64)(void);
extern DWORD (*__imp_GetTickCount)(void);
extern void (*__imp_GetSystemTimeAsFileTime)(FILETIME *);
extern DWORD (*__imp_GetLastError)(void);
extern void (*__imp_OutputDebugStringW)(const unsigned short *);
extern void (*__imp_ExitProcess)(DWORD);

const unsigned short mensagem[] = u"Relógio e IDs válidos";

/* 2026-12-30 10:07:00, em intervalos de 100 ns desde 1601-01-01. */
#define BASE_UTC 134430988200000000ULL
#define MINUTO 600000000ULL
#define HANDLE_INVALIDO ((HANDLE)0x1234)
#define ERRO_HANDLE_INVALIDO 6u

static DWORD conferir(void)
{
    HANDLE processo = __imp_GetCurrentProcess();
    HANDLE tarefa = __imp_GetCurrentThread();
    DWORD pid = __imp_GetCurrentProcessId();
    DWORD tid = __imp_GetCurrentThreadId();
    if (processo != (HANDLE)-1 || tarefa != (HANDLE)-2)
        return 1;
    if (!pid || !tid || pid == tid)
        return 2;
    if (__imp_GetProcessId(processo) != pid || __imp_GetThreadId(tarefa) != tid)
        return 3;
    if (__imp_GetProcessId(HANDLE_INVALIDO) != 0 || __imp_GetLastError() != ERRO_HANDLE_INVALIDO)
        return 4;
    if (__imp_GetThreadId(HANDLE_INVALIDO) != 0 || __imp_GetLastError() != ERRO_HANDLE_INVALIDO)
        return 5;

    I64 frequencia = -1, inicio = -1, fim = -1;
    if (!__imp_QueryPerformanceFrequency(&frequencia) || frequencia != 1000)
        return 6;
    if (!__imp_QueryPerformanceCounter(&inicio) || inicio < 0)
        return 7;
    U64 antes = __imp_GetTickCount64();
    DWORD durante = __imp_GetTickCount();
    FILETIME data = {0, 0};
    __imp_GetSystemTimeAsFileTime(&data);
    U64 depois = __imp_GetTickCount64();
    if (!__imp_QueryPerformanceCounter(&fim) || fim < inicio)
        return 8;
    /* A VM recém-iniciada ainda está no primeiro ciclo do contador de 32 bits. */
    if (antes > durante || durante > depois)
        return 9;
    U64 utc = ((U64)data.high << 32) | data.low;
    if (utc < BASE_UTC || utc >= BASE_UTC + MINUTO)
        return 10;

    __imp_OutputDebugStringW(mensagem);
    return 42;
}

__attribute__((noreturn)) void inicio(void)
{
    __imp_ExitProcess(conferir());
    __builtin_unreachable();
}
