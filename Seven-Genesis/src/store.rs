//! Disco pessoal opcional de testes do Genesis. Exclusivo de uma VM x86-64.
//! Cada confirmação publica uma nova geração após persistir os dois setores
//! de conteúdo. Só uma mídia específica de laboratório autoriza a instalação.
//! Seven A permanece somente para leitura. O pequeno diário
//! de ajustes da máquina fica antes da primeira partição da VM marcada.

mod deploy;
mod homes;
pub(crate) use homes::Snapshot;
mod settings;
pub(crate) use settings::read_session;

use crate::compat::{dma_alloc, Device, Dma, IoMem};
use core::{
    hint::spin_loop,
    mem::{offset_of, size_of},
    ptr::{addr_of, addr_of_mut},
    sync::atomic::{fence, Ordering},
};

type Result<T> = core::result::Result<T, &'static str>;
type Sector = [u8; 512];
const CAPACITY: u32 = 16_384;
const MAX: usize = 1024;
const OUTSIDE: &str = "Disco pessoal nao reconhecido";
const IO_ERROR: &str = "Falha no disco pessoal";
const BAD_SLOT: &str = "Nenhuma copia integra no disco pessoal";
const SLOTS: [u64; 2] = [1, 4];

// CRC-32/ISO-HDLC, igual a zlib.crc32. Detecta corrupção acidental.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    extend_crc32(0, data)
}

pub(crate) fn extend_crc32(previous: u32, data: &[u8]) -> u32 {
    let mut state = !previous;
    for &byte in data {
        state ^= u32::from(byte);
        for _ in 0..8 {
            state = if state & 1 == 0 {
                state >> 1
            } else {
                (state >> 1) ^ 0xedb8_8320
            };
        }
    }
    !state
}

fn seal(mut sector: Sector) -> Sector {
    let sum = crc32(&sector[..508]);
    sector[508..].copy_from_slice(&sum.to_le_bytes());
    sector
}

fn marker() -> Sector {
    let mut header = [0; 512];
    header[..16].copy_from_slice(b"SEVEN-GENESIS-V1");
    for (chunk, n) in header[16..32]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([1, 512, CAPACITY, MAX as u32])
    {
        chunk.copy_from_slice(&n.to_le_bytes());
    }
    header[32..48].copy_from_slice(b"ALLOW-SAVE-ONLY!");
    seal(header)
}

struct Record {
    generation: u64,
    size: usize,
    data: [u8; MAX],
}

impl Record {
    fn header(&self) -> Sector {
        self.header_for(b"GENESIS-STATE-V1")
    }

    fn header_for(&self, magic: &[u8; 16]) -> Sector {
        let mut sector = [0; 512];
        sector[..16].copy_from_slice(magic);
        sector[16..24].copy_from_slice(&self.generation.to_le_bytes());
        sector[24..28].copy_from_slice(&(self.size as u32).to_le_bytes());
        sector[28..32].copy_from_slice(&crc32(&self.data).to_le_bytes());
        seal(sector)
    }
}

const BATCH: usize = 64;

// Validar todo o intervalo antes de iniciar a primeira operação, inclusive
// para os discos de teste sem transporte em lotes.
fn batch_range(lba: u64, count: usize) -> Result<core::ops::Range<u64>> {
    if !(1..=BATCH).contains(&count) {
        return Err(IO_ERROR);
    }
    Ok(lba..lba.checked_add(count as u64).ok_or(IO_ERROR)?)
}

trait Media {
    fn read(&mut self, sector: u64) -> Result<Sector>;
    fn write(&mut self, sector: u64, data: Sector) -> Result<()>;
    fn flush(&mut self) -> Result<()>;

    fn read_many(&mut self, lba: u64, out: &mut [Sector]) -> Result<()> {
        for (sector, dst) in batch_range(lba, out.len())?.zip(out) {
            *dst = self.read(sector)?;
        }
        Ok(())
    }

    fn write_many(&mut self, lba: u64, data: &[Sector]) -> Result<()> {
        for (sector, src) in batch_range(lba, data.len())?.zip(data) {
            self.write(sector, *src)?;
        }
        Ok(())
    }
}

const PROFILE: u64 = 1024;
const DISK_SECTORS: u64 = CAPACITY as u64;
const GPT_SECTORS: u64 = 500 * 2048;
const IMAGE_ERROR: &str = "Imagem de instalacao invalida";
pub(crate) const CONFLICT: &str = "Destino contem outros dados";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Layout {
    Personal,
    Destination,
    Installed,
}

impl Layout {
    fn profile(self) -> u64 {
        if self == Self::Personal {
            0
        } else {
            PROFILE
        }
    }
}

fn destination() -> Sector {
    let mut block = marker();
    block[..16].copy_from_slice(b"GENESIS-DEST-V01");
    block[32..48].copy_from_slice(b"ALLOW-VM-INSTALL");
    seal(block)
}

fn installed(mbr: &Sector) -> bool {
    mbr[440..446] == *b"GENS\0\0"
        && mbr[510..] == [0x55, 0xaa]
        && mbr[446] == 0x80
        && mbr[450] == 0xef
        && mbr[454..458] == 2048u32.to_le_bytes()
        && mbr[458..462] == (CAPACITY - 2048).to_le_bytes()
        && mbr[462..510] == [0; 48]
}

fn identify(media: &mut impl Media) -> Result<Layout> {
    let first = media.read(0)?;
    if first == marker() {
        return Ok(Layout::Personal);
    }
    let layout = if first == destination() {
        Layout::Destination
    } else if installed(&first) {
        Layout::Installed
    } else {
        return Err(OUTSIDE);
    };
    if media.read(PROFILE)? != marker() {
        return Err(OUTSIDE);
    }
    Ok(layout)
}

fn require_destination(media: &mut impl Media) -> Result<()> {
    if identify(media)? != Layout::Destination {
        return Err(OUTSIDE);
    }
    Ok(())
}

fn reserved(lba: u64) -> bool {
    (PROFILE..PROFILE + 7).contains(&lba)
}

// O instalador recebe exclusivamente a imagem fornecida pelo kernel. A mídia
// precisa estar sob uso exclusivo da VM. Os perfis de usuário nunca entram
// na comparação nem são extraídos da imagem de instalação.
#[cfg(test)]
fn install_image(media: &mut impl Media, image: &[u8]) -> Result<()> {
    let (sectors, remainder) = image.as_chunks::<512>();
    if !remainder.is_empty() {
        return Err(IMAGE_ERROR);
    }
    install_sectors(media, sectors.iter(), &mut |_| {})
}

