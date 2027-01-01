//! Intel 8254x / 82574, descritores de 16 bytes no modo legado.
//! Um anel de recepção e um de transmissão, sem interrupções ou offload.
use super::{dma_alloc, Device, Dma, Ethernet, FRAME};
use crate::compat::IoMem;
use core::sync::atomic::{fence, Ordering};
const N: usize = 32;
const STRIDE: usize = 2048;
const RX: u32 = 0x2800;
const TX: u32 = 0x3800;
const SIZE: usize = 4096 + 2 * N * STRIDE;

pub(super) struct Intel {
    regs: IoMem,
    mem: Dma,
    mac: [u8; 6],
    model: &'static str,
    rx: usize,
    tx: usize,
    discard: bool,
}

pub(super) fn probe(dev: &mut Device) -> Result<Intel, &'static str> {
    let model = match dev.read16(2) {
        0x100e => "Intel 82540EM",
        0x100c => "Intel 82544GC",
        0x100f => "Intel 82545EM",
        0x10d3 => "Intel 82574L",
        _ => return Err("Intel desconhecida"),
    };
    let regs = dev.iomap(0, 0, 0x6000).ok_or("Intel sem BAR0")?;
    regs.write32(0xd8, u32::MAX);
    regs.write32(0x100, 0);
    regs.write32(0x400, 0);
    regs.write32(0, 1 << 26);
    for _ in 0..50000 {
        if regs.read32(0) & (1 << 26) == 0 {
            break;
        }
        core::hint::spin_loop();
    }
    if regs.read32(0) & (1 << 26) != 0 {
        return Err("Intel sem resposta");
    }
    regs.write32(0xd8, u32::MAX);
    let low = regs.read32(0x5400).to_le_bytes();
    let high = regs.read32(0x5404);
    let mac = [
        low[0],
        low[1],
        low[2],
        low[3],
        high as u8,
        (high >> 8) as u8,
    ];
    if mac == [0; 6] || mac[0] & 1 != 0 {
        return Err("Intel MAC invalido");
    }
    regs.write32(0x5404, (high & 0xffff) | (1 << 31));
    regs.write32(0, regs.read32(0) | 1 << 6);
    let mem = dma_alloc(SIZE).ok_or("Intel sem DMA")?;
    for (q, reg) in [RX, TX].into_iter().enumerate() {
        let base = mem.phys() + (q * N * 16) as u64;
        for i in 0..N {
            let idx = q * N + i;
            // DMA exclusivo, ainda sem bus master. Cada descritor possui um único buffer.
            unsafe {
                let desc = mem.ptr().add(idx * 16);
                desc.cast::<u64>()
                    .write_volatile(mem.phys() + (4096 + idx * STRIDE) as u64);
                if reg == TX {
                    desc.add(12).write_volatile(1);
                }
            }
        }
        regs.write32(reg, base as u32);
        regs.write32(reg + 4, (base >> 32) as u32);
        regs.write32(reg + 8, (N * 16) as u32);
        regs.write32(reg + 16, 0);
        regs.write32(reg + 24, 0);
    }
    fence(Ordering::SeqCst);
    dev.enable_bus_master();
    if dev.read16(4) & 6 != 6 {
        return Err("Intel DMA inativo");
    }
    regs.write32(0x410, 0x0060200a);
    regs.write32(0x400, 2 | 8 | (15 << 4) | (64 << 12));
    regs.write32(0x100, 2 | (1 << 15) | (1 << 26));
    regs.write32(RX + 24, N as u32 - 1);
    Ok(Intel {
        regs,
        mem,
        mac,
        model,
        rx: 0,
        tx: 0,
        discard: false,
    })
}
impl Ethernet for Intel {
    fn name(&self) -> &'static str {
        self.model
    }
    fn mac(&self) -> [u8; 6] {
        self.mac
    }
    fn link(&self) -> bool {
        let s = self.regs.read32(8);
        s != u32::MAX && s & 2 != 0
    }
    fn receive(&mut self, packet: &mut [u8]) -> Option<usize> {
        let i = self.rx;
        // DD devolve o descritor. Nunca usar um ponteiro recebido do dispositivo.
        let accepted = unsafe {
            let desc = self.mem.ptr().add(16 * i);
            let status = desc.add(12).read_volatile();
            if status & 1 == 0 {
                return None;
            }
            fence(Ordering::Acquire);
            let n = desc.add(8).cast::<u16>().read_volatile() as usize;
            let valid = !self.discard
                && status & 2 != 0
                && desc.add(13).read_volatile() == 0
                && FRAME.contains(&n)
                && n <= packet.len();
            self.discard = status & 2 == 0;
            if valid {
                core::ptr::copy_nonoverlapping(
                    self.mem.ptr().add(4096 + i * STRIDE),
                    packet.as_mut_ptr(),
                    n,
                );
            }
            desc.add(8).cast::<u64>().write_volatile(0);
            valid.then_some(n)
        };
        fence(Ordering::Release);
        self.regs.write32(RX + 24, i as u32);
        self.rx = (i + 1) % N;
        accepted
    }
    fn send(&mut self, packet: &[u8]) -> bool {
        if !self.link() || !FRAME.contains(&packet.len()) {
            return false;
        }
        let i = N + self.tx;
        let next = (self.tx + 1) % N;
        if self.regs.read32(TX + 16) == next as u32 {
            return false;
        }
        // Apenas após DD o host pode reutilizar o espaço do quadro.
        unsafe {
            let desc = self.mem.ptr().add(16 * i);
            if desc.add(12).read_volatile() & 1 == 0 {
                return false;
            }
            fence(Ordering::Acquire);
            let slot =
                core::slice::from_raw_parts_mut(self.mem.ptr().add(4096 + i * STRIDE), STRIDE);
            let n = super::stage(slot, packet);
            desc.add(8)
                .cast::<u64>()
                .write_volatile(n as u64 | 0x0b << 24);
        }
        fence(Ordering::Release);
        self.tx = next;
        self.regs.write32(TX + 24, next as u32);
        true
    }
}
