//! Virtio GPU 2D, transporte PCI moderno. Uma fila de controle, um recurso
//! e um scanout. O alvo x86_64 usa little endian e DMA coerente.

use crate::compat::{dma_alloc, Device, Dma, IoMem};
use core::hint::spin_loop;
use core::mem::{offset_of, size_of, size_of_val};
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{fence, Ordering};

const COMMON: u8 = 1;
const NOTIFY: u8 = 2;
const DEVICE: u8 = 4;

struct Capability {
    bar: u8,
    offset: u32,
    len: u32,
    multiplier: u32,
}

// Os ponteiros da lista PCI convencional apontam para DWORDs em 0x40..0xff.
fn find_cap(read: impl Fn(u16) -> u8, kind: u8) -> Result<u16, &'static str> {
    let mut pos = u16::from(read(0x34));
    let mut visited = 0u64;
    while pos != 0 {
        let bit = 1u64 << (pos / 4);
        if pos < 0x40 || pos % 4 != 0 || visited & bit != 0 {
            return Err("GPU: lista de capacidades PCI invalida");
        }
        visited |= bit;
        if read(pos) == 0x09 && read(pos + 3) == kind {
            let size = u16::from(read(pos + 2));
            let min = if kind == NOTIFY { 20 } else { 16 };
            if size < min || pos + size > 256 {
                return Err("GPU: capacidade PCI truncada");
            }
            return Ok(pos);
        }
        pos = u16::from(read(pos + 1));
    }
    Err("GPU: capacidade virtio ausente")
}

impl Capability {
    fn read(dev: &Device, kind: u8) -> Result<Self, &'static str> {
        let pos = find_cap(|reg| dev.read8(reg), kind)?;
        Ok(Self {
            bar: dev.read8(pos + 4),
            offset: dev.read32(pos + 8),
            len: dev.read32(pos + 12),
            multiplier: if kind == NOTIFY {
                dev.read32(pos + 16)
            } else {
                0
            },
        })
    }

    fn map(&self, dev: &Device, rel: u32, size: u32) -> Result<IoMem, &'static str> {
        let start = self
            .offset
            .checked_add(rel)
            .ok_or("GPU: offset MMIO excedido")?;
        let align = if size == 2 { 2 } else { 4 };
        if self.bar > 5
            || start % align != 0
            || size > self.len.saturating_sub(rel)
            || start.checked_add(size).is_none()
        {
            return Err("GPU: intervalo MMIO invalido");
        }
        dev.iomap(self.bar, start, size)
            .ok_or("GPU: BAR indisponivel")
    }

    fn notify_offset(&self, index: u16) -> Result<u32, &'static str> {
        let mult = self.multiplier;
        if mult != 0 && (mult < 2 || !mult.is_power_of_two()) {
            return Err("GPU: multiplicador de notificacao invalido");
        }
        u32::from(index)
            .checked_mul(mult)
            .ok_or("GPU: notificacao fora da BAR")
    }
}

// Registradores de virtio_pci_common_cfg.
const DEV_FEATURE_SELECT: u32 = 0;
const DEV_FEATURE: u32 = 4;
const DRIVER_FEATURE_SELECT: u32 = 8;
const DRIVER_FEATURE: u32 = 12;
const NUM_QUEUES: u32 = 18;
const STATUS: u32 = 20;
const QUEUE_SELECT: u32 = 22;
const QUEUE_SIZE: u32 = 24;
const QUEUE_ENABLE: u32 = 28;
const QUEUE_NOTIFY_OFF: u32 = 30;
const QUEUE_DESC: u32 = 32;
const QUEUE_AVAIL: u32 = 40;
const QUEUE_USED: u32 = 48;

const ACK: u8 = 1;
const DRIVER: u8 = 2;
const DRIVER_OK: u8 = 4;
const FEATURES_OK: u8 = 8;
const NEEDS_RESET: u8 = 64;
const FAILED: u8 = 128;
const NEGOTIATED: u8 = ACK | DRIVER | FEATURES_OK;
const READY: u8 = NEGOTIATED | DRIVER_OK;

fn check_status(cfg: &IoMem, expected: u8) -> Result<(), &'static str> {
    let status = cfg.read8(STATUS);
    if status & (expected | NEEDS_RESET | FAILED) != expected {
        return Err("GPU: status virtio inesperado");
    }
    Ok(())
}