fn install_sectors<'a>(
    media: &mut impl Media,
    mut sectors: impl Iterator<Item = &'a Sector> + Clone,
    paint: &mut dyn FnMut(crate::installer::Progress),
) -> Result<()> {
    let mbr = *sectors.next().ok_or(IMAGE_ERROR)?;
    if !installed(&mbr) || sectors.clone().count() != CAPACITY as usize - 1 {
        return Err(IMAGE_ERROR);
    }
    let body = || {
        (1u64..)
            .zip(sectors.clone())
            .filter(|(lba, _)| !reserved(*lba))
    };

    let mut report = |last: &mut Option<u8>, pass, lba| {
        let percent = (lba * 10u64 / u64::from(CAPACITY)) as u8 * 10;
        if *last != Some(percent) {
            *last = Some(percent);
            paint(crate::installer::Progress { pass, percent });
        }
    };
    // Pré-checagem completa sem escrita. Uma tentativa interrompida pode
    // conter setores totalmente copiados. Qualquer outro dado impede avançar.
    require_destination(media)?;
    let mut last = None;
    for (lba, expected) in body().inspect(|(lba, _)| report(&mut last, 1, *lba)) {
        let actual = media.read(lba)?;
        if actual != [0; 512] && actual != *expected {
            return Err(CONFLICT);
        }
    }

    require_destination(media)?;
    let mut last = None;
    for (lba, expected) in body().inspect(|(lba, _)| report(&mut last, 2, *lba)) {
        if *expected == [0; 512] {
            continue;
        }
        let actual = media.read(lba)?;
        if actual == *expected {
            continue;
        }
        if actual != [0; 512] {
            return Err(CONFLICT);
        }
        media.write(lba, *expected)?;
    }
    media.flush()?;

    // O marcador de autorização permanece em LBA 0 até todas as leituras
    // confirmarem a cópia. A publicação do MBR é a última escrita possível.
    let mut last = None;
    for (lba, expected) in body().inspect(|(lba, _)| report(&mut last, 3, *lba)) {
        if media.read(lba)? != *expected {
            return Err(IO_ERROR);
        }
    }
    require_destination(media)?;
    media.write(0, mbr)?;
    media.flush()?;
    if media.read(0)? != mbr || media.read(PROFILE)? != marker() {
        return Err(IO_ERROR);
    }
    Ok(())
}

// Uma falha de leitura interrompe a operação. Somente corrupção comprovada
// permite ignorar uma geração, evitando sobrescrever dados durante erro de E/S.
fn scan(media: &mut impl Media) -> Result<(Layout, Option<Record>)> {
    let layout = identify(media)?;
    let mut latest = None::<Record>;
    let mut blank = true;
    for (i, relative) in SLOTS.into_iter().enumerate() {
        let start = layout.profile() + relative;
        let header = media.read(start)?;
        if header == [0; 512] {
            continue;
        }
        blank = false;
        let generation = u64::from_le_bytes(header[16..24].try_into().unwrap());
        let size = u32::from_le_bytes(header[24..28].try_into().unwrap()) as usize;
        if generation == 0
            || generation % 2 == i as u64
            || size > MAX
            || header[..16] != *b"GENESIS-STATE-V1"
            || seal(header) != header
        {
            continue;
        }
        let mut record = Record {
            generation,
            size,
            data: [0; MAX],
        };
        record.data[..512].copy_from_slice(&media.read(start + 1)?);
        record.data[512..].copy_from_slice(&media.read(start + 2)?);
        if record.data[size..].iter().all(|&v| v == 0)
            && header == record.header()
            && latest.as_ref().is_none_or(|r| generation > r.generation)
        {
            latest = Some(record);
        }
    }
    if !blank && latest.is_none() {
        return Err(BAD_SLOT);
    }
    Ok((layout, latest))
}

fn restore(media: &mut impl Media, dst: &mut [u8]) -> Result<usize> {
    let (_, Some(record)) = scan(media)? else {
        return Ok(0);
    };
    dst.get_mut(..record.size)
        .ok_or("Destino pequeno demais")?
        .copy_from_slice(&record.data[..record.size]);
    Ok(record.size)
}

fn commit(media: &mut impl Media, data: &[u8]) -> Result<()> {
    if data.len() > MAX {
        return Err("Limite de 1024 bytes");
    }
    let (layout, record) = scan(media)?;
    let previous = record.map_or(0, |record| record.generation);
    let generation = previous
        .checked_add(1)
        .ok_or("Limite de geracoes atingido")?;
    let start = layout.profile() + SLOTS[(previous % 2) as usize];
    let mut record = Record {
        generation,
        size: data.len(),
        data: [0; MAX],
    };
    record.data[..data.len()].copy_from_slice(data);
    media.write(start + 1, record.data[..512].try_into().unwrap())?;
    media.write(start + 2, record.data[512..].try_into().unwrap())?;
    media.flush()?;
    media.write(start, record.header())?;
    media.flush()?;
    let saved = scan(media)?.1.ok_or(IO_ERROR)?;
    if saved.generation != generation || saved.data[..saved.size] != *data {
        return Err(IO_ERROR);
    }
    Ok(())
}

pub struct Store {
    pub(crate) location: (u8, u8),
    queue: Queue,
}

impl Store {
    /// Indica a mídia candidata. A GPT completa ainda deve passar pela
    /// validação das duas tabelas em zfs::system antes de abrir o volume.
    pub fn gpt(&self) -> bool {
        self.queue.access == Access::GptReadOnly
    }

    pub fn large_disk(&self) -> bool {
        self.queue.access != Access::Personal
    }

    pub fn installed(&self) -> bool {
        self.queue.access == Access::Personal
            && self.queue.layout == Some(Layout::Installed)
            && !self.queue.stopped
    }

    pub fn target(&self) -> bool {
        !self.gpt() && self.queue.layout == Some(Layout::Destination) && !self.queue.stopped
    }

    pub fn gpt_target(&self) -> bool {
        self.target() && matches!(self.queue.access, Access::GptDestination(_))
    }

    pub fn install(
        &mut self,
        image: crate::install_media::Image<'_>,
        paint: &mut dyn FnMut(crate::installer::Progress),
    ) -> Result<()> {
        if !self.target() {
            return Err(OUTSIDE);
        }
        if self.gpt_target() {
            let gpt = image.gpt().ok_or(IMAGE_ERROR)?;
            if !deploy::marked(&mut self.queue)? {
                return Err(OUTSIDE);
            }
            self.queue.access = Access::GptDestination(Stage::Copy);
            self.queue.installing = true;
            let result = deploy::install(&mut self.queue, gpt, paint);
            self.queue.installing = false;
            if matches!(
                self.queue.access,
                Access::GptDestination(Stage::Published | Stage::Committed)
            ) {
                // Mesmo se falhar o FLUSH final, não reabrir para escrita.
                self.queue.layout = None;
            }
            result?;
            if self.queue.access != Access::GptDestination(Stage::Committed) {
                return Err(IO_ERROR);
            }
            self.queue.access = Access::GptReadOnly;
            return Ok(());
        }
        self.queue.installing = true;
        let result = install_sectors(&mut self.queue, image.sectors(), paint);
        self.queue.installing = false;
        if result.is_ok() {
            self.queue.layout = Some(Layout::Installed);
        }
        result
    }
    pub fn load(&mut self, dst: &mut [u8]) -> Result<usize> {
        if self.large_disk() {
            return Err(OUTSIDE);
        }
        restore(&mut self.queue, dst)
    }
    pub fn save(&mut self, data: &[u8]) -> Result<()> {
        if self.large_disk() {
            return Err(OUTSIDE);
        }
        commit(&mut self.queue, data)
    }
}

