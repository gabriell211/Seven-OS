//! Adaptação no nível do código-fonte, inspirada nas operações de PCI do Linux.
//! Somente barramento raiz PCI 0, funções tipo 0, arquitetura x86_64 do QEMU.
//! O barramento é varrido uma vez, sem concorrência ou remoção a quente.
pub use crate::memory::{dma_alloc, Dma};
use crate::{
    memory,
    serial::{in32, out16, out32},
};
use core::ptr::{read_volatile, write_volatile};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PciId {
    pub vendor: u16,
    pub device: u16,
}
impl PciId {
    pub const fn new(vendor: u16, device: u16) -> Self {
        Self { vendor, device }
    }
}
pub struct Driver<'a> {
    pub name: &'static str,
    pub ids: &'static [PciId],
    pub probe: &'a mut dyn FnMut(&mut Device) -> Result<(), &'static str>,
}
impl Driver<'_> {
    fn matches(&self, id: PciId) -> bool {
        self.ids.contains(&id)
    }
}

#[derive(Clone, Copy, Debug)]
struct Address {
    slot: u8,
    function: u8,
}
impl Address {
    fn selector(self, offset: u16) -> u32 {
        assert!(offset < 256);
        0x80000000 | (self.slot as u32) << 11 | (self.function as u32) << 8 | (offset as u32 & !3)
    }
    fn read(self, offset: u16) -> u32 {
        unsafe {
            out32(0xcf8, self.selector(offset));
            in32(0xcfc)
        }
    }
    unsafe fn write_bar(self, reg: u16, v: u32) {
        out32(0xcf8, self.selector(reg));
        out32(0xcfc, v);
    }
    unsafe fn command(self, v: u16) {
        // Escrever só 16 bits evita limpar flags W1C do registro de status.
        out32(0xcf8, self.selector(4));
        out16(0xcfc, v);
    }
    fn identify(self) -> Option<PciId> {
        let value = self.read(0);
        (value as u16 != 0xffff).then_some(PciId::new(value as u16, (value >> 16) as u16))
    }
}

/// Só a identidade PCI e a revisão/classe do dispositivo vinculado. O
/// módulo Native não fornece o seletor de E/S nem recebe endereços de BAR.
#[cfg(not(test))]
pub fn driver_info(slot: u8, allowed: u32, offset: u32) -> Option<u32> {
    if slot >= 32 || !matches!(offset, 0 | 8) {
        return None;
    }
    let addr = Address { slot, function: 0 };
    let id = addr.read(0);
    if id != allowed {
        return None;
    }
    Some(if offset == 0 { id } else { addr.read(8) })
}

#[derive(Debug, Copy, Clone)]
struct Bar {
    base: u64,
    size: u64,
}
impl Bar {
    fn ports(base: u32, mask: u32) -> Option<Self> {
        // I/O de 16 bits em x86. Evitar portas legadas, inclusive PCI e COM1.
        if base & 3 != 1 || mask & 3 != 1 || !(0x1000..=0xffff).contains(&base) {
            return None;
        }
        let base = base & !3;
        let size = 0x1_0000 - (mask & 0xfffc);
        if !size.is_power_of_two() || base & (size - 1) != 0 || base + size > 0x1_0000 {
            return None;
        }
        Some(Self {
            base: base.into(),
            size: size.into(),
        })
    }
    fn range(self, offset: u32, len: u32) -> Option<u64> {
        if len == 0 || offset as u64 + len as u64 > self.size {
            return None;
        }
        let addr = self.base.checked_add(offset as u64)?;
        addr.checked_add(len as u64)?;
        Some(addr)
    }
    fn decode(base: u64, mask: u64, wide: bool) -> Option<Self> {
        let limit = if wide { u64::MAX } else { u32::MAX as u64 };
        let base = base & limit & !15;
        let masked = mask & limit & !15;
        if base == 0 || masked == 0 {
            return None;
        }
        let size = (!masked & limit).checked_add(1)?;
        if !size.is_power_of_two() || base & (size - 1) != 0 {
            return None;
        }
        base.checked_add(size)?;
        Some(Self { base, size })
    }
}

pub struct Device {
    addr: Address,
    bars: [Option<Bar>; 6],
    ports: [Option<Bar>; 6],
}
impl Device {
    /// Endereço estável no barramento PCI 0 enumerado pelo núcleo.
    pub fn location(&self) -> (u8, u8) {
        (self.addr.slot, self.addr.function)
    }

