# Exemplo ELF64 convencional sem bibliotecas nem script de ligacao.
.global _start
.section .rodata
mensagem:
    .ascii "Outro ELF\n"
    .set tamanho, . - mensagem

.section .text
_start:
    mov $1, %rax
    mov $1, %rdi
    mov $mensagem, %rsi
    mov $tamanho, %rdx
    syscall
    mov $60, %rax
    mov $7, %rdi
    syscall

.section .note.GNU-stack,"",@progbits