fn negotiate(cfg: &IoMem) -> Result<(), &'static str> {
    cfg.write8(STATUS, 0);
    for _ in 0..100_000 {
        if cfg.read8(STATUS) == 0 {
            break;
        }
        spin_loop();
    }
    if cfg.read8(STATUS) != 0 {
        return Err("GPU: tempo de reset excedido");
    }
    cfg.write8(STATUS, ACK);
    cfg.write8(STATUS, ACK | DRIVER);
    // Apenas VIRTIO_F_VERSION_1 (bit 32). Fila split sem EVENT_IDX.
    cfg.write32(DEV_FEATURE_SELECT, 1);
    if cfg.read32(DEV_FEATURE) & 1 == 0 {
        return Err("GPU: VIRTIO_F_VERSION_1 ausente");
    }
    cfg.write32(DRIVER_FEATURE_SELECT, 0);
    cfg.write32(DRIVER_FEATURE, 0);
    cfg.write32(DRIVER_FEATURE_SELECT, 1);
    cfg.write32(DRIVER_FEATURE, 1);
    cfg.write8(STATUS, NEGOTIATED);
    check_status(cfg, NEGOTIATED)
}

const QUEUE_LEN: usize = 2;
const DESC_NEXT: u16 = 1;
const DESC_WRITE: u16 = 2;
const NO_INTERRUPT: u16 = 1;
const RESOURCE: u32 = 1;
const FORMAT_B8G8R8X8: u32 = 2;
const FENCE: u32 = 1;
const CREATE_2D: u32 = 0x0101;
const SET_SCANOUT: u32 = 0x0103;
const FLUSH: u32 = 0x0104;
const TRANSFER_TO_HOST_2D: u32 = 0x0105;
const ATTACH_BACKING: u32 = 0x0106;
const OK_NODATA: u32 = 0x1100;

#[repr(C)]
struct Descriptor {
    address: u64,
    length: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
struct Available {
    flags: u16,
    index: u16,
    ring: [u16; QUEUE_LEN],
    used_event: u16,
}

#[repr(C)]
struct UsedEntry {
    id: u32,
    length: u32,
}

#[repr(C)]
struct Used {
    flags: u16,
    index: u16,
    ring: [UsedEntry; QUEUE_LEN],
    avail_event: u16,
}

#[repr(C)]
#[derive(Default)]
struct Header {
    kind: u32,
    flags: u32,
    fence_id: u64,
    context: u32,
    reserved: u32,
}

#[repr(C)]
struct Request {
    header: Header,
    words: [u32; 8],
}

#[repr(C, align(16))]
struct Ring {
    desc: [Descriptor; QUEUE_LEN],
    avail: Available,
    used: Used,
    request: Request,
    response: Header,
}

fn write_address(cfg: &IoMem, reg: u32, address: u64) {
    cfg.write32(reg, address as u32);
    cfg.write32(reg + 4, (address >> 32) as u32);
}

struct Queue {
    memory: Dma,
    notify: IoMem,
    completed: u64,
}

impl Queue {
    fn start(dev: &Device, cfg: &IoMem) -> Result<Self, &'static str> {
        negotiate(cfg)?;
        let gpu_cfg = Capability::read(dev, DEVICE)?.map(dev, 0, 12)?;
        if !(1..=16).contains(&gpu_cfg.read32(8)) {
            return Err("GPU: numero de scanouts invalido");
        }
        if cfg.read16(NUM_QUEUES) == 0 {
            return Err("GPU: fila de controle ausente");
        }
        cfg.write16(QUEUE_SELECT, 0);
        if cfg.read16(QUEUE_ENABLE) != 0 || cfg.read16(QUEUE_SIZE) < QUEUE_LEN as u16 {
            return Err("GPU: fila de controle indisponivel");
        }
        let cap = Capability::read(dev, NOTIFY)?;
        let rel = cap.notify_offset(cfg.read16(QUEUE_NOTIFY_OFF))?;
        let notify = cap.map(dev, rel, 2)?;
        let memory = dma_alloc(size_of::<Ring>()).ok_or("GPU: sem DMA para fila")?;
        let base = memory.phys();
        // SAFETY: a alocacao DMA e zerada, exclusiva e alinhada a pagina.
        unsafe {
            let ring = memory.ptr().cast::<Ring>();
            addr_of_mut!((*ring).avail.flags).write_volatile(NO_INTERRUPT);
        }
        cfg.write16(QUEUE_SIZE, QUEUE_LEN as u16);
        write_address(cfg, QUEUE_DESC, base);
        write_address(cfg, QUEUE_AVAIL, base + offset_of!(Ring, avail) as u64);
        write_address(cfg, QUEUE_USED, base + offset_of!(Ring, used) as u64);
        fence(Ordering::SeqCst);
        cfg.write16(QUEUE_ENABLE, 1);
        if cfg.read16(QUEUE_ENABLE) != 1 || cfg.read16(QUEUE_SIZE) != QUEUE_LEN as u16 {
            return Err("GPU: fila recusada");
        }
        cfg.write8(STATUS, READY);
        check_status(cfg, READY)?;
        Ok(Self {
            memory,
            notify,
            completed: 0,
        })
    }

