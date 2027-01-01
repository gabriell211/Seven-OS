//! Troca de privilégio para uma CPU x86-64. A saída sempre volta ao Rust
//! com a pilha, o CR3 e o estado numérico do kernel já restaurados.
use core::arch::{asm, global_asm};
use core::sync::atomic::{AtomicBool, Ordering};

pub const SYSCALL: u64 = 256;
pub const TICK: u64 = 32;
pub const USER_CS: u64 = 35;
const USER_SS: u64 = 27;
static ENABLED: AtomicBool = AtomicBool::new(false);

#[repr(C, align(16))]
pub struct Context {
    pub rax: u64,
    pub rbx: u64,
    pub rcx: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r11: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    pub vector: u64,
    pub error: u64,
    pub ip: u64,
    pub cs: u64,
    flags: u64,
    pub sp: u64,
    ss: u64,
    fx: [u8; 512],
    pub fs_base: u64,
    pub gs_base: u64,
}
// Os mesmos deslocamentos são usados nas instruções de entrada e saída.
const _: () = {
    assert!(core::mem::offset_of!(Context, r15) == 112);
    assert!(core::mem::offset_of!(Context, vector) == 120);
    assert!(core::mem::offset_of!(Context, ip) == 136);
    assert!(core::mem::offset_of!(Context, cs) == 144);
    assert!(core::mem::offset_of!(Context, flags) == 152);
    assert!(core::mem::offset_of!(Context, sp) == 160);
    assert!(core::mem::offset_of!(Context, ss) == 168);
    assert!(core::mem::offset_of!(Context, fx) == 176);
    assert!(core::mem::offset_of!(Context, fs_base) == 688);
    assert!(core::mem::offset_of!(Context, gs_base) == 696);
};
impl Context {
    pub fn new(ip: u64, sp: u64) -> Self {
        // Context contém somente inteiros e bytes.
        let mut r: Self = unsafe { core::mem::zeroed() };
        r.fx[0..2].copy_from_slice(&0x37fu16.to_le_bytes());
        r.fx[24..28].copy_from_slice(&0x1f80u32.to_le_bytes());
        r.ip = ip;
        r.sp = sp;
        r
    }
    /// # Safety
    /// A raiz precisa pertencer à arena ativa e mapear o kernel somente em CPL0.
    /// Chamadas síncronas apenas, IRQs mascaradas e nenhuma outra CPU.
    pub unsafe fn enter(&mut self, root: u64) -> Result<(), &'static str> {
        if !ENABLED.load(Ordering::Acquire) || root == 0 || root & 4095 != 0 {
            return Err("Execucao nativa indisponivel");
        }
        // IRETQ nunca recebe seletores de um arquivo, IOPL ou endereços não canônicos.
        if self.ip >= 1 << 47
            || self.sp >= 1 << 47
            || self.fs_base >= 1 << 39
            || self.gs_base >= 1 << 39
        {
            return Err("Contexto de usuario invalido");
        }
        self.cs = USER_CS;
        self.ss = USER_SS;
        self.flags = (self.flags & 0xcd5) | 0x202;
        genesis_enter(self, root);
        if self.cs != USER_CS {
            return Err("Nivel de privilegio inesperado");
        }
        Ok(())
    }
}

// O primeiro trecho de cada porta de exceção ocupa exatamente 16 bytes.
// Um código zero preenche o campo das exceções sem código de erro da CPU.
// O empilhamento de GPRs tem a ordem inversa de Context. Não há ponteiro
// escolhido pelo aplicativo em nenhuma escrita feita pelo tratador.
global_asm!(
    r#"
.pushsection .bss
.balign 16
genesis_stack:
    .skip 16384
.global genesis_top
genesis_top:
genesis_previous:
    .quad 0
genesis_frame:
    .quad 0
genesis_user_sp:
    .quad 0
.popsection
.pushsection .text
.balign 16
.global genesis_faults
genesis_faults:
.macro fault n
    .if (\n != 8) && (\n != 10) && (\n != 11) && (\n != 12) && (\n != 13) && (\n != 14) && (\n != 17) && (\n != 21) && (\n != 29) && (\n != 30)
        push 0
    .endif
    push \n
    jmp genesis_leave
    .balign 16,0x90
.endm
.irp index,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    fault \index
.endr

.global genesis_enter
genesis_enter:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, cr3
    push rax
    // Guarda IA32_FS_BASE do núcleo fora da pilha do processo.
    mov ecx,0xc0000100
    rdmsr
    push rdx
    push rax
    // O TEB do aplicativo só existe enquanto o contexto Win64 está ativo.
    mov ecx,0xc0000101
    rdmsr
    push rdx
    push rax
    sub rsp, 512
    fxsave64 [rsp]
    mov [rip+genesis_previous], rsp
    mov [rip+genesis_frame], rdi
    mov cr3, rsi
    fxrstor64 [rdi+176]
    mov ax, 27
    mov ds, ax
    mov es, ax
    xor eax,eax
    mov fs, ax
    mov gs, ax
    mov ecx,0xc0000100
    mov eax,[rdi+688]
    mov edx,[rdi+692]
    wrmsr
    mov ecx,0xc0000101
    mov eax,[rdi+696]
    mov edx,[rdi+700]
    wrmsr
    push qword ptr [rdi+168]
    push qword ptr [rdi+160]
    push qword ptr [rdi+152]
    push qword ptr [rdi+144]
    push qword ptr [rdi+136]
    mov rax, [rdi]
    mov rbx, [rdi+8]
    mov rcx, [rdi+16]
    mov rdx, [rdi+24]
    mov rsi, [rdi+32]
    mov rbp, [rdi+48]
    mov r8, [rdi+56]
    mov r9, [rdi+64]
    mov r10, [rdi+72]
    mov r11, [rdi+80]
    mov r12, [rdi+88]
    mov r13, [rdi+96]
    mov r14, [rdi+104]
    mov r15, [rdi+112]
    mov rdi, [rdi+40]
    iretq

.global genesis_call
genesis_call:
    mov [rip+genesis_user_sp],rsp
    lea rsp,[rip+genesis_top]
    push 27
    push qword ptr [rip+genesis_user_sp]
    push r11
    push 35
    push rcx
    push 0
    push 256
.global genesis_leave
genesis_leave:
    cli
    cld
    test byte ptr [rsp+24],3
    jz seven_fatal
    push r15
    push r14
    push r13
    push r12
    push r11
    push r10
    push r9
    push r8
    push rbp
    push rdi
    push rsi
    push rdx
    push rcx
    push rbx
    push rax
    mov ax,16
    mov ds,ax
    mov es,ax
    mov ss,ax
    xor eax,eax
    mov fs,ax
    mov gs,ax
    mov rdi,[rip+genesis_frame]
    mov rsi,rsp
    mov ecx,22
    rep movsq
    fxsave64 [rdi]
    mov rsp,[rip+genesis_previous]
    fxrstor64 [rsp]
    add rsp,512
    pop rax
    pop rdx
    mov ecx,0xc0000101
    wrmsr
    pop rax
    pop rdx
    mov ecx,0xc0000100
    wrmsr
    pop rax
    mov cr3,rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
.popsection
"#
);

