//! Alocação contígua por região física e janela MMIO em uma entrada PML4 livre.
//! Apenas páginas USABLE abaixo de 4 GiB. DMA concedida até o próximo boot.
use core::{
    arch::asm,
    ptr,
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
};

const PAGE: u64 = 4096;
const MASK: u64 = 0x000f_ffff_ffff_f000;
const MAX_REGIONS: usize = 128;
static POOL: Pool = Pool::new();
static OFFSET: AtomicU64 = AtomicU64::new(0);
static WINDOW: AtomicU64 = AtomicU64::new(0);
// Uma janela de 10 MiB comporta um quadro de até 1920 × 1080 e os demais BARs.
const MMIO_TABLES: u64 = 5;
static LEAVES: AtomicU64 = AtomicU64::new(0);
static MAPPED: AtomicU64 = AtomicU64::new(0);

fn up(n: u64) -> Option<u64> {
    Some(n.checked_add(PAGE - 1)? & !(PAGE - 1))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Region {
    start: u64,
    end: u64,
}
impl Region {
    fn usable(base: u64, len: u64) -> Option<Self> {
        let start = up(base.max(1 << 20))?;
        let end = base.checked_add(len)?.min(1 << 32) & !(PAGE - 1);
        (start < end).then_some(Self { start, end })
    }
    fn len(self) -> u64 {
        self.end - self.start
    }
}

/// Mapa ordenado por endereço, sem sobreposições e sem uso do heap.
#[derive(Clone, Copy)]
pub struct Regions {
    entries: [Region; MAX_REGIONS],
    count: usize,
}

impl Regions {
    /// Limine ordena o mapa por base. Entradas reservadas podem se
    /// sobrepor entre si, mas nunca a uma região que vamos usar.
    pub fn from_map(entries: impl Iterator<Item = Option<(u64, u64, bool)>>) -> Option<Self> {
        let mut map = Self {
            entries: [Region { start: 0, end: 0 }; MAX_REGIONS],
            count: 0,
        };
        let (mut previous, mut usable_end, mut high) = (0, 0, 0);
        for entry in entries {
            let (base, len, usable) = entry?;
            if len == 0 {
                continue;
            }
            let end = base.checked_add(len)?;
            if base < previous || base < usable_end || (usable && base < high) {
                return None;
            }
            previous = base;
            high = high.max(end);
            if !usable {
                continue;
            }
            usable_end = end;
            let Some(region) = Region::usable(base, len) else {
                continue;
            };
            if let Some(last) = map.entries[..map.count].last_mut() {
                if last.end == region.start {
                    last.end = region.end;
                    continue;
                }
            }
            // Nunca truncar um mapa maior do que o limite do núcleo.
            *map.entries.get_mut(map.count)? = region;
            map.count += 1;
        }
        (map.count > 0).then_some(map)
    }

    pub fn len(&self) -> u64 {
        self.entries[..self.count].iter().map(|r| r.len()).sum()
    }
}

struct Slot {
    next: AtomicU64,
    end: AtomicU64,
}

impl Slot {
    fn remaining(&self) -> u64 {
        self.end.load(Ordering::Relaxed) - self.next.load(Ordering::Relaxed)
    }
}

struct Pool {
    slots: [Slot; MAX_REGIONS],
    count: AtomicUsize,
}

impl Pool {
    const fn new() -> Self {
        Self {
            slots: [const {
                Slot {
                    next: AtomicU64::new(0),
                    end: AtomicU64::new(0),
                }
            }; MAX_REGIONS],
            count: AtomicUsize::new(0),
        }
    }

    // Exclusivo da CPU de boot. Publica os limites só depois do último slot.
    fn publish(&self, map: &Regions) {
        for (slot, region) in self.slots.iter().zip(&map.entries[..map.count]) {
            slot.next.store(region.start, Ordering::Relaxed);
            slot.end.store(region.end, Ordering::Relaxed);
        }
        self.count.store(map.count, Ordering::Release);
    }

    fn slots(&self) -> &[Slot] {
        &self.slots[..self.count.load(Ordering::Acquire)]
    }

    fn reserve(&self, bytes: usize) -> Option<(u64, u64)> {
        let len = up(bytes as u64)?;
        if len == 0 {
            return None;
        }
        loop {
            // Menor sobra que comporta o pedido. Preserva blocos grandes
            // para o heap, vídeo e processos, mesmo após vários pedidos.
            let (slot, _) = self
                .slots()
                .iter()
                .map(|s| (s, s.remaining()))
                .filter(|(_, space)| *space >= len)
                .min_by_key(|(_, space)| *space)?;
            let end = slot.end.load(Ordering::Relaxed);
            if let Ok(start) = slot
                .next
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                    n.checked_add(len).filter(|last| *last <= end)
                })
            {
                return Some((start, len));
            }
        }
    }

    fn available(&self) -> u64 {
        self.slots().iter().map(Slot::remaining).sum()
    }
}

