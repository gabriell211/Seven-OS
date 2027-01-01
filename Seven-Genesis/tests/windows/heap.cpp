/* Programa PE32+ em C++17 freestanding. As funções importadas usam a ABI
 * x64 da Microsoft, sem CRT, exceções ou alocador da biblioteca padrão. */
using Size = __SIZE_TYPE__;
using Word = __UINTPTR_TYPE__;
static_assert(sizeof(Size) == 8 && sizeof(char16_t) == 2);
extern "C" {
    extern void *(*__imp_GetProcessHeap)();
    extern void *(*__imp_HeapAlloc)(void *, unsigned, Size);
    extern void *(*__imp_HeapReAlloc)(void *, unsigned, void *, Size);
    extern Size (*__imp_HeapSize)(void *, unsigned, const void *);
    extern int (*__imp_HeapFree)(void *, unsigned, void *);
    extern void *(*__imp_GetStdHandle)(unsigned);
    extern int (*__imp_WriteConsoleW)(void *, const void *, unsigned, unsigned *, void *);
    extern void (*__imp_ExitProcess)(unsigned);
    extern const char16_t message[] = u"Memória C++ verificada";
}

class Buffer final {
    static constexpr unsigned zero_memory = 8;
    void *const heap_;
    char16_t *ptr_;

public:
    Buffer(void *heap, Size bytes) noexcept
        : heap_(heap), ptr_(static_cast<char16_t *>(__imp_HeapAlloc(heap, zero_memory, bytes))) {}
    Buffer(const Buffer &) = delete;
    Buffer &operator=(const Buffer &) = delete;
    [[gnu::always_inline]] ~Buffer() { if (ptr_) release(); }

    [[gnu::always_inline]] bool valid(Size bytes) const noexcept {
        return ptr_ && (reinterpret_cast<Word>(ptr_) & 15) == 0
            && __imp_HeapSize(heap_, 0, ptr_) == bytes;
    }
    bool resize(Size bytes) noexcept {
        void *next = __imp_HeapReAlloc(heap_, zero_memory, ptr_, bytes);
        if (!next) return false;
        ptr_ = static_cast<char16_t *>(next);
        return valid(bytes);
    }
    [[gnu::always_inline]] bool release() noexcept {
        if (!__imp_HeapFree(heap_, 0, ptr_)) return false;
        ptr_ = nullptr;
        return true;
    }
    char16_t *data() noexcept { return ptr_; }
};

static unsigned exercise() noexcept {
    void *heap = __imp_GetProcessHeap();
    if (!heap) return 1;
    constexpr Size before = 32, after = 96;
    constexpr unsigned units = sizeof(message) / sizeof(message[0]) - 1;
    static_assert(before < sizeof(message) && sizeof(message) <= after);
    Buffer text(heap, before);
    if (!text.valid(before)) return 2;
    for (Size i = 0; i < before / 2; ++i) {
        if (text.data()[i]) return 3;
        text.data()[i] = message[i];
    }

    // O segundo bloco precisa continuar íntegro durante a expansão do primeiro.
    Buffer guard(heap, 16);
    if (!guard.valid(16)) return 4;
    guard.data()[0] = 0x6E77;
    if (!text.resize(after)) return 5;
    for (Size i = 0; i < after / 2; ++i) {
        const char16_t expected = i < before / 2 ? message[i] : 0;
        if (text.data()[i] != expected) return 6;
    }
    if (guard.data()[0] != 0x6E77 || !guard.release()) return 7;
    for (Size i = before / 2; i < units; ++i) text.data()[i] = message[i];
    void *out = __imp_GetStdHandle(static_cast<unsigned>(-11));
    unsigned written = 0;
    if (!__imp_WriteConsoleW(out, text.data(), units, &written, nullptr)
        || written != units) return 8;
    if (!text.release()) return 9;
    return 0;
}

extern "C" [[noreturn]] void inicio() {
    __imp_ExitProcess(exercise());
    __builtin_unreachable();
}
