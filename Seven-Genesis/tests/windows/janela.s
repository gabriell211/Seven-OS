# Win64, quatro argumentos em RCX, RDX, R8 e R9.
.text
.globl janela
janela:
    subq $40, %rsp
    xorl %ecx, %ecx
    leaq mensagem(%rip), %rdx
    leaq titulo(%rip), %r8
    xorl %r9d, %r9d
    call *__imp_MessageBoxA(%rip)
    movl %eax, %ecx
    call *__imp_ExitProcess(%rip)

.section .rdata,"a"
.globl mensagem, titulo
mensagem:
    .asciz "Ola do Win64"
titulo:
    .asciz "Janela Win64"
