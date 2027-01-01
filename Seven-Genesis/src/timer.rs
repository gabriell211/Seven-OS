//! Relógio de repouso do PC x86-64 com uma CPU. Somente o IRQ0 é liberado.
//! O código de interrupção não chama Rust, não aloca e não toca nos drivers.
use crate::serial::{in8, out8};
use core::arch::{asm, global_asm};
use core::sync::atomic::{AtomicU64, Ordering};

const CODE: u16 = 8;
const IRQ_BASE: u8 = 32;
const RATE: u32 = 250;
const DIVISOR: u16 = ((1_193_182 + RATE / 2) / RATE) as u16;
static CLOCK: AtomicU64 = AtomicU64::new(0);
pub fn millis() -> i64 {
    (CLOCK
        .load(Ordering::Relaxed)
        .wrapping_mul(u64::from(1000 / RATE))) as i64
}

// Flags de código longo e dados graváveis. O bit Accessed já vem ativo
// para que nem a carga de um seletor exija escrever na página de constantes.
static mut GDT: [u64; 7] = [
    0,
    0x00af9b000000ffff,
    0x00cf93000000ffff,
    0x00cff3000000ffff,
    0x00affb000000ffff,
    0,
    0,
];

#[repr(C, packed)]
struct Pointer {
    limit: u16,
    address: u64,
}
impl Pointer {
    fn table<T>(table: *const T) -> Self {
        Self {
            limit: (core::mem::size_of::<T>() - 1) as u16,
            address: table as u64,
        }
    }
}
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Gate {
    low: u16,
    selector: u16,
    ist: u8,
    access: u8,
    mid: u16,
    high: u32,
    zero: u32,
}
impl Gate {
    const fn interrupt(ip: u64) -> Self {
        Self {
            low: ip as u16,
            selector: CODE,
            ist: 0,
            access: 0x8e,
            mid: (ip >> 16) as u16,
            high: (ip >> 32) as u32,
            zero: 0,
        }
    }
}
static mut IDT: [Gate; 256] = [Gate::interrupt(0); 256];

global_asm!(
    ".pushsection .text",
    ".global seven_tick",
    "seven_tick:",
    "push rax",
    "lock inc qword ptr [rip + {counter}]",
    "mov al, 0x20",
    "out 0x20, al",
    "pop rax",
    "test byte ptr [rsp+8],3",
    "jz 2f",
    "push 0",
    "push 32",
    "jmp genesis_leave",
    "2:",
    "iretq",
    // IRQ7 espúrio do controlador primário. Nenhum pedido em serviço.
    ".global seven_spurious",
    "seven_spurious:",
    "iretq",
    // A interrupção que não sabemos resolver nunca volta ao ponto de falha.
    ".global seven_fatal",
    "seven_fatal:",
    "cli",
    "cld",
    "and rsp, -16",
    "call {halt}",
    "ud2",
    ".popsection",
    counter=sym CLOCK,halt=sym halt
);
extern "C" {
    fn seven_tick();
    fn seven_spurious();
    fn seven_fatal();
}

extern "C" fn halt() -> ! {
    crate::log!("PANIC interrupcao inesperada");
    crate::stop()
}

// Executado uma única vez no processador de inicialização, após o Limine.
// Não conserva referências para as tabelas do firmware.
unsafe fn tables() {
    let gdt = Pointer::table(&raw const GDT);
    let idt = Pointer::table(&raw const IDT);
    asm!("cli", options(nostack));
    crate::privilege::prepare_gdt((&raw mut GDT).cast());
    let entry = (&raw mut IDT).cast::<Gate>();
    for i in 0..256 {
        let handler = match i {
            2 | 8 | 18 => seven_fatal as *const () as u64,
            0..=31 => crate::privilege::genesis_faults as *const () as u64 + 16 * i as u64,
            32 => seven_tick as *const () as u64,
            39 => seven_spurious as *const () as u64,
            _ => seven_fatal as *const () as u64,
        };
        let mut gate = Gate::interrupt(handler);
        gate.ist = match i {
            2 => 1,
            8 => 2,
            18 => 3,
            _ => 0,
        };
        entry.add(i).write(gate);
    }
    asm!(
        "lgdt [{gdt}]",
        "push {cs}",
        "lea rax, [rip + 2f]",
        "push rax",
        "retfq",
        "2:",
        "mov ax, 16",
        "mov ss, ax",
        "mov ds, ax",
        "mov es, ax",
        "lidt [{idt}]",
        "mov ax,40",
        "ltr ax",
        gdt=in(reg) &gdt, idt=in(reg) &idt, cs=const CODE, out("rax") _,
    );
}
unsafe fn program() {
    // Inicialização ICW1..4. O PIC secundário fica completamente mascarado.
    for (port, byte) in [
        (0x20, 0x11),
        (0xa0, 0x11),
        (0x21, IRQ_BASE),
        (0xa1, IRQ_BASE + 8),
        (0x21, 4),
        (0xa1, 2),
        (0x21, 1),
        (0xa1, 1),
        (0x21, 0xff),
        (0xa1, 0xff),
    ] {
        out8(port, byte);
        out8(0x80, 0);
    }
    // Gerador de taxa no canal 0. O canal de calibração do mouse é o 2.
    out8(0x43, 0x34);
    out8(0x40, DIVISOR as u8);
    out8(0x40, (DIVISOR >> 8) as u8);
    out8(0x21, 0xfe);
}

pub struct Timer(bool);
impl Timer {
    /// Exige o único processador de inicialização e a posse da IDT e do PIC.
    pub unsafe fn start(budget: u64) -> Self {
        tables();
        program();
        let start = core::arch::x86_64::_rdtsc();
        asm!("sti", options(nostack));
        // Antes de usar HLT, comprovar que o IRQ realmente acorda a CPU.
        for _ in 0..2_000_000 {
            if CLOCK.load(Ordering::Relaxed) >= 3
                || core::arch::x86_64::_rdtsc().wrapping_sub(start) >= budget
            {
                break;
            }
            core::hint::spin_loop();
        }
        asm!("cli", options(nostack));
        let ok = CLOCK.load(Ordering::Relaxed) >= 3;
        if ok {
            crate::log!("TEMPORIZADOR PIT hz={RATE}");
        } else {
            out8(0x21, 0xff);
            crate::log!("TEMPORIZADOR consulta");
        }
        crate::privilege::enable(ok);
        Self(ok)
    }

    pub fn rest(&self) {
        if !self.0 {
            core::hint::spin_loop();
            return;
        }
        // Um pacote PS/2 ocupa três bytes e pode estar parcialmente decodificado.
        // Se há bytes em fila, processar o restante antes de suspender a CPU.
        unsafe {
            if in8(0x64) & 1 == 0 && in8(0x3fd) & 1 == 0 {
                asm!("sti", "hlt", "cli", options(nostack));
            }
        }
    }
}
