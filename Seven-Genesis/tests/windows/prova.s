.text
.globl prova
prova:
    subq $40, %rsp
    movl $17, %ecx
    addl $25, %ecx
    call *__imp_ExitProcess(%rip)