pub struct Dma {
    phys: u64,
    ptr: *mut u8,
}
impl Dma {
    pub fn phys(&self) -> u64 {
        self.phys
    }
    pub fn ptr(&self) -> *mut u8 {
        self.ptr
    }
}

pub fn dma_alloc(bytes: usize) -> Option<Dma> {
    let (phys, len) = POOL.reserve(bytes)?;
    let ptr = OFFSET.load(Ordering::Relaxed).checked_add(phys)? as *mut u8;
    // Apenas memória USABLE, alinhada e concedida uma única vez.
    unsafe { ptr::write_bytes(ptr, 0, len as usize) };
    Some(Dma { phys, ptr })
}

/// # Safety
/// Uma chamada na CPU de boot em paginação de quatro níveis. As regiões devem
/// pertencer exclusivamente ao kernel e ser acessíveis pelo mapeamento direto.
pub unsafe fn init(region: Regions, offset: u64) -> Option<()> {
    let cr4: u64;
    asm!("mov {}, cr4",out(reg) cr4, options(nomem,nostack,preserves_flags));
    if cr4 & (1 << 12) != 0
        || !offset.is_multiple_of(PAGE)
        || offset < 0xffff_8000_0000_0000
        || POOL.count.load(Ordering::Relaxed) != 0
    {
        return None;
    }
    offset.checked_add(region.entries[region.count - 1].end)?;
    OFFSET.store(offset, Ordering::Relaxed);
    POOL.publish(&region);
    let cr3: u64;
    asm!("mov {}, cr3",out(reg) cr3, options(nomem,nostack,preserves_flags));
    let root = offset.checked_add(cr3 & MASK)? as *mut u64;
    let slot = (257..510)
        .rev()
        .find(|s| ptr::read_volatile(root.add(*s)) == 0)?;
    let pdpt = dma_alloc(4096)?;
    let pd = dma_alloc(4096)?;
    let pt = dma_alloc(MMIO_TABLES as usize * 4096)?;
    for i in 0..MMIO_TABLES {
        ptr::write_volatile(
            pd.ptr().cast::<u64>().add(i as usize),
            (pt.phys() + 4096 * i) | 3,
        );
    }
    ptr::write_volatile(pdpt.ptr().cast::<u64>(), pd.phys() | 3);
    ptr::write_volatile(root.add(slot), pdpt.phys() | 3);
    LEAVES.store(pt.ptr() as u64, Ordering::Relaxed);
    WINDOW.store(
        0xffff_0000_0000_0000 | ((slot as u64) << 39),
        Ordering::Release,
    );
    Some(())
}

