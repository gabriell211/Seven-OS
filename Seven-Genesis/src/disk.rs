//! Disco opcional de laboratório no IDE primário do i440FX. Somente comandos
//! ATA IDENTIFY DEVICE e READ SECTORS LBA28. O QEMU protege a imagem com snapshot.
use crate::zfs::Disk;
use crate::{
    apps::Board,
    fat, memory,
    serial::{in32, in8, out32, out8},
};
use alloc::{boxed::Box, vec::Vec};
use core::cell::RefCell;
const IO: u16 = 0x1f0;

fn status() -> u8 {
    unsafe { in8(IO + 7) }
}
fn delay() {
    for _ in 0..4 {
        unsafe {
            in8(0x3f6);
        }
    }
}
fn wait(drq: bool) -> bool {
    delay();
    for _ in 0..100000 {
        let s = status();
        if s == 0xff || s == 0 {
            return false;
        }
        if s & 0x80 == 0 {
            if s & 0x21 != 0 {
                return false;
            }
            if ((s & 8) != 0) == drq {
                return true;
            }
        }
        core::hint::spin_loop()
    }
    false
}
fn pio(lba: Option<u32>, buf: &mut [u8; 512]) -> bool {
    let index = lba.unwrap_or(0);
    if index >= 1 << 28 {
        return false;
    }
    // Ausência de outro usuário do controlador. A CPU do boot faz polling.
    unsafe {
        out8(
            IO + 6,
            if lba.is_some() {
                0xe0 | (index >> 24) as u8
            } else {
                0xa0
            },
        );
        if !wait(false) {
            return false;
        }
        out8(IO + 2, u8::from(lba.is_some()));
        out8(IO + 3, index as u8);
        out8(IO + 4, (index >> 8) as u8);
        out8(IO + 5, (index >> 16) as u8);
        out8(IO + 7, if lba.is_some() { 0x20 } else { 0xec });
        if !wait(true) {
            return false;
        }
        for pair in buf.as_chunks_mut::<2>().0 {
            let value: u16;
            core::arch::asm!("in ax, dx",in("dx") IO,out("ax")value,options(nomem,nostack,preserves_flags));
            pair.copy_from_slice(&value.to_le_bytes());
        }
    }
    wait(false)
}
fn primary() -> Option<u32> {
    // QEMU pc, PIIX3 IDE 00:01.1. Não acessamos portas ATA no chipset Q35.
    let pci = unsafe {
        out32(0xcf8, 0x80000900);
        in32(0xcfc)
    };
    if pci != 0x70108086 {
        return None;
    }
    let mut data = [0u8; 512];
    if !pio(None, &mut data) || data[99] & 2 == 0 {
        return None;
    }
    // ATA word 106 bit 12 indica setor lógico maior que 256 palavras.
    if data[213] & 0xd0 == 0x50 {
        return None;
    }
    let count = u32::from_le_bytes(data[120..124].try_into().ok()?).min(1 << 28);
    (count > 0).then_some(count)
}

fn reserve(bytes: usize) -> Result<&'static mut [u8], &'static str> {
    // A sondagem PCI e o espaço dos processos ainda serão preparados.
    // Deixar 16 MiB disponíveis mesmo quando o volume enche o catálogo.
    if memory::available_kib() < (16 * 1024 + bytes.div_ceil(4096) * 4) as u64 {
        return Err("Memoria insuficiente para o arquivo");
    }
    let buffer = memory::dma_alloc(bytes).ok_or("Sem memoria para o arquivo")?;
    // O alocador linear concede estas páginas uma única vez e não as recicla.
    Ok(unsafe { core::slice::from_raw_parts_mut(buffer.ptr(), bytes) })
}

struct Ide(u64);
impl crate::zfs::Disk for Ide {
    fn sectors(&self) -> u64 {
        self.0
    }
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> crate::zfs::Result<()> {
        if lba >= self.0 || !pio(Some(lba as u32), dst) {
            return Err("Falha de leitura IDE");
        }
        Ok(())
    }
}

struct Slice {
    origin: Box<dyn Disk>,
    base: u64,
    count: u64,
    reads: u64,
}
impl Disk for Slice {
    fn sectors(&self) -> u64 {
        self.count
    }
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> crate::zfs::Result<()> {
        if lba >= self.count {
            return Err("Setor fora da partição");
        }
        self.reads = self.reads.saturating_add(1);
        self.origin
            .read(self.base.checked_add(lba).ok_or("Setor inválido")?, dst)
    }
    fn read_run(&mut self, lba: u64, dst: &mut [[u8; 512]]) -> crate::zfs::Result<()> {
        self.check_run(lba, dst.len())?;
        let start = self.base.checked_add(lba).ok_or("Setor inválido")?;
        self.origin.read_run(start, dst)?;
        self.reads = self.reads.saturating_add(dst.len() as u64);
        Ok(())
    }
}

