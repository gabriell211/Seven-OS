//! UART 16550. Só a CPU de inicialização usa COM1 e a E/S PCI.
use core::{
    arch::asm,
    fmt::{self, Write},
};

pub unsafe fn in8(port: u16) -> u8 {
    let value: u8;
    asm!("in al, dx",in("dx") port,out("al") value,options(nomem,nostack,preserves_flags));
    value
}
pub unsafe fn in32(port: u16) -> u32 {
    let value: u32;
    asm!("in eax, dx",in("dx") port,out("eax") value,options(nomem,nostack,preserves_flags));
    value
}
pub unsafe fn out32(port: u16, value: u32) {
    asm!("out dx, eax",in("dx") port,in("eax") value,options(nomem,nostack,preserves_flags));
}
pub unsafe fn out16(port: u16, value: u16) {
    asm!("out dx, ax",in("dx") port,in("ax") value,options(nomem,nostack,preserves_flags));
}
pub unsafe fn out8(port: u16, value: u8) {
    asm!("out dx, al",in("dx") port,in("al") value,options(nomem,nostack,preserves_flags));
}
const BASE: u16 = 0x3f8;

pub fn init() {
    // 115200 baud, 8N1, interrupções de transmissão desligadas.
    unsafe {
        out8(BASE + 1, 0);
        out8(BASE + 3, 0x80);
        out8(BASE, 1);
        out8(BASE + 1, 0);
        out8(BASE + 3, 3);
        out8(BASE + 2, 0xc7);
        out8(BASE + 4, 0x0b);
    }
}
struct Port;
impl Write for Port {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            let mut timeout = 100_000;
            unsafe {
                while in8(BASE + 5) & 0x60 != 0x60 {
                    timeout -= 1;
                    if timeout == 0 {
                        return Err(fmt::Error);
                    }
                    core::hint::spin_loop();
                }
                out8(BASE, b);
            }
        }
        Ok(())
    }
}
#[cfg(not(test))]
pub fn print(args: fmt::Arguments<'_>) {
    let _ = Port.write_fmt(args);
    let _ = Port.write_str("\r\n");
}

#[cfg(test)]
pub fn print(args: fmt::Arguments<'_>) {
    println!("{args}");
}

pub fn poll() -> Option<u8> {
    unsafe {
        let flags = in8(BASE + 5);
        if flags == 0xff || flags & 1 == 0 {
            None
        } else {
            Some(in8(BASE))
        }
    }
}