impl crate::zfs::Disk for Store {
    fn sectors(&self) -> u64 {
        if self.gpt() {
            GPT_SECTORS
        } else {
            0
        }
    }

    fn read(&mut self, lba: u64, dst: &mut Sector) -> Result<()> {
        if lba >= self.sectors() {
            return Err("Setor fora do disco GPT");
        }
        self.queue.read_many(lba, core::slice::from_mut(dst))
    }
    fn read_run(&mut self, mut lba: u64, dst: &mut [Sector]) -> Result<()> {
        self.check_run(lba, dst.len())?;
        for run in dst.chunks_mut(INLINE) {
            self.queue.read_many(lba, run)?;
            lba += run.len() as u64;
        }
        Ok(())
    }
}

// Transporte PCI moderno de VirtIO Block. Uma fila split, sem interrupções.
const CAP_ERROR: &str = "Capacidade VirtIO Block invalida";
const STATUS: u32 = 20;
const READY: u8 = 1 | 2 | 8 | 4;
const RO: u32 = 1 << 5;
const BLOCK_SIZE: u32 = 1 << 6;
const FLUSH: u32 = 1 << 9;
const READ: u32 = 0;
const WRITE: u32 = 1;
const SYNC: u32 = 4;
const LEN: usize = 4;

fn map(dev: &Device, kind: u8, notify_index: u16, length: u32) -> Result<IoMem> {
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

fn features(low: u32, high: u32) -> Result<u32> {
    if high & 1 == 0 {
        return Err("Requer VirtIO moderno");
    }
    Ok(low & (BLOCK_SIZE | RO | FLUSH))
}

// A capacidade é negociada antes de ler setores. Para a GPT a permissão
// inicial é sempre de leitura, mesmo em dispositivos graváveis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Personal,
    GptReadOnly,
    GptDestination(Stage),
    Settings(settings::Permit),
    Homes(homes::Permit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Copy,
    Flushed,
    Published,
    Committed,
}

fn protective_mbr(mbr: &Sector) -> bool {
    mbr[440..446] == [0; 6]
        && mbr[446..458] == [0, 0, 2, 0, 0xee, 255, 255, 255, 1, 0, 0, 0]
        && mbr[458..462] == ((GPT_SECTORS - 1) as u32).to_le_bytes()
        && mbr[462..510] == [0; 48]
        && mbr[510..] == [0x55, 0xaa]
}

impl Access {
    fn select(sectors: u64, selected: u32) -> Result<Self> {
        match sectors {
            GPT_SECTORS => Ok(Self::GptReadOnly),
            DISK_SECTORS if selected & RO != 0 => Err("Disco pessoal somente leitura"),
            DISK_SECTORS if selected & FLUSH == 0 => Err("Requer VirtIO moderno com FLUSH"),
            DISK_SECTORS => Ok(Self::Personal),
            _ => Err(OUTSIDE),
        }
    }

    fn probe(self, media: &mut impl Media) -> Result<Option<Layout>> {
        if self == Self::Personal {
            return identify(media).map(Some);
        }
        if !protective_mbr(&media.read(0)?) {
            return Err(OUTSIDE);
        }
        Ok(None)
    }

    fn detect(self, selected: u32, media: &mut impl Media) -> Result<(Self, Option<Layout>)> {
        if self == Self::GptReadOnly && selected & (FLUSH | RO) == FLUSH && deploy::marked(media)? {
            return Ok((Self::GptDestination(Stage::Copy), Some(Layout::Destination)));
        }
        Ok((self, self.probe(media)?))
    }

    fn allows(self, kind: u32, sector: u64, layout: Option<Layout>, installing: bool) -> bool {
        if self == Self::GptReadOnly {
            return kind == READ && sector < GPT_SECTORS;
        }
        if let Self::Homes(permit) = self {
            return layout.is_none() && !installing && permit.allows(kind, sector);
        }
        if let Self::Settings(permit) = self {
            return layout.is_none() && !installing && permit.allows(kind, sector);
        }
        if let Self::GptDestination(stage) = self {
            if sector >= GPT_SECTORS {
                return false;
            }
            if kind == READ {
                return true;
            }
            if layout != Some(Layout::Destination) || !installing {
                return false;
            }
            return match kind {
                WRITE if sector == 0 => stage == Stage::Flushed,
                WRITE => sector != PROFILE && matches!(stage, Stage::Copy | Stage::Flushed),
                SYNC => sector == 0 && stage != Stage::Committed,
                _ => false,
            };
        }
        match kind {
            READ => sector < DISK_SECTORS,
            WRITE => write_allowed(layout, installing, sector),
            SYNC => sector == 0 && layout.is_some(),
            _ => false,
        }
    }

    // Só avançar na confirmação da placa. A última gravação é sempre um
    // único MBR, depois de persistir o corpo e antes do FLUSH final.
    fn completed(&mut self, kind: u32, sector: u64) {
        if let Self::Homes(permit) = self {
            permit.completed(kind, sector);
        }
        if let Self::Settings(permit) = self {
            permit.completed(kind, sector);
        }
        if let Self::GptDestination(stage) = self {
            *stage = match (*stage, kind, sector) {
                (Stage::Copy, SYNC, 0) => Stage::Flushed,
                (Stage::Flushed, WRITE, 0) => Stage::Published,
                (Stage::Flushed, WRITE, _) => Stage::Copy,
                (Stage::Published, SYNC, 0) => Stage::Committed,
                _ => *stage,
            };
        }
    }
}

fn negotiate(common: &IoMem) -> Result<u32> {
    common.write8(STATUS, 0);
    for _ in 0..100_000 {
        if common.read8(STATUS) == 0 {
            break;
        }
        spin_loop();
    }
    if common.read8(STATUS) != 0 {
        return Err(IO_ERROR);
    }
    common.write8(STATUS, 1);
    common.write8(STATUS, 3);
    common.write32(0, 0);
    let low = common.read32(4);
    common.write32(0, 1);
    let selected = features(low, common.read32(4))?;
    common.write32(8, 0);
    common.write32(12, selected);
    common.write32(8, 1);
    common.write32(12, 1); // VIRTIO_F_VERSION_1
    common.write8(STATUS, 11);
    if common.read8(STATUS) != 11 {
        return Err(CAP_ERROR);
    }
    Ok(selected)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Descriptor {
    address: u64,
    length: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
struct Completion {
    id: u32,
    length: u32,
}

impl Completion {
    fn valid(self, kind: u32, bytes: u32, status: u8) -> bool {
        let expected = if kind == READ { bytes + 1 } else { 1 };
        self.id == 0 && self.length == expected && status == 0
    }
}

#[repr(C)]
struct Used {
    flags: u16,
    index: u16,
    ring: [Completion; LEN],
    event: u16,
}

#[repr(C)]
struct Header {
    kind: u32,
    reserved: u32,
    sector: u64,
}

// Sete setores e os descritores cabem na mesma página de DMA do leitor.
const INLINE: usize = 7;
const _: () = assert!(size_of::<Ring>() <= 4096);
#[repr(C, align(16))]
struct Ring {
    descriptors: [Descriptor; LEN],
    avail_flags: u16,
    avail_index: u16,
    avail: [u16; LEN],
    event: u16,
    used: Used,
    request: Header,
    payload: [Sector; INLINE],
    status: u8,
}

struct Queue {
    access: Access,
    setup_capable: bool,
    common: IoMem,
    generation: u8,
    notify: IoMem,
    dma: Dma,
    batch: Option<Dma>,
    completed: u16,
    stopped: bool,
    layout: Option<Layout>,
    installing: bool,
}

fn configure(dev: &mut Device, common: &IoMem) -> Result<(IoMem, Dma, u8, Access, u32)> {
    let selected = negotiate(common)?;
    let has_size = selected & BLOCK_SIZE != 0;
    let config = map(dev, 4, 0, if has_size { 24 } else { 8 })?;
    let generation = common.read8(21);
    let sectors = u64::from(config.read32(0)) | (u64::from(config.read32(4)) << 32);
    if (has_size && config.read32(20) != 512) || common.read8(21) != generation {
        return Err(OUTSIDE);
    }
    let access = Access::select(sectors, selected)?;
    if common.read16(18) == 0 {
        return Err(CAP_ERROR);
    }
    common.write16(22, 0);
    if common.read16(28) != 0 || common.read16(24) < LEN as u16 {
        return Err(CAP_ERROR);
    }
    let notify = map(dev, 2, common.read16(30), 2)?;
    let dma = dma_alloc(size_of::<Ring>()).ok_or("Sem memoria para disco pessoal")?;
    // SAFETY: dma_alloc fornece páginas exclusivas, zeradas e alinhadas. A fila
    // ainda não está habilitada. O valor 1 pede que a placa não gere interrupções.
    unsafe {
        let ring = dma.ptr().cast::<Ring>();
        addr_of_mut!((*ring).avail_flags).write_volatile(1);
    }
    common.write16(24, LEN as u16);
    for (reg, offset) in [
        (32, 0),
        (40, offset_of!(Ring, avail_flags)),
        (48, offset_of!(Ring, used)),
    ] {
        let addr = dma.phys() + offset as u64;
        common.write32(reg, addr as u32);
        common.write32(reg + 4, (addr >> 32) as u32);
    }
    fence(Ordering::SeqCst);
    dev.enable_bus_master();
    common.write16(28, 1);
    if common.read16(28) != 1 || common.read16(24) != LEN as u16 {
        return Err(CAP_ERROR);
    }
    common.write8(STATUS, READY);
    if common.read8(STATUS) != READY {
        return Err(IO_ERROR);
    }
    Ok((notify, dma, generation, access, selected))
}

fn fail(common: &IoMem) {
    common.write8(STATUS, common.read8(STATUS) | 128);
}

pub fn init(dev: &mut Device) -> Result<Store> {
    if dev.read32(0) != 0x1042_1af4 || dev.read16(6) & 0x10 == 0 {
        return Err(CAP_ERROR);
    }
    let common = map(dev, 1, 0, 56)?;
    let (notify, dma, generation, access, selected) =
        configure(dev, &common).inspect_err(|_| fail(&common))?;
    let mut queue = Queue {
        access,
        setup_capable: false,
        common,
        generation,
        notify,
        dma,
        batch: None,
        completed: 0,
        stopped: false,
        layout: None,
        installing: false,
    };
    (queue.access, queue.layout) = access
        .detect(selected, &mut queue)
        .inspect_err(|_| fail(&queue.common))?;
    // Um destino recém-instalado só é elegível no próximo boot.
    queue.setup_capable = settings::eligible(queue.access, selected);
    // A GPT instalada também transfere registros de 32 KiB em Seven Dados.
    if matches!(
        queue.access,
        Access::GptDestination(_) | Access::GptReadOnly
    ) {
        queue.batch = Some(
            dma_alloc(BATCH * size_of::<Sector>())
                .ok_or("Sem memoria para instalacao GPT")
                .inspect_err(|_| fail(&queue.common))?,
        );
    }
    Ok(Store {
        queue,
        location: dev.location(),
    })
}

fn descriptors(base: u64, kind: u32, payload: u64, bytes: u32) -> [Descriptor; LEN] {
    const NEXT: u16 = 1;
    const DEVICE_WRITES: u16 = 2;
    [
        Descriptor {
            address: base + offset_of!(Ring, request) as u64,
            length: 16,
            flags: NEXT,
            next: if kind == SYNC { 2 } else { 1 },
        },
        Descriptor {
            address: payload,
            length: bytes,
            flags: if kind == READ {
                NEXT | DEVICE_WRITES
            } else {
                NEXT
            },
            next: 2,
        },
        Descriptor {
            address: base + offset_of!(Ring, status) as u64,
            length: 1,
            flags: DEVICE_WRITES,
            next: 0,
        },
        Descriptor::default(),
    ]
}

fn write_allowed(layout: Option<Layout>, installing: bool, lba: u64) -> bool {
    let Some(layout) = layout else {
        return false;
    };
    if installing {
        return layout == Layout::Destination && lba < DISK_SECTORS && !reserved(lba);
    }
    let base = layout.profile();
    (base + 1..=base + 6).contains(&lba)
}

// Os índices publicados são de 16 bits. LEN divide 65536, portanto a
// posição local continua correta após voltar de 65535 para zero.
fn position(completed: u16) -> (usize, u16) {
    (usize::from(completed) % LEN, completed.wrapping_add(1))
}

enum Transfer<'a> {
    Read(&'a mut [Sector]),
    Write(&'a [Sector]),
    Flush,
}

impl Transfer<'_> {
    fn check(
        &self,
        lba: u64,
        access: Access,
        layout: Option<Layout>,
        installing: bool,
    ) -> Result<(u32, u32)> {
        let (kind, count) = match self {
            Self::Read(dst) => (READ, dst.len()),
            Self::Write(src) => {
                if lba == 0
                    && (src.len() != 1
                        || (matches!(access, Access::GptDestination(_))
                            && !protective_mbr(&src[0])))
                {
                    return Err(IO_ERROR);
                }
                (WRITE, src.len())
            }
            Self::Flush => {
                return access
                    .allows(SYNC, lba, layout, installing)
                    .then_some((SYNC, 0))
                    .ok_or(IO_ERROR)
            }
        };
        if !batch_range(lba, count)?.all(|i| access.allows(kind, i, layout, installing)) {
            return Err(IO_ERROR);
        }
        Ok((kind, (count * size_of::<Sector>()) as u32))
    }
}

impl Queue {
    fn healthy(&self) -> bool {
        !self.stopped
            && self.common.read8(STATUS) == READY
            && self.common.read8(21) == self.generation
    }

    fn submit(&mut self, sector: u64, request: Transfer<'_>) -> Result<()> {
        let (kind, bytes) = request.check(sector, self.access, self.layout, self.installing)?;
        if !self.healthy() {
            return Err(IO_ERROR);
        }
        let (slot, next) = position(self.completed);
        let ring = self.dma.ptr().cast::<Ring>();
        let (phys, payload) = if bytes > (INLINE * size_of::<Sector>()) as u32 {
            let batch = self.batch.as_ref().ok_or(IO_ERROR)?;
            (batch.phys(), batch.ptr().cast::<Sector>())
        } else {
            // SAFETY: a área de dados do anel contém INLINE setores contíguos.
            (self.dma.phys() + offset_of!(Ring, payload) as u64, unsafe {
                addr_of_mut!((*ring).payload).cast::<Sector>()
            })
        };
        let chain = descriptors(self.dma.phys(), kind, phys, bytes);
        // SAFETY: fila DMA exclusiva e coerente no x86-64. Há no máximo uma
        // solicitação em curso. A placa só recebe a cadeia quando publicamos
        // avail_index e o driver nunca reutiliza a memória após erro ou timeout.
        // check limitou a cópia a INLINE setores no anel ou BATCH no bloco contíguo.
        unsafe {
            addr_of_mut!((*ring).request).write_volatile(Header {
                kind,
                reserved: 0,
                sector,
            });
            if let Transfer::Write(data) = &request {
                for (i, block) in data.iter().enumerate() {
                    payload.add(i).write_volatile(*block);
                }
            }
            addr_of_mut!((*ring).status).write_volatile(0xff);
            addr_of_mut!((*ring).descriptors).write_volatile(chain);
            addr_of_mut!((*ring).avail[slot]).write_volatile(0);
            fence(Ordering::Release);
            addr_of_mut!((*ring).avail_index).write_volatile(next);
        }
        fence(Ordering::SeqCst);
        self.notify.write16(0, 0);
        for _ in 0..5_000_000 {
            // SAFETY: índice de posição fixa no anel local e escrito pela placa.
            let index = unsafe { addr_of!((*ring).used.index).read_volatile() };
            if index == self.completed {
                spin_loop();
                continue;
            }
            if index != next {
                return Err(IO_ERROR);
            }
            fence(Ordering::Acquire);
            // SAFETY: a conclusão devolve a posse. A posição depende somente
            // do contador local. O tamanho é validado antes de copiar os
            // setores e nunca é usado como limite fornecido pela placa.
            unsafe {
                let entry = addr_of!((*ring).used.ring[slot]).read_volatile();
                let status = addr_of!((*ring).status).read_volatile();
                if !entry.valid(kind, bytes, status) || !self.healthy() {
                    return Err(IO_ERROR);
                }
                if let Transfer::Read(dst) = request {
                    for (i, block) in dst.iter_mut().enumerate() {
                        *block = payload.add(i).read_volatile();
                    }
                }
            }
            self.access.completed(kind, sector);
            self.completed = next;
            return Ok(());
        }
        Err("Tempo de espera do disco esgotado")
    }

    fn command(&mut self, sector: u64, request: Transfer<'_>) -> Result<()> {
        self.submit(sector, request).inspect_err(|_| {
            self.stopped = true;
            fail(&self.common);
        })
    }
}

impl Media for Queue {
    fn read(&mut self, sector: u64) -> Result<Sector> {
        let mut buf = [0; 512];
        self.read_many(sector, core::slice::from_mut(&mut buf))?;
        Ok(buf)
    }

    fn write(&mut self, sector: u64, data: Sector) -> Result<()> {
        self.write_many(sector, core::slice::from_ref(&data))
    }

    fn read_many(&mut self, sector: u64, out: &mut [Sector]) -> Result<()> {
        self.command(sector, Transfer::Read(out))
    }

    fn write_many(&mut self, sector: u64, data: &[Sector]) -> Result<()> {
        self.command(sector, Transfer::Write(data))
    }

    fn flush(&mut self) -> Result<()> {
        self.command(0, Transfer::Flush)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MemoryDisk {
        sectors: [Sector; 7],
        writes: Vec<u64>, // O setor 0 nunca é escrito. O zero aqui denota FLUSH.
        read_error: Option<u64>,
        stop_at: Option<usize>,
    }

    impl MemoryDisk {
        fn new() -> Self {
            let mut sectors = [[0; 512]; 7];
            sectors[0] = marker();
            Self {
                sectors,
                writes: Vec::new(),
                read_error: None,
                stop_at: None,
            }
        }
        fn step(&mut self, lba: u64) -> Result<()> {
            if self.stop_at == Some(self.writes.len()) {
                return Err(IO_ERROR);
            }
            self.writes.push(lba);
            Ok(())
        }
    }

    impl Media for MemoryDisk {
        fn read(&mut self, sector: u64) -> Result<Sector> {
            if self.read_error == Some(sector) {
                return Err(IO_ERROR);
            }
            Ok(self.sectors[sector as usize])
        }
        fn write(&mut self, sector: u64, data: Sector) -> Result<()> {
            assert!((1..=6).contains(&sector));
            self.step(sector)?;
            self.sectors[sector as usize] = data;
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            self.step(0)
        }
    }

    #[test]
    fn canonical_crc_and_opt_in_marker() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        // zlib.crc32 do cabeçalho produzido por tools/personal_disk.py.
        assert_eq!(&marker()[508..], &0x538f_720eu32.to_le_bytes());
        for index in [0, 16, 20, 24, 28, 32, 47, 48, 507, 511] {
            let mut disk = MemoryDisk::new();
            disk.sectors[0][index] ^= 1;
            assert_eq!(commit(&mut disk, b"nao gravar"), Err(OUTSIDE));
            assert!(disk.writes.is_empty());
        }
    }

    #[test]
    fn requires_modern_writable_flush_and_correct_dma_direction() {
        let personal = |low| Access::select(DISK_SECTORS, features(low, 1).unwrap());
        assert!(personal(FLUSH | RO).is_err());
        assert!(features(FLUSH, 0).is_err());
        assert!(personal(0).is_err());
        assert_eq!(personal(FLUSH), Ok(Access::Personal));
        assert_eq!(features(FLUSH | BLOCK_SIZE | 1, 1), Ok(FLUSH | BLOCK_SIZE));
        assert_eq!(size_of::<Header>(), 16);
        assert_eq!(size_of::<Descriptor>(), 16);
        assert_eq!(size_of::<Completion>(), 8);
        assert_eq!(offset_of!(Ring, used) % 4, 0);
        assert!(size_of::<Ring>() <= 4096);
        for kind in [READ, WRITE, SYNC] {
            let chain = descriptors(0x1000, kind, 0x2000, if kind == SYNC { 0 } else { 512 });
            assert_eq!(chain[0].next, if kind == SYNC { 2 } else { 1 });
            assert_eq!(chain[0].flags, 1);
            assert_eq!(chain[1].flags, if kind == READ { 3 } else { 1 });
            assert_eq!(chain[2].flags, 2);
            assert_eq!(chain[2].length, 1);
        }
    }

    pub(super) fn gpt_mbr() -> Sector {
        let mut mbr = [0u8; 512];
        mbr[446..458].copy_from_slice(&[0, 0, 2, 0, 0xee, 255, 255, 255, 1, 0, 0, 0]);
        mbr[458..462].copy_from_slice(&1_023_999u32.to_le_bytes());
        mbr[510..].copy_from_slice(&[0x55, 0xaa]);
        mbr
    }

    #[test]
    fn gpt_capacity_and_protective_mbr_never_select_a_profile() {
        let mut disk = MemoryDisk::new();
        let access = Access::GptReadOnly;
        assert_eq!(
            Access::Personal.probe(&mut disk),
            Ok(Some(Layout::Personal))
        );
        assert_eq!(access.probe(&mut disk), Err(OUTSIDE));
        disk.sectors[0] = destination();
        assert_eq!(access.probe(&mut disk), Err(OUTSIDE));
        disk.sectors[0] = gpt_mbr();
        assert_eq!(access.probe(&mut disk), Ok(None));
        assert_eq!(Access::Personal.probe(&mut disk), Err(OUTSIDE));
        for i in 440..512 {
            disk.sectors[0][i] ^= 1;
            assert_eq!(access.probe(&mut disk), Err(OUTSIDE));
            disk.sectors[0][i] ^= 1;
        }
        disk.read_error = Some(0);
        assert_eq!(access.probe(&mut disk), Err(IO_ERROR));
        assert!(disk.writes.is_empty());
    }

    #[test]
    fn gpt_queue_only_accepts_bounded_reads_even_with_install_flags() {
        for sectors in [
            0,
            GPT_SECTORS - 1,
            GPT_SECTORS + 1,
            GPT_SECTORS + (1 << 32),
            DISK_SECTORS + (1 << 32),
            u64::MAX,
        ] {
            assert_eq!(Access::select(sectors, FLUSH), Err(OUTSIDE));
        }
        for low in [RO, RO | FLUSH, FLUSH, 0] {
            let selected = features(low, 1).unwrap();
            assert_eq!(selected, low);
            assert_eq!(
                Access::select(GPT_SECTORS, selected),
                Ok(Access::GptReadOnly)
            );
        }
        for layout in [
            None,
            Some(Layout::Destination),
            Some(Layout::Installed),
            Some(Layout::Personal),
        ] {
            for installing in [false, true] {
                for sector in [
                    0,
                    1,
                    PROFILE,
                    PROFILE + 1,
                    DISK_SECTORS - 1,
                    DISK_SECTORS,
                    GPT_SECTORS - 1,
                    GPT_SECTORS,
                    u64::MAX,
                ] {
                    let allows = |op| Access::GptReadOnly.allows(op, sector, layout, installing);
                    assert_eq!(allows(READ), sector < GPT_SECTORS);
                    for op in [WRITE, SYNC, 11, 13, u32::MAX] {
                        assert!(!allows(op));
                    }
                    assert_eq!(
                        Access::Personal.allows(READ, sector, layout, installing),
                        sector < DISK_SECTORS
                    );
                    assert_eq!(
                        Access::Personal.allows(WRITE, sector, layout, installing),
                        write_allowed(layout, installing, sector)
                    );
                }
            }
        }
    }

    #[test]
    fn generations_flush_in_order_and_keep_previous_copy() {
        let mut disk = MemoryDisk::new();
        let mut buf = [0x5a; MAX];
        assert_eq!(restore(&mut disk, &mut buf), Ok(0));
        assert_eq!(commit(&mut disk, b"um"), Ok(()));
        assert_eq!(commit(&mut disk, &[0xab; MAX]), Ok(()));
        assert_eq!(restore(&mut disk, &mut buf), Ok(MAX));
        assert_eq!(buf, [0xab; MAX]);
        assert_eq!(commit(&mut disk, b"tres"), Ok(()));
        assert_eq!(disk.writes, [2, 3, 0, 1, 0, 5, 6, 0, 4, 0, 2, 3, 0, 1, 0]);
        assert_eq!(scan(&mut disk).unwrap().1.unwrap().generation, 3);
        assert_eq!(restore(&mut disk, &mut buf), Ok(4));
        assert_eq!(&buf[..4], b"tres");
        assert_eq!(buf[4], 0xab);
        disk.sectors[2][0] ^= 1;
        assert_eq!(restore(&mut disk, &mut buf), Ok(MAX));
        assert_eq!(buf, [0xab; MAX]);
    }

    #[test]
    fn corrupt_metadata_payload_or_padding_falls_back_to_a() {
        let mut original = MemoryDisk::new();
        commit(&mut original, b"antes").unwrap();
        commit(&mut original, b"depois").unwrap();
        for (sector, byte) in [
            (4, 0),
            (4, 16),
            (4, 24),
            (4, 28),
            (4, 511),
            (5, 1),
            (6, 511),
        ] {
            let mut disk = original.clone();
            disk.sectors[sector][byte] ^= 1;
            let mut buf = [0; 5];
            assert_eq!(restore(&mut disk, &mut buf), Ok(5));
            assert_eq!(&buf, b"antes");
            disk.sectors[1][16] ^= 1;
            assert_eq!(restore(&mut disk, &mut buf), Err(BAD_SLOT));
            assert_eq!(commit(&mut disk, b"erro"), Err(BAD_SLOT));
            assert_eq!(disk.writes, original.writes);
        }
    }

    #[test]
    fn interruption_before_header_does_not_destroy_active_record() {
        let mut base = MemoryDisk::new();
        commit(&mut base, b"A").unwrap();
        commit(&mut base, b"B").unwrap();
        for stage in 0..5 {
            let mut disk = base.clone();
            disk.stop_at = Some(base.writes.len() + stage);
            assert_eq!(commit(&mut disk, b"C"), Err(IO_ERROR));
            assert_eq!(&disk.sectors[4..], &base.sectors[4..]);
            // Após o último FLUSH falhar, não há confirmação de durabilidade.
            if stage < 4 {
                let mut buf = [0; 1];
                assert_eq!(restore(&mut disk, &mut buf), Ok(1));
                assert_eq!(&buf, b"B");
            }
        }
    }

    #[test]
    fn rejects_excess_invalid_lengths_and_media_failures() {
        let mut disk = MemoryDisk::new();
        assert!(commit(&mut disk, &[0; MAX + 1]).is_err());
        assert!(disk.writes.is_empty());
        commit(&mut disk, b"ok").unwrap();
        let mut buf = [7; 1];
        assert!(restore(&mut disk, &mut buf).is_err());
        assert_eq!(buf, [7]);
        for sector in [0, 1, 2, 3, 4] {
            disk.read_error = Some(sector);
            assert_eq!(commit(&mut disk, b"novo"), Err(IO_ERROR));
        }
        disk.read_error = None;
        disk.sectors[1][24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        disk.sectors[1] = seal(disk.sectors[1]);
        assert_eq!(commit(&mut disk, b"novo"), Err(BAD_SLOT));
        assert_eq!(disk.writes, [2, 3, 0, 1, 0]);
    }

    struct VmDisk {
        sectors: Vec<Sector>,
        operations: Vec<Option<u64>>,
        stop_at: Option<usize>,
        lose_write: Option<u64>,
        read_error: Option<u64>,
    }

    impl VmDisk {
        fn new() -> Self {
            let mut sectors = vec![[0; 512]; CAPACITY as usize];
            sectors[0] = destination();
            sectors[PROFILE as usize] = marker();
            Self {
                sectors,
                operations: Vec::new(),
                stop_at: None,
                lose_write: None,
                read_error: None,
            }
        }
        fn log(&mut self, lba: Option<u64>) -> Result<()> {
            if self.stop_at == Some(self.operations.len()) {
                return Err(IO_ERROR);
            }
            self.operations.push(lba);
            Ok(())
        }
    }

    impl Media for VmDisk {
        fn read(&mut self, sector: u64) -> Result<Sector> {
            if self.read_error == Some(sector) {
                return Err(IO_ERROR);
            }
            Ok(self.sectors[sector as usize])
        }
        fn write(&mut self, sector: u64, data: Sector) -> Result<()> {
            self.log(Some(sector))?;
            if self.lose_write != Some(sector) {
                self.sectors[sector as usize] = data;
            }
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            self.log(None)
        }
    }

    #[test]
    fn gpt_target_needs_both_marks_writable_flush_and_exact_size() {
        let mut disk = VmDisk::new();
        let detect = |disk: &mut VmDisk, sectors, low| {
            let selected = features(low, 1)?;
            Access::select(sectors, selected)?.detect(selected, disk)
        };
        for i in [0, PROFILE] {
            disk.sectors[i as usize] = deploy::marker(i);
        }
        assert_eq!(
            detect(&mut disk, GPT_SECTORS, FLUSH),
            Ok((
                Access::GptDestination(Stage::Copy),
                Some(Layout::Destination)
            ))
        );
        for flags in [0, RO, FLUSH | RO] {
            assert_eq!(detect(&mut disk, GPT_SECTORS, flags), Err(OUTSIDE));
        }
        for size in [DISK_SECTORS, GPT_SECTORS - 1, GPT_SECTORS + 1] {
            assert_eq!(detect(&mut disk, size, FLUSH), Err(OUTSIDE));
        }
        for i in [0, PROFILE] {
            disk.read_error = Some(i);
            assert_eq!(detect(&mut disk, GPT_SECTORS, FLUSH), Err(IO_ERROR));
            disk.read_error = None;
            disk.sectors[i as usize][511] ^= 1;
            assert_eq!(detect(&mut disk, GPT_SECTORS, FLUSH), Err(OUTSIDE));
            disk.sectors[i as usize][511] ^= 1;
        }
        disk.sectors[0] = gpt_mbr();
        for flags in [0, RO, FLUSH, FLUSH | RO] {
            assert_eq!(
                detect(&mut disk, GPT_SECTORS, flags),
                Ok((Access::GptReadOnly, None))
            );
        }
        assert!(disk.operations.is_empty());
    }

    #[test]
    fn batch_defaults_preserve_order_and_reject_overflow_before_first_write() {
        let mut disk = VmDisk::new();
        let data: Vec<Sector> = (0..64).map(|i| [i; 512]).collect();
        let mut read = vec![[0u8; 512]; 64];
        disk.write_many(2048, &data).unwrap();
        disk.read_many(2048, &mut read).unwrap();
        assert_eq!(read, data);
        assert_eq!(disk.operations, (2048..2112).map(Some).collect::<Vec<_>>());
        disk.operations.clear();
        let mut extra = vec![[0u8; 512]; 65];
        assert_eq!(disk.write_many(2048, &[]), Err(IO_ERROR));
        assert_eq!(disk.write_many(2048, &extra), Err(IO_ERROR));
        assert_eq!(disk.write_many(u64::MAX - 10, &data), Err(IO_ERROR));
        assert_eq!(disk.read_many(2048, &mut extra), Err(IO_ERROR));
        assert_eq!(disk.read_many(u64::MAX, &mut read), Err(IO_ERROR));
        assert!(disk.operations.is_empty());
        disk.stop_at = Some(2);
        assert_eq!(disk.write_many(8, &data), Err(IO_ERROR));
        assert_eq!(disk.operations, [Some(8), Some(9)]);
    }

    #[test]
    fn gpt_batches_check_every_sector_before_dma_and_exact_completion() {
        let access = Access::GptDestination(Stage::Copy);
        let layout = Some(Layout::Destination);
        let blocks = vec![[0u8; 512]; 65];
        let write = Transfer::Write(&blocks[..64]);
        let mut out = vec![[0u8; 512]; 64];
        let read = Transfer::Read(&mut out);
        for (req, kind) in [(&read, READ), (&write, WRITE)] {
            let (_, bytes) = req.check(GPT_SECTORS - 64, access, layout, true).unwrap();
            assert_eq!(bytes, 32768);
            for sector in [GPT_SECTORS - 63, GPT_SECTORS, u64::MAX - 3] {
                assert_eq!(req.check(sector, access, layout, true), Err(IO_ERROR));
            }
            let chain = descriptors(0x1000, kind, 0x4000, bytes);
            assert_eq!((chain[1].address, chain[1].length), (0x4000, 32768));
            assert_eq!(chain[1].flags, if kind == READ { 3 } else { 1 });
            let expected = if kind == READ { 32769 } else { 1 };
            let valid = |id, length, status| Completion { id, length }.valid(kind, bytes, status);
            assert!(valid(0, expected, 0));
            assert!(!valid(1, expected, 0));
            assert!(!valid(0, expected, 0xff));
            assert!(!valid(0, expected - 1, 0));
            assert!(!valid(0, expected + 1, 0));
        }
        assert!(Transfer::Write(&blocks)
            .check(1, access, layout, true)
            .is_err());
        assert!(Transfer::Write(&[]).check(1, access, layout, true).is_err());
        assert!(write.check(PROFILE - 64, access, layout, true).is_ok());
        assert!(write.check(PROFILE + 1, access, layout, true).is_ok());
        for first in PROFILE - 63..=PROFILE {
            assert!(write.check(first, access, layout, true).is_err());
            assert!(read.check(first, access, layout, true).is_ok());
        }
        assert!(write.check(1, Access::GptReadOnly, layout, true).is_err());
        assert!(write.check(1, access, layout, false).is_err());
        assert!(write.check(1, access, None, true).is_err());
        assert!(write
            .check(1, access, Some(Layout::Installed), true)
            .is_err());
    }

    #[test]
    fn gpt_single_protective_mbr_requires_flush_and_closes_writes() {
        let mut access = Access::GptDestination(Stage::Copy);
        let layout = Some(Layout::Destination);
        let try_mbr = |access| Transfer::Write(&[gpt_mbr()]).check(0, access, layout, true);
        assert!(try_mbr(access).is_err());
        assert!(Transfer::Flush.check(0, access, layout, false).is_err());
        assert!(Transfer::Flush.check(1, access, layout, true).is_err());
        assert_eq!(
            Transfer::Flush.check(0, access, layout, true),
            Ok((SYNC, 0))
        );
        access.completed(SYNC, 0);
        assert!(Transfer::Write(&[marker()])
            .check(0, access, layout, true)
            .is_err());
        assert!(Transfer::Write(&[gpt_mbr(), marker()])
            .check(0, access, layout, true)
            .is_err());
        assert_eq!(try_mbr(access), Ok((WRITE, 512)));
        access.completed(WRITE, 50);
        assert!(try_mbr(access).is_err());
        access.completed(SYNC, 0);
        access.completed(READ, PROFILE);
        assert!(try_mbr(access).is_ok());
        access.completed(WRITE, 0);
        assert!(Transfer::Flush.check(0, access, layout, true).is_ok());
        for stage in [Stage::Published, Stage::Committed] {
            assert_eq!(access, Access::GptDestination(stage));
            assert!(try_mbr(access).is_err());
            assert!(Transfer::Write(&[marker()])
                .check(1, access, layout, true)
                .is_err());
            assert!(access.allows(READ, 0, layout, true));
            access.completed(SYNC, 0);
        }
    }

    fn example_image() -> Vec<Sector> {
        let mut image = vec![[0; 512]; CAPACITY as usize];
        let mbr = &mut image[0];
        mbr[440..444].copy_from_slice(b"GENS");
        mbr[446] = 0x80;
        mbr[450] = 0xef;
        mbr[454..458].copy_from_slice(&2048u32.to_le_bytes());
        mbr[458..462].copy_from_slice(&14336u32.to_le_bytes());
        mbr[510..].copy_from_slice(&[0x55, 0xaa]);
        for lba in [1, 2, 1031, 2048, 16383] {
            image[lba].fill(0xa5);
        }
        image[1024..1031].fill([0xdd; 512]); // Nunca deve ser copiado.
        image
    }

    #[test]
    fn installation_preserves_shifted_profile_and_publishes_mbr_last() {
        let mut disk = VmDisk::new();
        let image = example_image();
        assert_eq!(identify(&mut disk), Ok(Layout::Destination));
        commit(&mut disk, b"meus dados").unwrap();
        let before = disk.sectors[1024..1031].to_vec();
        disk.operations.clear();
        install_image(&mut disk, image.as_flattened()).unwrap();
        assert_eq!(
            disk.operations,
            [
                Some(1),
                Some(2),
                Some(1031),
                Some(2048),
                Some(16383),
                None,
                Some(0),
                None
            ]
        );
        assert_eq!(disk.sectors[..1024], image[..1024]);
        assert_eq!(disk.sectors[1024..1031], before);
        assert_eq!(disk.sectors[1031..], image[1031..]);
        assert_eq!(identify(&mut disk), Ok(Layout::Installed));
        let mut result = [0; 10];
        assert_eq!(restore(&mut disk, &mut result), Ok(result.len()));
        assert_eq!(&result, b"meus dados");
        disk.operations.clear();
        assert_eq!(install_image(&mut disk, image.as_flattened()), Err(OUTSIDE));
        assert!(disk.operations.is_empty());
        commit(&mut disk, b"alterado").unwrap();
        assert_eq!(
            disk.operations,
            [Some(1029), Some(1030), None, Some(1028), None]
        );
    }

    #[test]
    fn installation_requires_both_exact_markers_full_preflight_and_valid_image() {
        let mut disk = VmDisk::new();
        let mut image = example_image();
        for off in [440, 444, 446, 450, 454, 458, 462, 509, 510, 511] {
            image[0][off] ^= 1;
            assert_eq!(
                install_image(&mut disk, image.as_flattened()),
                Err(IMAGE_ERROR)
            );
            image[0][off] ^= 1;
        }
        let source = image.as_flattened();
        for n in [0, 511, 512, source.len() - 1] {
            assert_eq!(install_image(&mut disk, &source[..n]), Err(IMAGE_ERROR));
        }
        for foreign in [marker(), [0; 512], image[0]] {
            disk.sectors[0] = foreign;
            assert_eq!(install_image(&mut disk, source), Err(OUTSIDE));
        }
        disk.sectors[0] = destination();
        disk.sectors[1024][40] ^= 1;
        assert_eq!(install_image(&mut disk, source), Err(OUTSIDE));
        disk.sectors[1024] = marker();
        disk.read_error = Some(16383);
        assert_eq!(install_image(&mut disk, source), Err(IO_ERROR));
        disk.read_error = None;
        for lba in [3, 1023, 1031, 16383] {
            disk.sectors[lba][511] = 1;
            assert_eq!(install_image(&mut disk, source), Err(CONFLICT));
            disk.sectors[lba][511] = 0;
        }
        assert!(disk.operations.is_empty());
    }

    #[test]
    fn interrupted_copy_resumes_and_skips_identical_sectors() {
        let mut disk = VmDisk::new();
        let image = example_image();
        disk.stop_at = Some(2);
        assert_eq!(
            install_image(&mut disk, image.as_flattened()),
            Err(IO_ERROR)
        );
        assert_eq!(disk.operations, [Some(1), Some(2)]);
        assert_eq!(disk.sectors[0], destination());
        disk.operations.clear();
        disk.stop_at = None;
        install_image(&mut disk, image.as_flattened()).unwrap();
        assert_eq!(
            disk.operations,
            [Some(1031), Some(2048), Some(16383), None, Some(0), None]
        );
    }

    #[test]
    fn a_lost_write_is_detected_before_or_after_publication() {
        let mut disk = VmDisk::new();
        let image = example_image();
        disk.lose_write = Some(2048);
        assert_eq!(
            install_image(&mut disk, image.as_flattened()),
            Err(IO_ERROR)
        );
        assert!(!disk.operations.contains(&Some(0)));
        assert_eq!(disk.sectors[0], destination());
        disk.lose_write = Some(0);
        assert_eq!(
            install_image(&mut disk, image.as_flattened()),
            Err(IO_ERROR)
        );
        assert_eq!(disk.sectors[0], destination());
        disk.lose_write = None;
        disk.operations.clear();
        install_image(&mut disk, image.as_flattened()).unwrap();
        assert_eq!(disk.operations, [None, Some(0), None]);
    }

    #[test]
    fn queue_wraps_and_enforces_disjoint_write_ranges() {
        let mut completed = 0;
        for n in 0..132_000usize {
            let (slot, next) = position(completed);
            assert_eq!(slot, n % LEN);
            assert_eq!(next, (n + 1) as u16);
            completed = next;
        }
        for lba in 0..=DISK_SECTORS {
            assert!(!write_allowed(None, true, lba));
            assert!(!write_allowed(Some(Layout::Personal), true, lba));
            assert!(!write_allowed(Some(Layout::Installed), true, lba));
            assert_eq!(
                write_allowed(Some(Layout::Personal), false, lba),
                (1..=6).contains(&lba)
            );
            for layout in [Layout::Destination, Layout::Installed] {
                assert_eq!(
                    write_allowed(Some(layout), false, lba),
                    (1025..=1030).contains(&lba)
                );
            }
            assert_eq!(
                write_allowed(Some(Layout::Destination), true, lba),
                lba < DISK_SECTORS && !(1024..=1030).contains(&lba)
            );
        }
    }
}
