//! Ethernet PCI do QEMU. RTL8139 em modo legado. Uma CPU, E/S por portas, sem IRQ.
//! A placa recebe os endereços físicos de uma alocação exclusiva de DMA.
use crate::{
    compat::{dma_alloc, Device, Dma},
    serial::{in32, in8, out16, out32, out8},
};
use core::{
    arch::asm,
    sync::atomic::{fence, Ordering},
};

const TSD: u16 = 0x10;
const TSAD: u16 = 0x20;
const RBSTART: u16 = 0x30;
const CMD: u16 = 0x37;
const CAPR: u16 = 0x38;
const CBR: u16 = 0x3a;
const IMR: u16 = 0x3c;
const ISR: u16 = 0x3e;
const TCR: u16 = 0x40;
const RCR: u16 = 0x44;
const CONFIG1: u16 = 0x52;
const BMSR: u16 = 0x64;

const RESET: u8 = 0x10;
const RX_TX: u8 = 0x0c;
const EMPTY: u8 = 1;
const RX_OVERFLOW: u16 = (1 << 4) | (1 << 6);
const TX_HOST: u32 = 1 << 13;
const TX_OK: u32 = 1 << 15;
const TX_ERRORS: u32 = (1 << 14) | (7 << 29);
const RING: usize = 32 * 1024;
const TX_SLOTS: usize = 4;
const SLOT: usize = 2048;
const DMA_SIZE: usize = RING + TX_SLOTS * SLOT;
const HEADER: usize = 4;
const FCS: usize = 4;
const FRAME: core::ops::RangeInclusive<usize> = 14..=1514;
const POLLS: usize = 4096;

pub struct Realtek {
    io: u16,
    mac: [u8; 6],
    dma: Dma,
    rx: usize,
    tx: usize,
    stalled: u8,
    ready: bool,
}

unsafe fn in16(port: u16) -> u16 {
    let value: u16;
    asm!("in ax, dx", in("dx") port, out("ax") value, options(nomem, nostack, preserves_flags));
    value
}

fn valid_dma(base: u64) -> bool {
    base != 0 && base & 255 == 0 && base <= (1u64 << 32) - DMA_SIZE as u64
}

fn reset(io: u16) -> bool {
    // Apenas BAR0 de E/S validado por probe. A máscara fica zerada inclusive
    // durante a reconfiguração após uma perda de sincronismo do anel.
    unsafe {
        out16(io + IMR, 0);
        out8(io + CMD, RESET);
        for _ in 0..POLLS {
            if in8(io + CMD) & RESET == 0 {
                fence(Ordering::SeqCst);
                return true;
            }
            core::hint::spin_loop();
        }
    }
    false
}

fn realtek(dev: &mut Device) -> Result<Realtek, &'static str> {
    if dev.read32(0) != 0x8139_10ec {
        return Err("PCI nao e RTL8139");
    }
    let io = dev.io_base(0, 256).ok_or("RTL8139 sem BAR de E/S")?;
    if !dev.enable_io() {
        return Err("RTL8139 sem E/S");
    }
    // O enumerador PCI ainda mantém bus master desativado.
    unsafe { out8(io + CONFIG1, 0) };
    if !reset(io) {
        return Err("RTL8139 sem resposta");
    }
    let mac: [u8; 6] = core::array::from_fn(|i| unsafe { in8(io + i as u16) });
    if mac == [0; 6] || mac[0] & 1 != 0 {
        return Err("RTL8139 MAC invalido");
    }
    let dma = dma_alloc(DMA_SIZE).ok_or("sem memoria para RTL8139")?;
    if !valid_dma(dma.phys()) {
        return Err("RTL8139 DMA invalido");
    }
    let mut card = Realtek {
        io,
        mac,
        dma,
        rx: 0,
        tx: 0,
        stalled: 0,
        ready: false,
    };
    dev.enable_bus_master();
    if dev.read16(4) & 5 != 5 {
        return Err("RTL8139 sem DMA");
    }
    card.configure();
    if !card.ready {
        return Err("RTL8139 nao iniciou");
    }
    Ok(card)
}

fn next_rx(cursor: usize, length: usize) -> usize {
    (cursor + HEADER + length).next_multiple_of(4) & (RING - 1)
}

// O produtor pode estar atrás do consumidor após a volta do anel.
fn committed(cursor: usize, producer: u16, length: usize) -> bool {
    let available = (producer as usize).wrapping_sub(cursor) & (RING - 1);
    length != 0xfff0 && length >= FCS && HEADER + length <= available
}

fn accepted(status: u16, length: usize, capacity: usize) -> Option<usize> {
    // ROK sem falhas de alinhamento, CRC, comprimento ou símbolo.
    let size = length.checked_sub(FCS)?;
    (status & 0x3f == 1 && FRAME.contains(&size) && size <= capacity).then_some(size)
}

