// Standalone Windows console test. Use the two real DLL import tables, with
// no C runtime startup, no optional fallback and no compiler memcpy intrinsic.
using Dword = unsigned long;
using Size = decltype(sizeof(0));
using Counter = long long;
static_assert(sizeof(Dword) == 4 && sizeof(Counter) == 8, "Windows ABI required");

extern "C" {
__declspec(dllimport) void* __cdecl memcpy(void*, const void*, Size);
__declspec(dllimport) Counter __cdecl _Query_perf_frequency();
__declspec(dllimport) int __stdcall QueryPerformanceFrequency(Counter*);
__declspec(dllimport) void* __stdcall GetStdHandle(Dword);
__declspec(dllimport) int __stdcall WriteFile(void*, const void*, Dword, Dword*, void*);
__declspec(dllimport) __declspec(noreturn) void __stdcall ExitProcess(Dword);
}

#ifdef _WIN64
#define TAG "SEVEN_VC140_X64"
#else
#define TAG "SEVEN_VC140_X86"
#endif

template <Size N>
[[noreturn]] void finish(Dword code, const char (&message)[N]) {
    Dword count = 0;
    const Dword length = N - 1;
    if (!WriteFile(GetStdHandle(static_cast<Dword>(-11)), message, length, &count, nullptr)
            || count != length)
        ExitProcess(12);
    ExitProcess(code);
}

extern "C" void entry() {
    constexpr char sample[] = "Seven";
    char copy[sizeof(sample)] = {};
    if (memcpy(copy, sample, sizeof(sample)) != copy)
        finish(10, TAG "_FAIL VCRUNTIME140 memcpy return\r\n");
    for (Size i = 0; i < sizeof(sample); ++i)
        if (copy[i] != sample[i])
            finish(10, TAG "_FAIL VCRUNTIME140 memcpy bytes\r\n");
    Counter expected = 0;
    if (!QueryPerformanceFrequency(&expected) || expected <= 0)
        finish(11, TAG "_FAIL KERNEL32 performance counter\r\n");
    if (_Query_perf_frequency() != expected)
        finish(11, TAG "_FAIL MSVCP140 performance counter\r\n");
    finish(0, TAG "_OK MSVCP140.dll VCRUNTIME140.dll\r\n");
}
