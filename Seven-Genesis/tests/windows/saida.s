.text
.globl saida
saida:
    subq $40, %rsp
    leaq mensagem(%rip), %rcx
    call *__imp_OutputDebugStringA(%rip)
    movl $17, %ecx
    addl $25, %ecx
    call *__imp_ExitProcess(%rip)

.section .rdata,"a"
.globl mensagem
mensagem:
    .asciz "Ola do EXE"