fn stage(slot: &mut [u8], packet: &[u8]) -> usize {
    let len = packet.len().max(60);
    slot[..packet.len()].copy_from_slice(packet);
    slot[packet.len()..len].fill(0);
    len
}

impl Realtek {
    fn mac(&self) -> [u8; 6] {
        self.mac
    }

    fn link(&self) -> bool {
        if !self.ready {
            return false;
        }
        // O bit Link Status do PHY pode reter a última perda de sinal.
        let status = unsafe {
            in16(self.io + BMSR);
            in16(self.io + BMSR)
        };
        status != 0xffff && status & 4 != 0
    }

    fn configure(&mut self) {
        let io = self.io;
        let base = self.dma.phys() as u32;
        self.rx = 0;
        self.tx = 0;
        self.stalled = 0;
        // Após reset, RX e TX estão parados. A faixa de DMA inteira cabe
        // em 32 bits. Os quatro endereços TX ficam depois do anel RX.
        unsafe {
            out16(io + IMR, 0);
            out16(io + ISR, 0xffff);
            out32(io + RBSTART, base);
            for i in 0..TX_SLOTS {
                out32(io + TSAD + 4 * i as u16, base + (RING + i * SLOT) as u32);
            }
            fence(Ordering::SeqCst);
            out8(io + CMD, RX_TX);
            // IFG de 96 bits, rajadas de até 1024 bytes, CRC automático.
            out32(io + TCR, (3 << 24) | (6 << 8));
            // RBLEN=10 (32 KiB), WRAP=0 (divide quadros na borda).
            // Receber apenas unicast próprio e broadcast, sem promíscuo.
            out32(io + RCR, (7 << 13) | (2 << 11) | (7 << 8) | 0x0a);
            out16(io + CAPR, 0u16.wrapping_sub(16));
            self.ready = in8(io + CMD) & (RX_TX | RESET) == RX_TX;
        }
    }

    fn recover(&mut self) {
        self.ready = false;
        if reset(self.io) {
            self.configure();
        }
    }

    /// Entrega no máximo um quadro por consulta, sem o FCS. Uma saída
    /// pequena descarta o quadro inteiro, sem entregar um prefixo truncado.
    fn receive(&mut self, packet: &mut [u8]) -> Option<usize> {
        if !self.ready || unsafe { in8(self.io + CMD) } & EMPTY != 0 {
            return None;
        }
        let status = unsafe { in16(self.io + ISR) };
        if status & RX_OVERFLOW != 0 {
            self.recover();
            return None;
        }
        let producer = unsafe { in16(self.io + CBR) };
        fence(Ordering::SeqCst);
        // rx é sempre múltiplo de quatro e menor que RING. O cabeçalho
        // nunca cruza a borda. O comprimento da placa inclui o FCS.
        let ptr = self.dma.ptr();
        let header = unsafe { ptr.add(self.rx).cast::<u32>().read_volatile() };
        let length = (header >> 16) as usize;
        if !committed(self.rx, producer, length) {
            // Cabeçalho em trânsito ou incoerente. Não avançar CAPR nem
            // aguardar em laço. Um dispositivo travado perde a fila.
            self.stalled += 1;
            if self.stalled == 8 {
                self.recover();
            }
            return None;
        }
        self.stalled = 0;
        let size = accepted(header as u16, length, packet.len());
        if let Some(n) = size {
            for (i, byte) in packet[..n].iter_mut().enumerate() {
                let offset = (self.rx + HEADER + i) & (RING - 1);
                // A placa só pode reutilizar esta região após a escrita de CAPR.
                *byte = unsafe { ptr.add(offset).read_volatile() };
            }
        }
        self.rx = next_rx(self.rx, length);
        fence(Ordering::SeqCst);
        unsafe {
            out16(self.io + CAPR, (self.rx as u16).wrapping_sub(16));
            out16(self.io + ISR, status & 3);
        }
        size
    }