    // Somente para os IDs explicitamente aceitos e com o dispositivo parado.
    unsafe fn prepare(addr: Address) -> Self {
        let mut bars = [None; 6];
        let mut ports = [None; 6];
        let cmd = addr.read(4) as u16;
        addr.command(cmd & !7);
        let mut i = 0;
        while i < 6 {
            let reg = 0x10 + 4 * i as u16;
            let low = addr.read(reg);
            let idx = i;
            i += 1;
            if low & 1 != 0 {
                if low & !3 != 0 {
                    addr.write_bar(reg, u32::MAX);
                    let mask = addr.read(reg);
                    addr.write_bar(reg, low);
                    ports[idx] = Bar::ports(low, mask);
                }
                continue;
            }
            let wide = match low & 6 {
                0 => false,
                4 if i < 6 => true,
                _ => continue,
            };
            let high = if wide {
                i += 1;
                addr.read(reg + 4)
            } else {
                0
            };
            if low & !15 == 0 && high == 0 {
                continue;
            }
            addr.write_bar(reg, u32::MAX);
            if wide {
                addr.write_bar(reg + 4, u32::MAX);
            }
            let mlo = addr.read(reg);
            let mhi = if wide { addr.read(reg + 4) } else { 0 };
            addr.write_bar(reg, low);
            if wide {
                addr.write_bar(reg + 4, high);
            }
            bars[idx] = Bar::decode(
                (high as u64) << 32 | low as u64,
                (mhi as u64) << 32 | mlo as u64,
                wide,
            );
        }
        addr.command((cmd | 2) & !4);
        Self { addr, bars, ports }
    }
    pub fn read8(&self, offset: u16) -> u8 {
        (self.addr.read(offset) >> ((offset & 3) * 8)) as u8
    }
    pub fn read16(&self, offset: u16) -> u16 {
        assert!(offset & 1 == 0);
        (self.addr.read(offset) >> ((offset & 2) * 8)) as u16
    }
    pub fn read32(&self, offset: u16) -> u32 {
        assert!(offset & 3 == 0);
        self.addr.read(offset)
    }
    pub fn enable_bus_master(&mut self) {
        unsafe {
            self.addr.command(self.read16(4) | 6);
        }
    }
    pub fn io_base(&self, bar: u8, bytes: u16) -> Option<u16> {
        let io = self.ports.get(bar as usize).copied().flatten()?;
        io.range(0, bytes.into())?.try_into().ok()
    }
    pub fn enable_io(&mut self) -> bool {
        unsafe { self.addr.command(self.read16(4) | 1) }
        self.read16(4) & 1 != 0
    }
    pub fn iomap(&self, bar: u8, offset: u32, len: u32) -> Option<IoMem> {
        let b = self.bars.get(bar as usize).copied().flatten()?;
        let physical = b.range(offset, len)?;
        let ptr = unsafe { memory::map_mmio(physical, len)? };
        Some(IoMem { ptr, len })
    }
}

pub(crate) fn virtio_map(
    dev: &Device,
    kind: u8,
    notify_index: u16,
    length: u32,
) -> Result<IoMem, &'static str> {
    const CAP_ERROR: &str = "Capacidade VirtIO invalida";
    let mut pos = u16::from(dev.read8(0x34));
    let mut visited = 0u64;
    while pos != 0 {
        let bit = 1u64 << (pos / 4);
        if pos < 0x40 || pos % 4 != 0 || visited & bit != 0 {
            return Err(CAP_ERROR);
        }
        visited |= bit;
        if dev.read8(pos) == 9 && dev.read8(pos + 3) == kind {
            let size = u16::from(dev.read8(pos + 2));
            let minimum = if kind == 2 { 20 } else { 16 };
            if size < minimum || pos + size > 256 {
                return Err(CAP_ERROR);
            }
            let bar = dev.read8(pos + 4);
            let rel = if kind == 2 {
                let multiplier = dev.read32(pos + 16);
                if multiplier != 0 && (!multiplier.is_power_of_two() || multiplier < 2) {
                    return Err(CAP_ERROR);
                }
                u32::from(notify_index)
                    .checked_mul(multiplier)
                    .ok_or(CAP_ERROR)?
            } else {
                0
            };
            let off = dev.read32(pos + 8).checked_add(rel).ok_or(CAP_ERROR)?;
            let align = if kind == 2 { 2 } else { 4 };
            if bar > 5
                || off % align != 0
                || off.checked_add(length).is_none()
                || dev.read32(pos + 12).saturating_sub(rel) < length
            {
                return Err(CAP_ERROR);
            }
            return dev.iomap(bar, off, length).ok_or(CAP_ERROR);
        }
        pos = u16::from(dev.read8(pos + 1));
    }
    Err(CAP_ERROR)
}

pub struct IoMem {
    ptr: *mut u8,
    len: u32,
}
fn valid_access(base: usize, len: u32, offset: u32, width: u32) -> bool {
    width.is_power_of_two()
        && offset.checked_add(width).is_some_and(|n| n <= len)
        && base
            .checked_add(offset as usize)
            .is_some_and(|n| n % width as usize == 0)
}
macro_rules! io {
    ($read:ident,$write:ident,$t:ty) => {
        pub fn $read(&self, offset: u32) -> $t {
            let p = self.at::<$t>(offset);
            unsafe { read_volatile(p) }
        }
        pub fn $write(&self, offset: u32, value: $t) {
            let p = self.at::<$t>(offset);
            unsafe { write_volatile(p, value) }
        }
    };
}
impl IoMem {
    pub(crate) fn raw(&self) -> *mut u8 {
        self.ptr
    }
    fn at<T>(&self, offset: u32) -> *mut T {
        assert!(valid_access(
            self.ptr as usize,
            self.len,
            offset,
            core::mem::size_of::<T>() as u32
        ));
        self.ptr.wrapping_add(offset as usize).cast()
    }
    io!(read8, write8, u8);
    io!(read16, write16, u16);
    io!(read32, write32, u32);
}