/// # Safety
/// O intervalo deve ser um BAR de MMIO atribuído pelo firmware, nunca RAM.
pub unsafe fn map_mmio(physical: u64, len: u32) -> Option<*mut u8> {
    let window = WINDOW.load(Ordering::Acquire);
    if window == 0
        || len == 0
        || physical < 0x100000
        || physical.checked_add(len as u64)? > (1 << 52)
    {
        return None;
    }
    let table = LEAVES.load(Ordering::Relaxed) as *mut u64;
    let skew = physical & (PAGE - 1);
    let count = up(skew + len as u64)? / PAGE;
    let base = MAPPED
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            n.checked_add(count)
                .filter(|last| *last <= MMIO_TABLES * 512)
        })
        .ok()?;
    // PAT3 = UC pelo contrato do Limine. NX apenas quando EFER.NXE está ativo.
    let efer: u32;
    asm!("rdmsr",in("ecx")0xc0000080u32,out("eax")efer,out("edx")_,options(nostack));
    let nx = if efer & (1 << 11) != 0 { 1u64 << 63 } else { 0 };
    for i in 0..count {
        let addr = window + (base + i) * PAGE;
        let entry = ((physical & MASK) + i * PAGE) | 0x1b | nx;
        ptr::write_volatile(table.add((base + i) as usize), entry);
        asm!("invlpg [{}]",in(reg) addr,options(nostack,preserves_flags));
    }
    Some((window + base * PAGE + skew) as *mut u8)
}
pub fn available_kib() -> u64 {
    POOL.available() / 1024
}
/// Copia somente a metade superior do mapa atual. A árvore de usuários
/// nunca recebe U/S no lado do kernel, nem nos mapeamentos do carregador.
#[cfg(not(test))]
pub unsafe fn kernel_half(root: *mut u64) {
    let cr3: u64;
    asm!("mov {},cr3",out(reg)cr3,options(nostack,preserves_flags));
    let old = (OFFSET.load(Ordering::Acquire) + (cr3 & MASK)) as *const u64;
    for i in 256..512 {
        root.add(i).write(old.add(i).read_volatile() & !4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclude_reserved_edges() {
        assert_eq!(Region::usable(0, 0x100fff), None);
        assert_eq!(Region::usable(0x100001, 0x3fff).unwrap().len(), 0x3000);
        assert_eq!(Region::usable((1 << 32) - 4096, 8192).unwrap().len(), 4096);
    }
    #[test]
    fn forbid_overflow() {
        assert_eq!(Region::usable(0x100000, u64::MAX), None);
        assert_eq!(up(u64::MAX), None);
        assert!(dma_alloc(0).is_none());
    }

    const BASE: u64 = 1 << 20;

    fn map(entries: &[(u64, u64, bool)]) -> Option<Regions> {
        Regions::from_map(entries.iter().copied().map(Some))
    }

    #[test]
    fn rejects_overlaps_and_bad_maps() {
        assert!(map(&[]).is_none());
        assert!(map(&[(BASE, PAGE, false)]).is_none());
        assert!(map(&[(BASE, u64::MAX, true)]).is_none());
        assert!(Regions::from_map([Some((BASE, PAGE, true)), None].into_iter()).is_none());
        for (left, right) in [(true, true), (true, false), (false, true)] {
            assert!(map(&[(BASE, PAGE, left), (BASE + PAGE - 1, PAGE, right)]).is_none());
        }
        assert!(map(&[(BASE + PAGE, PAGE, true), (BASE, PAGE, true)]).is_none());
        assert!(map(&[
            (BASE, 4 * PAGE, false),
            (BASE + PAGE, PAGE, false),
            (BASE + 2 * PAGE, PAGE, true)
        ])
        .is_none());
        let many = (0..=MAX_REGIONS).map(|i| Some((BASE + 2 * PAGE * i as u64, PAGE, true)));
        assert!(Regions::from_map(many.clone().take(MAX_REGIONS)).is_some());
        assert!(Regions::from_map(many).is_none());
    }

    #[test]
    fn merges_only_contiguous_usable_pages_and_honors_dma_limit() {
        let top = 1u64 << 32;
        let map = map(&[
            (BASE - 1, PAGE + 1, true),
            (BASE + PAGE, 2 * PAGE, true),
            (BASE + 3 * PAGE, 2 * PAGE, false),
            (BASE + 4 * PAGE, PAGE, false),
            (top - PAGE, 2 * PAGE, true),
            (top + PAGE, PAGE, true),
        ])
        .unwrap();
        assert_eq!(map.count, 2);
        assert_eq!(map.len(), 4 * PAGE);
        let pool = Pool::new();
        pool.publish(&map);
        assert_eq!(pool.reserve(3 * PAGE as usize), Some((BASE, 3 * PAGE)));
        assert_eq!(pool.reserve(1), Some((top - PAGE, PAGE)));
        assert_eq!(pool.reserve(1), None);
        assert_eq!(pool.available(), 0);
    }

    #[test]
    fn best_fit_tracks_remainders_and_never_crosses_gaps() {
        let map = map(&[
            (BASE, 8 * PAGE, true),
            (BASE + 9 * PAGE, 5 * PAGE, true),
            (BASE + 14 * PAGE, PAGE, false),
            (BASE + 15 * PAGE, 3 * PAGE, true),
        ])
        .unwrap();
        let pool = Pool::new();
        assert!(pool.reserve(1).is_none());
        pool.publish(&map);
        for bytes in [0, usize::MAX, 8 * PAGE as usize + 1] {
            assert_eq!(pool.reserve(bytes), None);
            assert_eq!(pool.available(), map.len());
        }
        assert_eq!(
            pool.reserve(3 * PAGE as usize + 1),
            Some((BASE + 9 * PAGE, 4 * PAGE))
        );
        assert_eq!(pool.reserve(2), Some((BASE + 13 * PAGE, PAGE)));
        assert_eq!(pool.reserve(2048), Some((BASE + 15 * PAGE, PAGE)));
        assert_eq!(pool.reserve(8 * PAGE as usize), Some((BASE, 8 * PAGE)));
        assert_eq!(pool.available(), 2 * PAGE);
        assert_eq!(
            pool.reserve(2 * PAGE as usize),
            Some((BASE + 16 * PAGE, 2 * PAGE))
        );
        assert_eq!(pool.available(), 0);
    }

    #[test]
    fn atomically_issues_each_page_once() {
        let pool = Pool::new();
        pool.publish(
            &map(&[
                (BASE, 256 * PAGE, true),
                (BASE + 300 * PAGE, 128 * PAGE, true),
            ])
            .unwrap(),
        );
        let mut addresses = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        core::iter::from_fn(|| pool.reserve(1).map(|(start, _)| start))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        addresses.sort_unstable();
        let expected: Vec<_> = (0..256).chain(300..428).map(|i| BASE + i * PAGE).collect();
        assert_eq!(addresses, expected);
        assert_eq!(pool.available(), 0);
    }
}
