//! A memória de cada programa fica em páginas reservadas, nunca em páginas
//! do módulo de boot ou do catálogo FAT. Apenas a metade superior é comum.
use crate::image::{Abi, Api, Plan, MAX_PAGES, PAGE};

const SZ: usize = PAGE as usize;
const TABLES: usize = 64;
pub(crate) const STACK_PAGES: usize = 64;
const STACK_END: u64 = 0x6_0000_0000;
const STUBS: u64 = 0x5_0000_0000;
pub const HEAP_START: u64 = 0x5_1000_0000;
pub const HEAP_BYTES: usize = 65536;
const BRK_START: u64 = 0x5_2000_0000;
const BRK_BYTES: usize = 512 * 1024;
const ANON_START: u64 = 0x5_4000_0000;
const ANON_BYTES: usize = 1024 * 1024;
const LENGTH: usize = SZ * (TABLES + MAX_PAGES + STACK_PAGES + 1) + ANON_BYTES + BRK_BYTES;
const _: () = assert!(HEAP_BYTES <= ANON_BYTES);
const NX: u64 = 1 << 63;
const MASK: u64 = 0x000f_ffff_ffff_f000;
pub const WIN_BASE: u64 = 0x7100;
type Check<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Default)]
struct Extent {
    start: u64,
    end: u64,
    index: usize,
    writable: bool,
}
pub struct Space {
    #[cfg(not(test))]
    memory: crate::memory::Dma,
    #[cfg(test)]
    memory: Box<[u64]>,
    maps: [Extent; 48],
    sealed: Option<(u64, u64)>,
    pending: Option<(u64, u64)>,
    anon: u64,
    brk: u64,
    guard: bool,
    frames: usize,
    tables: usize,
    used: usize,
}
impl Space {
    pub fn create() -> Check<Self> {
        Ok(Self {
            #[cfg(not(test))]
            memory: crate::memory::dma_alloc(LENGTH).ok_or("Sem memoria para o processo")?,
            #[cfg(test)]
            memory: vec![0; LENGTH / 8].into_boxed_slice(),
            maps: [Extent::default(); 48],
            sealed: None,
            pending: None,
            anon: ANON_START,
            brk: BRK_START,
            guard: false,
            used: 0,
            frames: 0,
            tables: 1,
        })
    }
    pub fn root(&self) -> u64 {
        #[cfg(not(test))]
        {
            self.memory.phys()
        }
        #[cfg(test)]
        {
            0x100000
        }
    }
    fn ptr(&self) -> *const u8 {
        #[cfg(not(test))]
        {
            self.memory.ptr()
        }
        #[cfg(test)]
        {
            self.memory.as_ptr().cast()
        }
    }
    fn mutable(&mut self) -> &mut [u8] {
        #[cfg(not(test))]
        let p = self.memory.ptr();
        #[cfg(test)]
        let p = self.memory.as_mut_ptr().cast();
        // Bloco exclusivo, sem acesso simultâneo do programa ou de DMA.
        unsafe { core::slice::from_raw_parts_mut(p, LENGTH) }
    }
    pub fn clear(&mut self) {
        let end = (TABLES + self.frames) * SZ;
        self.mutable()[..end].fill(0);
        self.frames = 0;
        self.used = 0;
        self.tables = 1;
        self.anon = ANON_START;
        self.brk = BRK_START;
        self.guard = false;
        self.sealed = None;
        self.pending = None;
    }
    fn table(&mut self, index: usize) -> &mut [u64; 512] {
        assert!(index < TABLES);
        // O alocador devolve páginas alinhadas. Somente tabelas criadas aqui.
        unsafe { &mut *self.mutable().as_mut_ptr().add(index * SZ).cast() }
    }
    fn page(&mut self, va: u64, location: usize, write: bool, execute: bool) -> Check<()> {
        if va >= 1 << 39
            || !va.is_multiple_of(PAGE)
            || write && execute
            || !(SZ * TABLES..LENGTH).contains(&location)
            || !location.is_multiple_of(SZ)
        {
            return Err("Pagina invalida");
        }
        let base = self.root();
        let mut table = 0;
        for shift in [30, 21, 12] {
            let slot = ((va >> (shift + 9)) & 511) as usize;
            let old = self.table(table)[slot];
            table = if old == 0 {
                let index = self.tables;
                if index == TABLES {
                    return Err("Limite de tabelas");
                }
                self.tables += 1;
                self.table(table)[slot] = (base + index as u64 * PAGE) | 7;
                index
            } else {
                let num = (old & MASK).checked_sub(base).ok_or("Tabela invalida")? / PAGE;
                if num == 0 || num >= self.tables as u64 || old & 0x87 != 7 {
                    return Err("Raiz invalida");
                }
                num as usize
            };
        }
        let slot = &mut self.table(table)[((va >> 12) & 511) as usize];
        if *slot != 0 {
            return Err("Colisao de paginas");
        }
        *slot =
            (base + location as u64) | 5 | (u64::from(write) << 1) | if execute { 0 } else { NX };
        Ok(())
    }
    fn map(&mut self, start: u64, end: u64, write: bool, execute: bool) -> Check<usize> {
        let low = start & !(PAGE - 1);
        let high = end.checked_next_multiple_of(PAGE).ok_or("Fim invalido")?;
        if end <= start
            || self.used >= self.maps.len()
            || (high - low) / PAGE > (LENGTH / SZ - TABLES - self.frames) as u64
        {
            return Err("Limite do espaco de usuario");
        }
        let index = (TABLES + self.frames) * SZ + (start - low) as usize;
        for va in (low..high).step_by(SZ) {
            self.page(va, (TABLES + self.frames) * SZ, write, execute)?;
            self.frames += 1;
        }
        self.maps[self.used] = Extent {
            start,
            end,
            index,
            writable: write,
        };
        self.used += 1;
        Ok(index)
    }
    fn span(&self, address: u64, size: usize, write: bool) -> Check<core::ops::Range<usize>> {
        if write
            && self
                .sealed
                .is_some_and(|(lo, hi)| address < hi && address.saturating_add(size as u64) > lo)
        {
            return Err("Escrita em memória protegida");
        }
        if self.guard
            && address < BRK_START + PAGE
            && address.saturating_add(size as u64) > BRK_START
        {
            return Err("Página de guarda");
        }
        for m in &self.maps[..self.used] {
            if address >= m.start
                && address < m.end
                && size as u64 <= m.end - address
                && (!write || m.writable)
            {
                let start = m.index + (address - m.start) as usize;
                return Ok(start..start + size);
            }
        }
        Err("Endereco fora do processo")
    }
    pub fn read(&self, address: u64, size: usize) -> Check<&[u8]> {
        let r = self.span(address, size, false)?;
        // Não há conversão de endereços fornecidos pelo programa em ponteiros.
        Ok(unsafe { core::slice::from_raw_parts(self.ptr().add(r.start), r.len()) })
    }
    pub fn store(&mut self, address: u64, data: &[u8]) -> Check<()> {
        let span = self.span(address, data.len(), true)?;
        self.mutable()[span].copy_from_slice(data);
        Ok(())
    }
    fn word(&mut self, address: u64, word: u64) -> Check<()> {
        self.store(address, &word.to_le_bytes())
    }
    // Só a raiz particular é editada, com CR3 do núcleo ativo. A próxima
    // entrada em CPL 3 troca CR3 sem PCID, invalidando os TLBs privados.
    fn leaf(&mut self, va: u64) -> Check<&mut u64> {
        let base = self.root();
        let mut table = 0;
        for shift in [39, 30, 21] {
            let e = self.table(table)[((va >> shift) & 511) as usize];
            let n = (e & MASK).checked_sub(base).ok_or("Tabela ausente")? / PAGE;
            if n == 0 || n >= self.tables as u64 || e & 0x87 != 7 {
                return Err("Tabela ausente");
            }
            table = n as usize;
        }
        let slot = &mut self.table(table)[((va >> 12) & 511) as usize];
        if *slot & 5 != 5 {
            return Err("Página ausente");
        }
        Ok(slot)
    }
    pub fn protect(&mut self, start: u64, len: u64) -> Check<()> {
        let end = start.checked_add(len).ok_or("Faixa inválida")?;
        if self.sealed == Some((start, end)) {
            return Ok(());
        }
        if start >= end
            || !start.is_multiple_of(PAGE)
            || !end.is_multiple_of(PAGE)
            || self.pending != Some((start, end))
            || self.sealed.is_some()
            || !self.maps[..self.used]
                .iter()
                .any(|e| e.writable && start >= e.start & !(PAGE - 1) && end <= e.end)
        {
            return Err("Fora da proteção RELRO");
        }
        for addr in (start..end).step_by(SZ) {
            if *self.leaf(addr)? & (NX | 2) != NX | 2 {
                return Err("Permissão RELRO");
            }
        }
        for addr in (start..end).step_by(SZ) {
            *self.leaf(addr)? &= !2;
        }
        self.sealed = Some((start, end));
        self.pending = None;
        Ok(())
    }
    pub fn seal_relocated(&mut self) -> Check<()> {
        if let Some((lo, hi)) = self.pending {
            self.protect(lo, hi.checked_sub(lo).ok_or("RELRO inválido")?)?;
        }
        Ok(())
    }
    // A reserva de brk não é compartilhada com mmap. Cada processo recebe
    // sua própria área, com limite fixo e sem acesso às páginas não pedidas.
    pub fn program_break(&mut self, requested: u64) -> Check<u64> {
        if !(BRK_START..=BRK_START + BRK_BYTES as u64).contains(&requested) {
            return Ok(self.brk);
        }
        let old_top = self.brk.next_multiple_of(PAGE);
        let new_top = requested.next_multiple_of(PAGE);
        let slot = self.maps[..self.used]
            .iter()
            .position(|e| e.start == BRK_START)
            .ok_or("Processo sem brk")?;
        let base = self.maps[slot].index;
        if new_top < old_top {
            for addr in (new_top..old_top).step_by(SZ) {
                if addr == BRK_START && self.guard {
                    self.guard = false;
                } else {
                    *self.leaf(addr)? = 0;
                }
            }
            let start = base + (new_top - BRK_START) as usize;
            self.mutable()[start..start + (old_top - new_top) as usize].fill(0);
        }
        if new_top > old_top {
            for addr in (old_top..new_top).step_by(SZ) {
                self.page(addr, base + (addr - BRK_START) as usize, true, false)?;
            }
        }
        self.brk = requested;
        self.maps[slot].end = new_top;
        Ok(requested)
    }
    // A única substituição fixa é a página de guarda da libc na base de brk.
    pub fn guard_break(&mut self, start: u64, len: u64) -> Check<u64> {
        if start != BRK_START || len != PAGE || self.brk < BRK_START + PAGE || self.guard {
            return Err("Guarda inválida");
        }
        *self.leaf(start)? = 0;
        self.guard = true;
        Ok(start)
    }
    pub fn anonymous(&mut self, len: u64) -> Check<u64> {
        // Os quadros anônimos vêm por último. Cada deslocamento virtual
        // corresponde sempre ao mesmo quadro, mesmo após liberações fora de ordem.
        let len = len
            .checked_next_multiple_of(PAGE)
            .ok_or("Tamanho inválido")?;
        if len == 0 || len > ANON_BYTES as u64 || self.used == self.maps.len() {
            return Err("Sem memória");
        }
        let mut start = ANON_START;
        while let Some(old) = self.maps[..self.used]
            .iter()
            .find(|e| e.start < start + len && e.end > start)
        {
            start = old.end;
        }
        let end = start + len;
        if end > ANON_START + ANON_BYTES as u64 {
            return Err("Sem memória");
        }
        let base = (TABLES + self.frames) * SZ - (self.anon - ANON_START) as usize;
        let index = base + (start - ANON_START) as usize;
        if index + len as usize > LENGTH {
            return Err("Sem memória");
        }
        for va in (start..end).step_by(SZ) {
            self.page(va, index + (va - start) as usize, true, false)?;
        }
        self.maps[self.used] = Extent {
            start,
            end,
            index,
            writable: true,
        };
        self.used += 1;
        self.frames += end.saturating_sub(self.anon) as usize / SZ;
        self.anon = self.anon.max(end);
        Ok(start)
    }
    pub fn release(&mut self, start: u64, len: u64) -> Check<()> {
        let end = start
            .checked_add(len)
            .and_then(|n| n.checked_next_multiple_of(PAGE))
            .ok_or("Tamanho inválido")?;
        if start < ANON_START || len == 0 || end > self.anon {
            return Err("Região inválida");
        }
        let i = self.maps[..self.used]
            .iter()
            .position(|e| e.start == start && e.end == end)
            .ok_or("Região ausente")?;
        for addr in (start..end).step_by(SZ) {
            *self.leaf(addr)? = 0;
        }
        let offset = self.maps[i].index;
        self.mutable()[offset..offset + (end - start) as usize].fill(0);
        self.used -= 1;
        self.maps[i] = self.maps[self.used];
        if end == self.anon {
            self.anon = self.maps[..self.used]
                .iter()
                .filter(|m| m.start >= ANON_START && m.end <= end)
                .map(|m| m.end)
                .max()
                .unwrap_or(ANON_START);
            self.frames -= ((end - self.anon) / PAGE) as usize;
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn load(&mut self, p: &Plan<'_>) -> Check<u64> {
        self.load_command(p, "programa", "")
    }
    pub fn load_command(&mut self, p: &Plan<'_>, name: &str, args: &str) -> Check<u64> {
        self.clear();
        p.finish()?;
        #[cfg(not(test))]
        unsafe {
            crate::memory::kernel_half(self.table(0).as_mut_ptr())
        };
        for s in p.segments.iter().flatten() {
            let pos = self.map(s.address, s.end, s.write, s.execute)?;
            self.mutable()[pos..pos + s.data.len()].copy_from_slice(s.data);
        }
        self.map(
            STACK_END - STACK_PAGES as u64 * PAGE,
            STACK_END,
            true,
            false,
        )?;
        match p.abi {
            Abi::Linux => {
                let index = (TABLES + self.frames) * SZ;
                self.maps[self.used] = Extent {
                    start: BRK_START,
                    end: BRK_START,
                    index,
                    writable: true,
                };
                self.used += 1;
                self.frames += BRK_BYTES / SZ;
                self.pending = p.relro.or(p.pie_relro);
                if let Some((lo, hi)) = p.relro {
                    self.protect(lo, hi.checked_sub(lo).ok_or("Intervalo RELRO")?)?;
                }
                crate::linux_abi::stack(self, p, STACK_END, name, args)
            }
            Abi::Win64 | Abi::WinDriver => {
                if p.abi == Abi::Win64 {
                    use crate::win_abi::env::{self, PEB, TEB};
                    let base = p.segments[0].ok_or("Cabeçalho PE ausente")?.address;
                    // Descritores e caminho são imutáveis. O TEB e as duas
                    // cópias da linha de comando são privados e graváveis.
                    self.map(TEB, PEB, true, false)?;
                    let offset = self.map(PEB, PEB + PAGE, false, false)?;
                    self.map(env::VARS, env::VARS + PAGE, true, false)?;
                    let stack = STACK_END - STACK_PAGES as u64 * PAGE;
                    let strings = env::Strings::new(name, args)?;
                    strings.initialize(self, stack, STACK_END)?;
                    strings.metadata(&mut self.mutable()[offset..offset + SZ], base);
                    self.map(HEAP_START, HEAP_START + HEAP_BYTES as u64, true, false)?;
                }
                let start = self.map(STUBS, STUBS + PAGE, false, true)?;
                // No retorno de main, o valor em EAX vira o argumento de ExitProcess.
                self.mutable()[start..start + 4].copy_from_slice(&[0x89, 0xc1, 0xeb, 12]);
                // Apenas a saída e as chamadas efetivamente vinculadas.
                for api in core::iter::once(Api::Exit)
                    .chain(p.patches.iter().flatten().map(|&(_, api)| api))
                {
                    let pos = start + 16 + 16 * api as usize;
                    // mov r10,rcx ; mov eax,id ; syscall ; ret
                    let mut code = [0x49, 0x89, 0xca, 0xb8, 0, 0, 0, 0, 0x0f, 0x05, 0xc3];
                    code[4..8].copy_from_slice(&((WIN_BASE + api as u64) as u32).to_le_bytes());
                    self.mutable()[pos..pos + code.len()].copy_from_slice(&code);
                }
                for &(slot, api) in p.patches.iter().flatten() {
                    let r = self.span(slot, 8, false)?;
                    self.mutable()[r]
                        .copy_from_slice(&(STUBS + 16 + 16 * api as u64).to_le_bytes());
                }
                // A estrutura de DriverEntry fica acima dos 32 bytes de shadow space.
                let sp = STACK_END - 40 - if p.abi == Abi::WinDriver { 1024 } else { 0 };
                self.word(sp, STUBS)?;
                Ok(sp)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pte(s: &mut Space, va: u64) -> u64 {
        let mut t = 0;
        for shift in [39, 30, 21, 12] {
            let x = s.table(t)[((va >> shift) & 511) as usize];
            if x == 0 || shift == 12 {
                return x;
            }
            assert_eq!(x & 0x87, 7);
            t = ((x & MASK) - s.root()) as usize / SZ;
        }
        unreachable!()
    }
    #[test]
    fn fronteiras_e_paginas_de_guarda() {
        let mut p = Plan::new(Abi::Linux, 0x401000);
        p.segment(0x401000, &[0xc3], 1, false, true).unwrap();
        p.segment(0x7ffffe, b"abcd", 5300, true, false).unwrap();
        let mut s = Space::create().unwrap();
        let sp = s.load(&p).unwrap();
        assert_eq!(sp % 16, 0);
        assert_eq!(pte(&mut s, 0x401000) & !MASK, 5);
        assert_eq!(pte(&mut s, 0x800000) & !MASK, NX | 7);
        assert_eq!(pte(&mut s, sp) & !MASK, NX | 7);
        assert_eq!(pte(&mut s, STACK_END), 0);
        assert_eq!(pte(&mut s, STACK_END - (STACK_PAGES as u64 + 1) * PAGE), 0);
        assert_eq!(pte(&mut s, 0), 0);
        assert!(s.store(0x401000, &[0xcc]).is_err());
        assert_eq!(s.read(0x7ffffe, 6).unwrap(), b"abcd\0\0");
        assert!(s.read(u64::MAX, 2).is_err());
        assert!(s.read(0x800000, usize::MAX).is_err());
        assert!(s.read(0x7ffffd, 1).is_err());
        s.store(0x800000, b"area").unwrap();
        s.load(&p).unwrap();
        assert_eq!(s.read(0x7ffffe, 6).unwrap(), b"abcd\0\0");
        s.clear();
        assert!(s.read(0x401000, 1).is_err());
        assert_eq!(pte(&mut s, sp), 0);
    }
    #[test]
    fn mmap_reaproveita_lacunas_sem_afetar_vizinhos() {
        let p = crate::elf_loader::parse(include_bytes!("../tests/linux/saida.elf")).unwrap();
        let mut s = Space::create().unwrap();
        s.load(&p).unwrap();
        let begin = s.frames;
        let half = ANON_BYTES as u64 / 2;
        let a = s.anonymous(half).unwrap();
        let b = s.anonymous(half).unwrap();
        s.store(a, &[42]).unwrap();
        s.store(b, &[91]).unwrap();
        assert!(s.anonymous(1).is_err());
        assert!(s.release(a + PAGE, half - PAGE).is_err());
        s.release(a, half).unwrap();
        assert_eq!(pte(&mut s, a), 0);
        let c = s.anonymous(1).unwrap();
        assert_eq!(c, a);
        assert_eq!(s.read(c, 1).unwrap(), [0]);
        assert_eq!(s.read(b, 1).unwrap(), [91]);
        s.release(c, 1).unwrap();
        s.release(b, half).unwrap();
        assert_eq!(s.frames, begin);
        assert_eq!(s.anonymous(half * 2).unwrap(), a);
        assert_eq!(s.read(b, 1).unwrap(), [0]);
        assert_eq!(pte(&mut s, b) & !MASK, NX | 7);
    }
    #[test]
    fn permissoes_relro_no_mapeamento_da_cpu() {
        let mut p = Plan::new(Abi::Linux, 0x401000);
        p.segment(0x401000, &[0xc3], 1, false, true).unwrap();
        p.segment(0x402100, b"x", 0x3000, true, false).unwrap();
        p.pie_relro = Some((0x402000, 0x404000));
        let mut s = Space::create().unwrap();
        s.load(&p).unwrap();
        assert_eq!(pte(&mut s, 0x402000) & !MASK, NX | 7);
        assert!(s.protect(0x401000, 0x3000).is_err());
        assert!(s.protect(u64::MAX, 0x1000).is_err());
        s.seal_relocated().unwrap();
        for a in [0x402000, 0x403000] {
            assert_eq!(pte(&mut s, a) & !MASK, NX | 5);
        }
        assert_eq!(pte(&mut s, 0x404000) & !MASK, NX | 7);
        assert_eq!(pte(&mut s, 0x401000) & !MASK, 5);
        assert!(s.store(0x403fff, b"x").is_err());
        s.store(0x404000, b"y").unwrap();
        p.relro = p.pie_relro.take();
        s.load(&p).unwrap();
        assert_eq!(pte(&mut s, 0x402000) & !MASK, NX | 5);
    }
    #[test]
    fn limite_guarda_e_reuso_da_area_brk() {
        let p = crate::elf_loader::parse(include_bytes!("../tests/linux/saida.elf")).unwrap();
        let mut s = Space::create().unwrap();
        s.load(&p).unwrap();
        let base = s.program_break(0).unwrap();
        let limit = base + BRK_BYTES as u64;
        assert_eq!(pte(&mut s, base), 0);
        assert!(s.guard_break(base, PAGE).is_err());
        assert_eq!(s.program_break(limit).unwrap(), limit);
        assert_eq!(s.program_break(limit + 1).unwrap(), limit);
        assert_eq!(s.program_break(u64::MAX).unwrap(), limit);
        assert_eq!(pte(&mut s, limit - 1) & !MASK, NX | 7);
        assert_eq!(pte(&mut s, limit), 0);
        s.store(limit - 1, &[0xcc]).unwrap();
        assert!(s.guard_break(base + PAGE, PAGE).is_err());
        assert!(s.guard_break(base, PAGE * 2).is_err());
        s.guard_break(base, PAGE).unwrap();
        assert_eq!(pte(&mut s, base), 0);
        assert!(s.read(base, 1).is_err());
        assert!(s.store(base + PAGE - 1, &[1, 1]).is_err());
        assert!(s.guard_break(base, PAGE).is_err());
        s.store(base + PAGE, b"abc").unwrap();
        let separate = s.anonymous(PAGE).unwrap();
        s.store(separate, &[12]).unwrap();
        assert_eq!(s.program_break(base).unwrap(), base);
        assert_eq!(pte(&mut s, base + PAGE), 0);
        assert!(s.read(base + PAGE, 1).is_err());
        assert_eq!(s.program_break(limit).unwrap(), limit);
        assert_eq!(s.read(limit - 1, 1).unwrap(), [0]);
        assert_eq!(s.read(base + PAGE, 3).unwrap(), [0; 3]);
        assert_eq!(s.read(base, 1).unwrap(), [0]);
        assert_eq!(s.read(separate, 1).unwrap(), [12]);
    }
    #[test]
    fn ambiente_win64_nx_com_descritores_protegidos_e_separados_do_elf() {
        use crate::win_abi::env::{PEB, TEB};
        let mut s = Space::create().unwrap();
        let exe =
            crate::pe_loader::parse(include_bytes!("../tests/windows/env/ambiente.exe")).unwrap();
        s.load(&exe).unwrap();
        for va in (TEB..PEB).step_by(SZ) {
            assert_eq!(pte(&mut s, va) & !MASK, NX | 7);
        }
        assert_eq!(pte(&mut s, PEB) & !MASK, NX | 5);
        assert_eq!(pte(&mut s, TEB - PAGE), 0);
        assert_eq!(pte(&mut s, PEB + PAGE), 0);
        let vars = crate::win_abi::env::VARS;
        assert_eq!(pte(&mut s, vars) & !MASK, NX | 7);
        let elf = crate::elf_loader::parse(include_bytes!("../tests/linux/saida.elf")).unwrap();
        s.load(&elf).unwrap();
        for va in (TEB..=PEB).step_by(SZ).chain([vars]) {
            assert_eq!(pte(&mut s, va), 0);
            assert!(s.read(va, 1).is_err());
        }
    }
    #[test]
    fn prepara_pilha_e_tabela_win64() {
        let mut p = Plan::new(Abi::Win64, 0x400000);
        p.segment(0x400000, &[0xc3], 1, false, true).unwrap();
        p.segment(0x410000, &[0; 8], 8, false, false).unwrap();
        p.patch(0x410000, Api::Message).unwrap();
        let mut s = Space::create().unwrap();
        assert_eq!(s.load(&p).unwrap() % 16, 8);
        assert_eq!(s.read(0x410000, 8).unwrap(), (STUBS + 48).to_le_bytes());
        assert_eq!(pte(&mut s, STUBS) & !MASK, 5);
        assert_eq!(pte(&mut s, HEAP_START) & !MASK, NX | 7);
        assert_eq!(pte(&mut s, HEAP_START - PAGE), 0);
        assert_eq!(pte(&mut s, HEAP_START + HEAP_BYTES as u64), 0);
        s.store(HEAP_START, b"privado").unwrap();
        s.load(&p).unwrap();
        assert_eq!(s.read(HEAP_START, 7).unwrap(), [0; 7]);
        assert_eq!(pte(&mut s, 0x410000) & !MASK, NX | 5);
        assert!(s.store(0x410000, &[0; 8]).is_err());
        let p = crate::elf_loader::parse(include_bytes!("../tests/linux/saida.elf")).unwrap();
        s.load(&p).unwrap();
        assert_eq!(pte(&mut s, STUBS), 0);
        assert_eq!(pte(&mut s, HEAP_START), 0);
        let native = crate::pe_loader::included_driver(crate::win_driver::Kind::Edu).unwrap();
        s.load(&native).unwrap();
        assert_eq!(pte(&mut s, HEAP_START), 0);
        assert_eq!(pte(&mut s, 0x410000), 0);
    }
}
