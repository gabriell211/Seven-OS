/* C freestanding para a ABI Linux x86-64, sem libc. O único trecho em
 * assembly embutido é a instrução de entrada para cada syscall. */
static long print_text(const char *text, unsigned long length) {
    long value = 1; /* write */
    __asm__ volatile ("syscall" : "+a"(value) : "D"(1L), "S"(text), "d"(length)
                      : "rcx", "r11", "memory");
    return value;
}

__attribute__((noreturn)) void _start(void) {
    static const char message[] = "Genesis em C\n";
    long status = 60 + print_text(message, sizeof(message) - 1);
    __asm__ volatile ("syscall" : : "a"(60L), "D"(status) : "rcx", "r11", "memory");
    __builtin_unreachable();
}