/// Despacha os dispositivos pelo ID. Um probe bem-sucedido assume a função.
pub fn register(drivers: &mut [Driver<'_>]) -> Option<PciId> {
    let mut display = None;
    let mut bound = 0;
    let mut found = 0;
    for slot in 0..32 {
        let mut multiple = false;
        for function in 0..8 {
            if function > 0 && !multiple {
                break;
            }
            let addr = Address { slot, function };
            let Some(id) = addr.identify() else { continue };
            found += 1;
            let header = (addr.read(0x0c) >> 16) as u8;
            if function == 0 {
                multiple = header & 0x80 != 0
            }
            if header & 0x7f != 0 {
                continue;
            }
            // Só leitura. Um fabricante conhecido não autoriza mapear BARs ou ativar DMA.
            if addr.read(8) >> 24 == 3 && display.is_none() {
                display = Some(id);
                crate::log!("GRAFICOS PCI {:04x}:{:04x}", id.vendor, id.device);
            }
            // O modelo de vídeo experimental só pode ser sondado no QEMU.
            if id == PciId::new(0x1002, 0x5159) && addr.read(0x2c) != 0x1100_1af4 {
                continue;
            }
            let Some(driver) = drivers.iter_mut().find(|d| d.matches(id)) else {
                continue;
            };
            crate::log!(
                "PCI 00:{:02x}.{} {:04x}:{:04x} {}",
                slot,
                function,
                id.vendor,
                id.device,
                driver.name
            );
            let mut dev = unsafe { Device::prepare(addr) };
            match (driver.probe)(&mut dev) {
                Ok(()) => {
                    bound += 1;
                    crate::log!("PROBE {} OK", driver.name);
                }
                Err(e) => {
                    // Evitar que um driver com falha continue fazendo DMA.
                    unsafe {
                        addr.command(dev.read16(4) & !4);
                    }
                    crate::log!("PROBE {} ERRO {}", driver.name, e);
                }
            }
        }
    }
    crate::log!("PCI barramento=0 funcoes={} vinculadas={}", found, bound);
    display
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selector_is_aligned() {
        assert_eq!(
            Address {
                slot: 31,
                function: 7
            }
            .selector(255),
            0x8000fffc
        );
    }
    #[test]
    fn bar32_and_64() {
        let b = Bar::decode(0xfeb00008, 0xfffff008, false).unwrap();
        assert_eq!(b.range(4092, 4), Some(0xfeb00ffc));
        assert_eq!(b.range(4093, 4), None);
        assert_eq!(b.range(0, 0), None);
        assert_eq!(b.range(u32::MAX, 2), None);
        let b = Bar::decode(0x1_0000_0004, 0xffff_ffff_ffff_c004, true).unwrap();
        assert_eq!((b.base, b.size), (0x1_0000_0000, 16384));
        assert!(Bar::decode(0, 0, true).is_none());
        assert!(Bar::decode(0x1000, 0xffffe000, false).is_none());
    }
    #[test]
    fn port_bar_bounds() {
        let b = Bar::ports(0xc001, 0xffff_ff01).unwrap();
        assert_eq!(b.range(0, 256), Some(0xc000));
        assert_eq!(b.range(0, 257), None);
        assert_eq!(Bar::ports(0xffc1, 0xffc1).unwrap().size, 64);
        assert!(Bar::ports(0xc041, 0xff01).is_none());
        assert!(Bar::ports(0xc000, 0xff01).is_none());
        assert!(Bar::ports(0xc001, 0xfac1).is_none());
        assert!(Bar::ports(0xcf9, 0xfff9).is_none());
        assert!(Bar::ports(0x10001, 0xff01).is_none());
    }
    #[test]
    fn reject_bad_mmio() {
        assert!(valid_access(0, 64, 60, 4));
        assert!(!valid_access(0, 64, 61, 4));
        assert!(!valid_access(2, 64, 0, 4));
        assert!(!valid_access(0, u32::MAX, u32::MAX, 1));
    }
    #[test]
    fn no_wildcard_binding() {
        let driver = Driver {
            name: "demo",
            ids: const { &[PciId::new(0x1234, 0x11e8)] },
            probe: &mut |_| Ok(()),
        };
        assert!(driver.matches(PciId::new(0x1234, 0x11e8)));
        assert!(!driver.matches(PciId::new(0x1234, 0x1111)));
    }
}
