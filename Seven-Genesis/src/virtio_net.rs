//! VirtIO 1.x, filas separadas. Sem offloads ou buffers mesclados.
use super::{dma_alloc, Device, Dma, Ethernet, FRAME};
use crate::compat::{virtio_map as map, IoMem};
use core::sync::atomic::{fence, Ordering};
const N: usize = 16;
const HDR: usize = 12;
const SIZE: usize = 2048;
const AVAIL: usize = 512;
const USED: usize = 1024;
struct Queue {
    mem: Dma,
    door: IoMem,
    index: u16,
    posted: u16,
    taken: u16,
    owned: u16,
}
impl Queue {
    fn new(dev: &Device, c: &IoMem, index: u16) -> Result<Self, &'static str> {
        c.write16(22, index);
        if c.read16(24) < N as u16 || c.read16(28) != 0 {
            return Err("Fila de rede indisponivel");
        }
        let door = map(dev, 2, c.read16(30), 2)?;
        let mem = dma_alloc(4096 + N * SIZE).ok_or("Rede sem DMA")?;
        c.write16(24, N as u16);
        for (reg, off) in [(32, 0), (40, AVAIL), (48, USED)] {
            let addr = mem.phys() + off as u64;
            c.write32(reg, addr as u32);
            c.write32(reg + 4, (addr >> 32) as u32);
        }
        // Memória exclusiva e zerada. Uma região fixa por descritor.
        unsafe {
            mem.ptr().add(AVAIL).cast::<u16>().write_volatile(1);
            for i in 0..N {
                let p = mem.ptr().add(i * 16);
                p.cast::<u64>()
                    .write_volatile(mem.phys() + (4096 + i * SIZE) as u64);
                p.add(12)
                    .cast::<u16>()
                    .write_volatile(if index == 0 { 2 } else { 0 });
            }
        }
        fence(Ordering::Release);
        c.write16(28, 1);
        Ok(Self {
            mem,
            door,
            index,
            posted: 0,
            taken: 0,
            owned: 0,
        })
    }
    fn post(&mut self, i: usize, len: usize) {
        self.owned |= 1 << i;
        unsafe {
            let p = self.mem.ptr();
            p.add(i * 16 + 8).cast::<u32>().write_volatile(len as u32);
            let a = p.add(AVAIL).cast::<u16>();
            a.add(2 + self.posted as usize % N).write_volatile(i as u16);
            self.posted = self.posted.wrapping_add(1);
            fence(Ordering::Release);
            a.add(1).write_volatile(self.posted);
        }
    }
    fn kick(&self) {
        fence(Ordering::SeqCst);
        self.door.write16(0, self.index);
    }
    fn take(&mut self) -> Option<(usize, usize)> {
        unsafe {
            let p = self.mem.ptr().add(USED);
            let count = p
                .add(2)
                .cast::<u16>()
                .read_volatile()
                .wrapping_sub(self.taken);
            if count == 0 || u32::from(count) > self.owned.count_ones() {
                return None;
            }
            fence(Ordering::Acquire);
            let elem = p.add(4 + 8 * (self.taken as usize % N)).cast::<u32>();
            let i = elem.read_volatile() as usize;
            if i >= N || self.owned & (1 << i) == 0 {
                return None;
            }
            let len = elem.add(1).read_volatile() as usize;
            self.taken = self.taken.wrapping_add(1);
            self.owned &= !(1 << i);
            Some((i, len))
        }
    }
    fn slot(&mut self, i: usize) -> &mut [u8] {
        debug_assert!(i < N && self.owned & (1 << i) == 0);
        unsafe { core::slice::from_raw_parts_mut(self.mem.ptr().add(4096 + i * SIZE), SIZE) }
    }
}

pub(super) struct Net {
    config: IoMem,
    status: bool,
    mac: [u8; 6],
    rx: Queue,
    tx: Queue,
}
pub(super) fn probe(dev: &mut Device) -> Result<Net, &'static str> {
    let c = map(dev, 1, 0, 56)?;
    c.write8(20, 0);
    for _ in 0..50000 {
        if c.read8(20) == 0 {
            break;
        }
    }
    if c.read8(20) != 0 {
        return Err("Rede sem resposta");
    }
    c.write8(20, 3);
    c.write32(0, 1);
    if c.read32(4) & 1 == 0 {
        return Err("Rede exige VirtIO 1");
    }
    c.write32(0, 0);
    let features = c.read32(4) & ((1 << 5) | (1 << 16));
    if features & (1 << 5) == 0 {
        return Err("MAC ausente");
    }
    c.write32(8, 0);
    c.write32(12, features);
    c.write32(8, 1);
    c.write32(12, 1);
    c.write8(20, 11);
    if c.read8(20) != 11 {
        return Err("Recursos de rede recusados");
    }
    let status = features & (1 << 16) != 0;
    let config = map(dev, 4, 0, if status { 8 } else { 6 })?;
    let generation = c.read8(21);
    let mac = core::array::from_fn(|i| config.read8(i as u32));
    if mac == [0; 6] || mac[0] & 1 != 0 || generation != c.read8(21) {
        return Err("MAC invalido");
    }
    let mut rx = Queue::new(dev, &c, 0)?;
    let tx = Queue::new(dev, &c, 1)?;
    for i in 0..N {
        rx.post(i, SIZE);
    }
    dev.enable_bus_master();
    fence(Ordering::SeqCst);
    c.write8(20, 15);
    rx.kick();
    Ok(Net {
        config,
        status,
        mac,
        rx,
        tx,
    })
}
impl Ethernet for Net {
    fn name(&self) -> &'static str {
        "VirtIO Ethernet"
    }
    fn mac(&self) -> [u8; 6] {
        self.mac
    }
    fn link(&self) -> bool {
        !self.status || self.config.read16(6) & 1 != 0
    }
    fn receive(&mut self, packet: &mut [u8]) -> Option<usize> {
        let (i, len) = self.rx.take()?;
        let n = len.saturating_sub(HDR);
        let valid = FRAME.contains(&n) && packet.len() >= n && self.rx.slot(i)[0] & 1 == 0;
        if valid {
            packet[..n].copy_from_slice(&self.rx.slot(i)[HDR..len]);
        }
        self.rx.post(i, SIZE);
        self.rx.kick();
        valid.then_some(n)
    }
    fn send(&mut self, packet: &[u8]) -> bool {
        if !FRAME.contains(&packet.len()) {
            return false;
        }
        for _ in 0..N {
            if self.tx.take().is_none() {
                break;
            }
        }
        let i = self.tx.owned.trailing_ones() as usize;
        if i >= N {
            return false;
        }
        let data = self.tx.slot(i);
        data[..HDR].fill(0);
        let n = super::stage(&mut data[HDR..], packet);
        self.tx.post(i, HDR + n);
        self.tx.kick();
        true
    }
}
