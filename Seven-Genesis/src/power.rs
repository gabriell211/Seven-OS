//! Controle de energia para as máquinas QEMU PC e Q35 do laboratório.
use crate::serial::out8;

pub fn restart() -> ! {
    // Reset de sistema do chipset, com fallback pelo controlador i8042.
    unsafe {
        out8(0xcf9, 0x02);
        out8(0xcf9, 0x06);
        out8(0x64, 0xfe);
    }
    crate::stop()
}

pub fn off() -> ! {
    // PM1a_CNT, SLP_EN no estado S5 emulado pelos dois chipsets.
    unsafe {
        core::arch::asm!("out dx, ax",in("dx") 0x604u16,in("ax") 0x2000u16,options(nostack,nomem));
    }
    crate::stop()
}