pub struct Library {
    disk: RefCell<Slice>,
    pub files: Vec<crate::zfs::Entry>,
}
impl Library {
    pub fn load(&self, kind: usize, page: usize) -> crate::zfs::Result<Vec<u8>> {
        let file = self
            .files
            .iter()
            .filter(|e| e.idx == kind)
            .nth(page)
            .ok_or("Arquivo ausente")?;
        let mut disk = self.disk.try_borrow_mut().map_err(|_| "Disco ocupado")?;
        let start = disk.reads;
        let data = file.load(&mut *disk)?;
        crate::log!(
            "ZFS abertura={} bytes={} setores={}",
            file.name,
            data.len(),
            disk.reads - start
        );
        Ok(data)
    }
}

fn system(
    board: &mut Board<'static>,
    mut disk: impl Disk + 'static,
) -> crate::zfs::Result<(Source, bool)> {
    let (base, length, degraded, id) = crate::zfs::system(&mut disk)?;
    crate::log!("GPT Seven A inicio={base} setores={length} degradada={degraded}");
    let count = disk.sectors();
    if base > count || length > count - base {
        return Err("Partição excede o disco");
    }
    let mut part = Slice {
        origin: Box::new(disk),
        base,
        count: length,
        reads: 0,
    };
    let volume = crate::zfs::Volume::open(&mut part)?;
    crate::log!("ZFS txg={} etiquetas={}", volume.txg, volume.labels);
    let intact = !degraded && volume.labels == 4;
    let files = volume.index(&mut part)?;
    drop(volume);
    crate::log!(
        "ZFS Seven/Aplicativos total={} setores={} bytes_residentes_apps=0",
        files.len(),
        part.reads
    );
    board.library(Library {
        disk: RefCell::new(part),
        files,
    })?;
    Ok((Source::Seven(id), intact))
}

pub fn gpt(board: &mut Board<'static>, disk: impl Disk + 'static) -> (Source, bool) {
    system(board, disk).unwrap_or_else(|e| {
        crate::log!("GPT/ZFS REJEITADO {e}");
        (Source::External, false)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Absent,
    External,
    Seven(crate::boot::Installed),
}

/// Somente após o boot pela GPT Seven no IDE primário já identificado.
/// Uma falha ao localizar novamente o disco não é uma sessão sem perfil.
pub(crate) fn read_session(
    buf: &mut [u8; crate::personal::PREFS_SIZE],
) -> Result<Option<usize>, &'static str> {
    let count = primary().ok_or("Disco de inicialização IDE indisponível")?;
    crate::store::read_session(&mut Ide(count.into()), buf)
}

pub fn load(board: &mut Board<'static>) -> Source {
    let Some(count) = primary() else {
        return Source::Absent;
    };
    crate::log!("DISCO IDE setores={count}");
    let mut buf = [0; 512];
    if !pio(Some(0), &mut buf) {
        return Source::External;
    }
    if buf[450] == 0xee || (count > 1 && pio(Some(1), &mut buf) && &buf[..8] == b"EFI PART") {
        return gpt(board, Ide(count.into())).0;
    }
    if !cfg!(feature = "laboratorio") {
        return Source::External;
    }
    use crate::apps::PAGES;
    let mut names = [(fat::Entry::default(), 0usize); 3 * PAGES];
    let mut seen = [0usize; 3];
    let mut n = 0;
    let mut read = |lba, buf: &mut [u8; 512]| lba < count && pio(Some(lba), buf);
    let mut volume = match fat::list(&mut read, |entry| {
        let idx = match &entry.name[8..] {
            b"ELF" | b"   " => 0,
            b"EXE" => 1,
            b"APK" => 2,
            _ => return,
        };
        if seen[idx] < PAGES && !names[..n].iter().any(|(old, _)| old.name == entry.name) {
            names[n] = (entry, idx);
            seen[idx] += 1;
            n += 1;
        }
    }) {
        Ok(vol) => vol,
        Err(reason) => {
            crate::log!("FAT16 REJEITADO {reason}");
            return Source::External;
        }
    };
    for &(file, idx) in &names[..n] {
        let entry = &file.name;
        let base = core::str::from_utf8(&entry[..8]).unwrap_or("").trim_end();
        let suffix = core::str::from_utf8(&entry[8..]).unwrap_or("").trim_end();
        let dot = if suffix.is_empty() { "" } else { "." };
        let name = crate::console::Line::format(format_args!("{base}{dot}{suffix}"));
        match volume.read_file(&mut read, file, reserve) {
            Ok(bytes) => {
                crate::log!("FAT16 {idx} bytes={}", bytes.len());
                board.file(idx, name.text(), bytes);
            }
            Err(e) => crate::log!("FAT16 {idx} REJEITADO {e}"),
        }
    }
    Source::External
}
