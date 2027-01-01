//! UHCI 1.1 para PIIX em VM. Enumeração de duas portas raiz durante o boot.
//! Cada porta usa QH, TD e buffer exclusivos. NAK não bloqueia o desktop.
use crate::{
    compat::{dma_alloc, Device, Dma},
    hid::{endpoint, Endpoint, Kind, Reports},
    keyboard::Input,
    serial::{out16, out32},
};
use core::sync::atomic::{fence, Ordering};
const CTRL: usize = 4096;
const TD: usize = 4128;
const BUF: usize = 4352;
const ACTIVE: u32 = 1 << 23;
const IN: u8 = 0x69;
const OUT: u8 = 0xe1;
const SETUP: u8 = 0x2d;
const fn head(i: usize) -> usize {
    4160 + i * 16
}
const fn desc(i: usize) -> usize {
    4224 + i * 32
}
const fn data(i: usize) -> usize {
    4608 + i * 64
}
fn read(port: u16) -> u16 {
    let value: u16;
    unsafe {
        core::arch::asm!("in ax, dx", in("dx")port, out("ax")value, options(nomem,nostack,preserves_flags));
    }
    value
}
fn now() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}
struct Port {
    ep: Endpoint,
    slow: bool,
    toggle: bool,
    hid: Reports,
    seen: bool,
}
pub struct Host {
    mem: Dma,
    ms: u64,
    ports: [Option<Port>; 2],
    io: u16,
    model: &'static str,
}
fn token(pid: u8, address: u8, ep: u8, toggle: bool, n: usize) -> u32 {
    pid as u32
        | (address as u32) << 8
        | (ep as u32) << 15
        | (toggle as u32) << 19
        | (((n as u32).wrapping_sub(1) & 2047) << 21)
}
fn initial(slow: bool) -> u32 {
    ACTIVE | 3 << 27 | (slow as u32) << 26 | 2047
}
fn actual(status: u32) -> Option<usize> {
    (status & 0xfe0000 == 0).then_some((status.wrapping_add(1) & 2047) as usize)
}
impl Host {
    fn wait(&self, n: u64) {
        let start = now();
        while now().wrapping_sub(start) < n * self.ms {
            core::hint::spin_loop();
        }
    }
    fn addr(&self, o: usize) -> u32 {
        self.mem.phys() as u32 + o as u32
    }
    fn put(&self, o: usize, v: u32) {
        debug_assert!(o <= 8188 && o % 4 == 0);
        unsafe {
            self.mem.ptr().add(o).cast::<u32>().write_volatile(v);
        }
    }
    fn get(&self, o: usize) -> u32 {
        debug_assert!(o <= 8188 && o % 4 == 0);
        unsafe { self.mem.ptr().add(o).cast::<u32>().read_volatile() }
    }
    fn submit(&self, q: usize, td: usize, buf: usize, status: u32, tok: u32) {
        self.put(td, 1);
        self.put(td + 4, status);
        self.put(td + 8, tok);
        self.put(td + 12, self.addr(buf));
        fence(Ordering::Release);
        self.put(q + 4, self.addr(td));
    }
    fn transfer(&self, slow: bool, tok: u32) -> Result<usize, &'static str> {
        self.submit(CTRL, TD, BUF, initial(slow), tok);
        let start = now();
        loop {
            let status = self.get(TD + 4);
            if status & ACTIVE == 0 {
                fence(Ordering::Acquire);
                self.put(CTRL + 4, 1);
                return actual(status).ok_or("Falha de controle USB");
            }
            if now().wrapping_sub(start) > 100 * self.ms {
                // O chamador encerra o controlador antes de reutilizar memória.
                unsafe {
                    out16(self.io, 0);
                }
                return Err("Tempo de controle USB excedido");
            }
            core::hint::spin_loop();
        }
    }
    fn control(
        &self,
        slow: bool,
        address: u8,
        max: usize,
        setup: [u8; 8],
        dst: &mut [u8],
    ) -> Result<(), &'static str> {
        let p = unsafe { self.mem.ptr().add(BUF) };
        unsafe {
            core::ptr::copy_nonoverlapping(setup.as_ptr(), p, 8);
        }
        self.transfer(slow, token(SETUP, address, 0, false, 8))?;
        for (i, part) in dst.chunks_mut(max).enumerate() {
            let n = self.transfer(slow, token(IN, address, 0, i % 2 == 0, part.len()))?;
            if n != part.len() {
                return Err("Descritor USB incompleto");
            }
            unsafe {
                core::ptr::copy_nonoverlapping(p, part.as_mut_ptr(), n);
            }
        }
        self.transfer(
            slow,
            token(if dst.is_empty() { IN } else { OUT }, address, 0, true, 0),
        )?;
        Ok(())
    }
    fn enumerate(&self, i: usize) -> Result<Option<Port>, &'static str> {
        let reg = self.io + 16 + 2 * i as u16;
        if read(reg) & 1 == 0 {
            return Ok(None);
        }
        unsafe {
            out16(reg, 0x200);
        }
        self.wait(55);
        unsafe {
            out16(reg, 0);
        }
        self.wait(10);
        unsafe {
            out16(reg, 14);
        }
        self.wait(10);
        let slow = read(reg) & 256 != 0;
        if read(reg) & 5 != 5 {
            return Err("Porta USB inativa");
        }
        let mut device = [0; 18];
        self.control(slow, 0, 8, [128, 6, 0, 1, 0, 0, 8, 0], &mut device[..8])?;
        let max = device[7] as usize;
        if !matches!(max, 8 | 16 | 32 | 64) || (slow && max != 8) {
            return Err("Pacote USB invalido");
        }
        let addr = i as u8 + 1;
        self.control(slow, 0, max, [0, 5, addr, 0, 0, 0, 0, 0], &mut [])?;
        self.wait(3);
        let ask = |kind, n: u16, dst: &mut [u8]| {
            self.control(
                slow,
                addr,
                max,
                [128, 6, 0, kind, 0, 0, n as u8, (n >> 8) as u8],
                dst,
            )
        };
        ask(1, 18, &mut device)?;
        if device[0..2] != [18, 1] {
            return Err("Dispositivo USB invalido");
        }
        let id = (
            u16::from_le_bytes([device[8], device[9]]),
            u16::from_le_bytes([device[10], device[11]]),
        );
        let mut config = [0; 512];
        ask(2, 9, &mut config[..9])?;
        let n = u16::from_le_bytes([config[2], config[3]]);
        if config[..2] != [9, 2] || !(9..=512).contains(&n) {
            return Err("Configuracao USB invalida");
        }
        let bytes = &mut config[..n as usize];
        ask(2, n, bytes)?;
        let Some(ep) = endpoint(bytes, id) else {
            return Ok(None);
        };
        if slow && ep.size > 8 {
            return Err("Endpoint lento invalido");
        }
        self.control(slow, addr, max, [0, 9, bytes[5], 0, 0, 0, 0, 0], &mut [])?;
        if matches!(ep.kind, Kind::Keyboard | Kind::Mouse) {
            self.control(
                slow,
                addr,
                max,
                [33, 11, 0, 0, ep.interface, 0, 0, 0],
                &mut [],
            )?;
        }
        crate::log!("USB porta={} {:04x}:{:04x} {:?}", addr, id.0, id.1, ep.kind);
        Ok(Some(Port {
            ep,
            slow,
            toggle: false,
            hid: Reports::default(),
            seen: false,
        }))
    }
    fn arm(&self, i: usize) {
        if let Some(p) = &self.ports[i] {
            self.submit(
                head(i),
                desc(i),
                data(i),
                initial(p.slow),
                token(IN, i as u8 + 1, p.ep.number, p.toggle, p.ep.size as usize),
            );
        }
    }
    pub fn model(&self) -> &'static str {
        self.model
    }
    pub fn has(&self, kind: Kind) -> bool {
        self.ports.iter().flatten().any(|p| p.ep.kind == kind)
    }
    pub fn poll(&mut self, br: bool) -> Option<Input> {
        for i in 0..2 {
            let status = self.get(desc(i) + 4);
            let Some(port) = &mut self.ports[i] else {
                continue;
            };
            if let Some(key) = port.hid.pending() {
                return Some(key);
            }
            if status & ACTIVE != 0 {
                continue;
            }
            fence(Ordering::Acquire);
            let Some(n) = actual(status).filter(|&n| n <= port.ep.size as usize) else {
                self.put(head(i) + 4, 1);
                self.ports[i] = None;
                continue;
            };
            let bytes = unsafe { core::slice::from_raw_parts(self.mem.ptr().add(data(i)), n) };
            let event = port.hid.input(port.ep.kind, bytes, br);
            if event.is_some() && !port.seen {
                port.seen = true;
                crate::log!(
                    "USB {} ativo",
                    match port.ep.kind {
                        Kind::Keyboard => "teclado",
                        Kind::Mouse => "mouse",
                        _ => "controle",
                    }
                );
            }
            port.toggle = !port.toggle;
            self.arm(i);
            if event.is_some() {
                return event;
            }
        }
        None
    }
}
pub fn probe(dev: &mut Device, interval: u64) -> Result<Host, &'static str> {
    let io = dev.io_base(4, 32).ok_or("UHCI sem portas")?;
    if !dev.enable_io() {
        return Err("UHCI sem E/S");
    }
    let mem = dma_alloc(8192)
        .filter(|m| m.phys() <= 0xffffe000 && m.phys() & 4095 == 0)
        .ok_or("UHCI sem DMA")?;
    let model = if dev.read16(2) == 0x7020 {
        "PIIX3 UHCI"
    } else {
        "PIIX4 UHCI"
    };
    let mut h = Host {
        mem,
        ms: (interval / 600).max(1),
        ports: [None, None],
        io,
        model,
    };
    unsafe {
        out16(io, 0);
    }
    h.wait(3);
    unsafe {
        out16(io, 2);
    }
    h.wait(10);
    if read(io) & 2 != 0 {
        return Err("UHCI sem resposta");
    }
    for q in [CTRL, head(0), head(1)] {
        h.put(q, 1);
        h.put(q + 4, 1);
    }
    for i in 0..1024 {
        h.put(i * 4, h.addr(CTRL) | 2);
    }
    fence(Ordering::SeqCst);
    dev.enable_bus_master();
    unsafe {
        out16(io + 2, 63);
        out16(io + 4, 0);
        out16(io + 6, 0);
        out32(io + 8, h.addr(0));
        out16(io + 16, 0);
        out16(io + 18, 0);
        out16(io, 0xc1);
    }
    for i in 0..2 {
        match h.enumerate(i) {
            Ok(p) => h.ports[i] = p,
            Err(e) => {
                if read(io) & 1 == 0 {
                    return Err(e);
                }
                unsafe {
                    out16(io + 16 + i as u16 * 2, 0);
                }
                crate::log!("USB porta={} recusada: {}", i + 1, e);
            }
        }
        h.arm(i);
    }
    h.put(head(0), h.addr(head(1)) | 2);
    fence(Ordering::Release);
    h.put(CTRL, h.addr(head(0)) | 2);
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tamanho_e_erros_do_descritor() {
        assert_eq!(actual(0x7ff), Some(0));
        assert_eq!(actual(7), Some(8));
        for bit in 17..=23 {
            assert_eq!(actual((1 << bit) | 7), None);
        }
        assert_eq!(token(IN, 1, 1, true, 0) >> 21, 0x7ff);
        assert_eq!(token(IN, 2, 3, true, 8), 0x00e98269);
    }
}