    /// Envia um quadro sem FCS. Retorna o resultado local do descritor TX.
    fn send(&mut self, packet: &[u8]) -> bool {
        if !FRAME.contains(&packet.len()) || !self.link() {
            return false;
        }
        let reg = self.io + TSD + 4 * self.tx as u16;
        if unsafe { in32(reg) } & TX_HOST == 0 {
            return false;
        }
        fence(Ordering::SeqCst);
        // O descritor pertence à CPU. A referência mutável não sobrevive
        // à publicação do comprimento, que inicia a leitura pelo controlador.
        let len = {
            let offset = RING + self.tx * SLOT;
            let buffer =
                unsafe { core::slice::from_raw_parts_mut(self.dma.ptr().add(offset), SLOT) };
            stage(buffer, packet)
        };
        fence(Ordering::SeqCst);
        unsafe { out32(reg, (8 << 16) | len as u32) };
        self.tx = (self.tx + 1) % TX_SLOTS;
        for _ in 0..POLLS {
            let status = unsafe { in32(reg) };
            if status & TX_ERRORS != 0 {
                break;
            }
            if status & (TX_HOST | TX_OK) == (TX_HOST | TX_OK) {
                unsafe { out16(self.io + ISR, 0x000c) };
                return true;
            }
            core::hint::spin_loop();
        }
        self.recover();
        false
    }
}

impl Drop for Realtek {
    fn drop(&mut self) {
        // As páginas são permanentes no alocador atual.
        unsafe {
            out16(self.io + IMR, 0);
            out8(self.io + CMD, 0);
        }
    }
}

#[path = "e1000.rs"]
mod intel;
#[path = "virtio_net.rs"]
mod virtio;
pub trait Ethernet {
    fn name(&self) -> &'static str;
    fn mac(&self) -> [u8; 6];
    fn link(&self) -> bool;
    fn receive(&mut self, packet: &mut [u8]) -> Option<usize>;
    fn send(&mut self, packet: &[u8]) -> bool;
}
impl Ethernet for Realtek {
    fn name(&self) -> &'static str {
        "Realtek RTL8139"
    }
    fn mac(&self) -> [u8; 6] {
        self.mac()
    }
    fn link(&self) -> bool {
        self.link()
    }
    fn send(&mut self, packet: &[u8]) -> bool {
        self.send(packet)
    }
    fn receive(&mut self, packet: &mut [u8]) -> Option<usize> {
        self.receive(packet)
    }
}
pub type Card = alloc::boxed::Box<dyn Ethernet>;
pub fn probe(dev: &mut Device) -> Result<Card, &'static str> {
    use alloc::boxed::Box;
    match dev.read16(0) {
        0x10ec => Ok(Box::new(realtek(dev)?)),
        0x8086 => Ok(Box::new(intel::probe(dev)?)),
        0x1af4 => Ok(Box::new(virtio::probe(dev)?)),
        _ => Err("Ethernet desconhecida"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enderecos_dma_alinhados_e_abaixo_de_4_gib() {
        let last = (1u64 << 32) - DMA_SIZE as u64;
        assert!(valid_dma(last));
        assert!(valid_dma(0x10_0000));
        for base in [0, 0x10_0001, last + 256, u64::MAX - 255] {
            assert!(!valid_dma(base));
        }
    }

    #[test]
    fn anel_avanca_com_cabecalho_fcs_e_alinhamento() {
        assert_eq!(next_rx(0, 64), 68);
        assert_eq!(next_rx(0, 65), 72);
        assert_eq!(next_rx(RING - 68, 64), 0);
        assert_eq!(next_rx(RING - 4, 64), 64);
        for cursor in (0..RING).step_by(4) {
            let next = next_rx(cursor, 1518);
            assert!(next < RING && next.is_multiple_of(4));
            assert!(committed(cursor, next as u16, 1518));
        }
    }

    #[test]
    fn espera_registro_completo_inclusive_na_borda() {
        assert!(committed(RING - 12, 56, 64));
        assert!(!committed(RING - 12, 52, 64));
        assert!(!committed(0, 0, 64));
        assert!(!committed(0, 200, 0xfff0));
        assert!(!committed(0, 200, 0));
    }

    #[test]
    fn descarta_erros_e_nunca_entrega_fcs_ou_prefixo() {
        assert_eq!(accepted(0x4001, 1518, 1514), Some(1514));
        assert_eq!(accepted(0x2001, 64, 60), Some(60));
        assert_eq!(accepted(1, 18, 14), Some(14));
        assert_eq!(accepted(1, 64, 59), None);
        for len in [0, 3, 17, 1519, 65535] {
            assert_eq!(accepted(1, len, 65535), None);
        }
        for status in [0, 3, 5, 9, 17, 33] {
            assert_eq!(accepted(status, 64, 60), None);
        }
    }

    #[test]
    fn preenche_quadro_curto_sem_revelar_conteudo_anterior() {
        let mut slot = [0x55; SLOT];
        assert_eq!(stage(&mut slot, &[0xab; 42]), 60);
        assert_eq!(slot[..42], [0xab; 42]);
        assert_eq!(slot[42..60], [0; 18]);
        assert_eq!(slot[60], 0x55);
        assert_eq!(stage(&mut slot, &[0x33; 1514]), 1514);
        assert_eq!(slot[1514], 0x55);
    }
}