    fn command(&mut self, kind: u32, args: &[u32]) -> Result<(), &'static str> {
        let mut words = [0; 8];
        words
            .get_mut(..args.len())
            .ok_or("GPU: comando muito grande")?
            .copy_from_slice(args);
        let seq = self.completed.wrapping_add(1);
        let slot = self.completed as usize % QUEUE_LEN;
        let header = Header {
            kind,
            flags: FENCE,
            fence_id: seq,
            ..Header::default()
        };
        let base = self.memory.phys();
        let ring = self.memory.ptr().cast::<Ring>();
        // SAFETY: a fila cabe em memory. Somente um comando por vez, sempre
        // com a cadeia 0 -> 1. O dispositivo recebe a cadeia ao ler avail.index.
        unsafe {
            addr_of_mut!((*ring).request).write_volatile(Request { header, words });
            addr_of_mut!((*ring).response).write_volatile(Header::default());
            addr_of_mut!((*ring).desc).write_volatile([
                Descriptor {
                    address: base + offset_of!(Ring, request) as u64,
                    length: (size_of::<Header>() + size_of_val(args)) as u32,
                    flags: DESC_NEXT,
                    next: 1,
                },
                Descriptor {
                    address: base + offset_of!(Ring, response) as u64,
                    length: size_of::<Header>() as u32,
                    flags: DESC_WRITE,
                    next: 0,
                },
            ]);
            addr_of_mut!((*ring).avail.ring[slot]).write_volatile(0);
            fence(Ordering::Release);
            addr_of_mut!((*ring).avail.index).write_volatile(seq as u16);
        }
        fence(Ordering::SeqCst);
        self.notify.write16(0, 0);
        for _ in 0..5_000_000 {
            // SAFETY: o dispositivo publica used.index por ultimo. O indice
            // compartilhado nunca determina um endereco lido pelo driver.
            let used = unsafe { addr_of!((*ring).used.index).read_volatile() };
            if used != self.completed as u16 {
                if used != seq as u16 {
                    return Err("GPU: indice de retorno inesperado");
                }
                fence(Ordering::Acquire);
                // SAFETY: o slot local esta em 0..QUEUE_LEN e foi devolvido.
                let (entry, response) = unsafe {
                    (
                        addr_of!((*ring).used.ring[slot]).read_volatile(),
                        addr_of!((*ring).response).read_volatile(),
                    )
                };
                validate_reply(entry, response, seq)?;
                self.completed = seq;
                return Ok(());
            }
            spin_loop();
        }
        Err("GPU: tempo de resposta excedido")
    }
}

fn validate_reply(entry: UsedEntry, response: Header, seq: u64) -> Result<(), &'static str> {
    if entry.id != 0 || entry.length != size_of::<Header>() as u32 {
        return Err("GPU: descritor de retorno invalido");
    }
    if response.kind != OK_NODATA {
        return Err("GPU: comando 2D recusado");
    }
    if response.flags & FENCE == 0 || response.fence_id != seq {
        return Err("GPU: fence incorreta");
    }
    Ok(())
}

pub struct Gpu {
    common: IoMem,
    queue: Queue,
    backing: Dma,
    width: u32,
    height: u32,
    bytes: u32,
    failed: bool,
}

fn framebuffer_bytes(width: u32, height: u32) -> Result<u32, &'static str> {
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .filter(|&n| n != 0)
        .ok_or("GPU: dimensoes invalidas")
}

fn mark_failed(common: &IoMem) {
    common.write8(STATUS, common.read8(STATUS) | FAILED);
}

pub fn init(device: &mut Device, width: u32, height: u32) -> Result<Gpu, &'static str> {
    let bytes = framebuffer_bytes(width, height)?;
    if device.read32(0) != 0x1050_1af4 || device.read16(6) & 0x10 == 0 {
        return Err("GPU: requer virtio-gpu PCI moderno");
    }
    let common = Capability::read(device, COMMON)?.map(device, 0, 56)?;
    device.enable_bus_master();
    let start = || -> Result<_, &'static str> {
        let mut queue = Queue::start(device, &common)?;
        let backing = dma_alloc(bytes as usize).ok_or("GPU: sem DMA para pixels")?;
        queue.command(CREATE_2D, &[RESOURCE, FORMAT_B8G8R8X8, width, height])?;
        let addr = backing.phys();
        // Uma virtio_gpu_mem_entry contigua, depois de resource_id e nr_entries.
        queue.command(
            ATTACH_BACKING,
            &[RESOURCE, 1, addr as u32, (addr >> 32) as u32, bytes, 0],
        )?;
        check_status(&common, READY)?;
        Ok((queue, backing))
    };
    let (queue, backing) = start().inspect_err(|_| mark_failed(&common))?;
    Ok(Gpu {
        common,
        queue,
        backing,
        width,
        height,
        bytes,
        failed: false,
    })
}