extern "C" {
    fn genesis_enter(frame: *mut Context, root: u64);
    fn genesis_call();
    pub fn genesis_faults();
    static genesis_top: u8;
}

// Eventos não mascaráveis não podem depender de RSP, em particular
// entre SYSCALL e a troca para genesis_top.
type CriticalStack = [u8; 16384];
#[repr(align(16))]
struct Critical([CriticalStack; 3]);
static mut CRITICAL: Critical = Critical([[0; 16384]; 3]);
static mut TSS: [u8; 104] = [0; 104];

pub unsafe fn prepare_gdt(gdt: *mut u64) {
    let tss = (&raw mut TSS).cast::<u8>();
    let addr = tss as u64;
    // RSP0 aponta para páginas do kernel. Sem mapa de permissão de portas.
    tss.add(4)
        .cast::<u64>()
        .write_unaligned(&raw const genesis_top as u64);
    // Endereço bruto, sem criar referências compartilhadas à pilha de exceção.
    let stacks = (&raw mut CRITICAL.0).cast::<CriticalStack>();
    for n in 0..3 {
        let top = stacks.add(n + 1) as u64;
        tss.add(36 + n * 8).cast::<u64>().write_unaligned(top);
    }
    tss.add(102).cast::<u16>().write_unaligned(104);
    gdt.add(5)
        .write(103 | ((addr & 0xffffff) << 16) | (0x89 << 40) | (((addr >> 24) & 255) << 56));
    gdt.add(6).write(addr >> 32);
}

unsafe fn msr(num: u32, value: u64) {
    asm!("wrmsr",in("ecx")num,in("eax")value as u32,in("edx")(value>>32) as u32,options(nostack));
}
pub unsafe fn enable(pit: bool) {
    use core::arch::x86_64::__cpuid;
    let features = __cpuid(0x80000001).edx;
    if !pit || features & 0x100800 != 0x100800 || __cpuid(1).edx & (1 << 24) == 0 {
        return;
    }
    let cr4: u64;
    asm!("mov {},cr4",out(reg) cr4,options(nostack));
    if cr4 & ((1 << 12) | (1 << 17)) != 0 {
        return;
    }
    // Só o estado x87/SSE salvo por FXSAVE está disponível. Sem FSGSBASE,
    // PKE, páginas globais, PCID ou acesso direto às portas.
    let cr0: u64;
    asm!("mov {},cr0",out(reg)cr0,options(nostack));
    // x87/SSE sem troca preguiçosa. Mantém WP, MP e NE ativos.
    let cr0 = (cr0 | (1 << 16) | 34) & !12;
    asm!("mov cr0,{}",in(reg)cr0,options(nostack));
    let user_cr4 = (cr4 | (3 << 9)) & !((1 << 16) | (1 << 18) | (1 << 8) | (1 << 7) | (1 << 22));
    asm!("mov cr4,{}",in(reg) user_cr4,options(nostack));
    if __cpuid(1).edx & (1 << 11) != 0 {
        msr(0x174, 0);
    }
    let (lo, hi): (u32, u32);
    asm!("rdmsr",in("ecx")0xc0000080u32,out("eax")lo,out("edx")hi,options(nostack));
    msr(0xc0000081, (8u64 << 32) | (19u64 << 48));
    msr(0xc0000082, genesis_call as *const () as u64);
    msr(0xc0000084, 0xffff_ffff);
    msr(0xc0000080, ((hi as u64) << 32) | lo as u64 | 0x801);
    ENABLED.store(true, Ordering::Release);
    crate::log!("PRIVILEGIO tss=ativo syscall=ativo nx=ativo");
}
