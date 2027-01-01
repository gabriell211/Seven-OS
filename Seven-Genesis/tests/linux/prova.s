# ELF64 Linux sem libc. Os últimos dois argumentos de write ficam em RSI e RDX.
.global _start
.section .text
_start:
    mov $1, %eax
    mov $1, %edi
    lea message(%rip), %rsi
    mov $size, %edx
    syscall
    mov $60, %eax
    mov $42, %edi
    syscall

.section .rodata
message:
    .ifdef SAIDA
    .ascii "Ola do ELF\n"
    .else
    .ascii "Seven Genesis\n"
    .endif
    .set size, . - message

.section .note.GNU-stack,"",@progbits