impl Gpu {
    /// Pixels 0xXXRRGGBB, linhas contiguas. Apos uma falha o DMA pode
    /// continuar pendente e o buffer deixa de ser emprestado.
    pub fn pixels(&mut self) -> &mut [u32] {
        if self.failed {
            return &mut [];
        }
        // SAFETY: backing tem bytes/4 pixels alinhados e inicializados.
        // O emprestimo exclusivo impede present() durante o desenho.
        unsafe {
            core::slice::from_raw_parts_mut(
                self.backing.ptr().cast::<u32>(),
                self.bytes as usize / 4,
            )
        }
    }

    pub fn present(&mut self) -> Result<(), &'static str> {
        if self.failed {
            return Err("GPU: dispositivo em falha");
        }
        self.display().inspect_err(|_| {
            self.failed = true;
            mark_failed(&self.common);
        })
    }

    fn display(&mut self) -> Result<(), &'static str> {
        let (w, h) = (self.width, self.height);
        check_status(&self.common, READY)?;
        self.queue
            .command(TRANSFER_TO_HOST_2D, &[0, 0, w, h, 0, 0, RESOURCE, 0])?;
        self.queue
            .command(SET_SCANOUT, &[0, 0, w, h, 0, RESOURCE])?;
        self.queue.command(FLUSH, &[0, 0, w, h, RESOURCE, 0])?;
        check_status(&self.common, READY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_queue_layout() {
        assert_eq!(size_of::<Descriptor>(), 16);
        assert_eq!(size_of::<UsedEntry>(), 8);
        assert_eq!(size_of::<Header>(), 24);
        assert_eq!(size_of::<Request>(), 56);
        assert_eq!(offset_of!(Ring, desc), 0);
        assert_eq!(offset_of!(Ring, avail), 32);
        assert_eq!(offset_of!(Ring, used) % 4, 0);
        assert_eq!(offset_of!(Available, ring), 4);
        assert_eq!(offset_of!(Used, ring), 4);
        assert!(size_of::<Ring>() <= 4096);
    }

    #[test]
    fn pci_list_is_bounded() {
        let mut pci = [0u8; 256];
        pci[0x34] = 0x40;
        pci[0x41] = 0x60;
        pci[0x60..0x64].copy_from_slice(&[9, 0x40, 20, NOTIFY]);
        assert_eq!(find_cap(|i| pci[i as usize], NOTIFY), Ok(0x60));
        assert!(find_cap(|i| pci[i as usize], COMMON).is_err());
        pci[0x62] = 16;
        assert!(find_cap(|i| pci[i as usize], NOTIFY).is_err());
        pci[0x34] = 0xfc;
        pci[0xfc..].copy_from_slice(&[9, 0, 20, NOTIFY]);
        assert!(find_cap(|i| pci[i as usize], NOTIFY).is_err());
    }

    #[test]
    fn checked_dimensions_and_doorbell() {
        assert_eq!(framebuffer_bytes(1024, 768), Ok(3_145_728));
        assert!(framebuffer_bytes(0, 32).is_err());
        assert!(framebuffer_bytes(65536, 65536).is_err());
        assert!(framebuffer_bytes(32768, 32768).is_err());
        let mut cap = Capability {
            bar: 2,
            offset: 0,
            len: 4096,
            multiplier: 4,
        };
        assert_eq!(cap.notify_offset(7), Ok(28));
        cap.multiplier = 0;
        assert_eq!(cap.notify_offset(7), Ok(0));
        cap.multiplier = 1 << 31;
        assert!(cap.notify_offset(2).is_err());
    }

    #[test]
    fn reject_bad_completions() {
        let reply = |id, length, fence_id| {
            let h = Header {
                kind: OK_NODATA,
                flags: FENCE,
                fence_id,
                ..Header::default()
            };
            validate_reply(UsedEntry { id, length }, h, 17)
        };
        assert!(reply(0, 24, 17).is_ok());
        assert!(reply(1, 24, 17).is_err());
        assert!(reply(0, 20, 17).is_err());
        assert!(reply(0, 24, 16).is_err());
    }
}
