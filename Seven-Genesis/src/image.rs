//! Plano de mapeamento inspecionável antes da primeira alocação de páginas.
#![forbid(unsafe_code)]
pub const PAGE: u64 = 4096;
pub const MAX_PAGES: usize = 768;
const FIRST: u64 = 0x10000;
const END: u64 = 0x4_0000_0000;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Abi {
    Linux,
    Win64,
    WinDriver,
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum Api {
    Exit,
    Debug,
    Message,
    Handle,
    Write,
    Pid,
    MessageW,
    DebugW,
    ConsoleA,
    ConsoleW,
    GetError,
    SetError,
    GetProcessHeap,
    HeapAlloc,
    HeapFree,
    HeapReAlloc,
    HeapSize,
    CurrentProcess,
    CurrentThread,
    ProcessId,
    ThreadId,
    Tid,
    Performance,
    Frequency,
    Ticks32,
    Ticks64,
    FileTime,
    CmdA,
    CmdW,
    ModuleA,
    ModuleW,
    FileNameA,
    FileNameW,
    EnvGetA,
    EnvGetW,
    EnvSetA,
    EnvSetW,
    EnvExpandA,
    EnvExpandW,
    BusInfo,
    InitUnicode,
    EqualUnicode,
    Irql,
}
#[derive(Debug, Clone, Copy)]
pub struct Segment<'a> {
    pub address: u64,
    pub data: &'a [u8],
    pub end: u64,
    pub write: bool,
    pub execute: bool,
}
impl Segment<'_> {
    pub fn first(self) -> u64 {
        self.address & !(PAGE - 1)
    }
    pub fn limit(self) -> u64 {
        (self.end + PAGE - 1) & !(PAGE - 1)
    }
}
#[derive(Debug)]
pub struct Plan<'a> {
    pub abi: Abi,
    pub entry: u64,
    /// Tabela de segmentos ELF mapeada, endereço e número de entradas.
    pub phdr: Option<(u64, u16)>,
    /// Páginas protegidas por GNU_RELRO, com limite superior exclusivo.
    pub relro: Option<(u64, u64)>,
    /// RELRO adiado até a autorrealocação da imagem PIE em modo usuário.
    pub pie_relro: Option<(u64, u64)>,
    pub segments: [Option<Segment<'a>>; 16],
    pub patches: [Option<(u64, Api)>; 32],
    pages: usize,
}
type Check = Result<(), &'static str>;
impl<'a> Plan<'a> {
    pub fn new(abi: Abi, entry: u64) -> Self {
        Self {
            abi,
            entry,
            phdr: None,
            relro: None,
            pie_relro: None,
            segments: [None; 16],
            patches: [None; 32],
            pages: 0,
        }
    }
    pub fn segment(
        &mut self,
        address: u64,
        data: &'a [u8],
        size: u64,
        write: bool,
        execute: bool,
    ) -> Check {
        if !(FIRST..END).contains(&address)
            || size == 0
            || size > END - address
            || data.len() as u64 > size
            || (write && execute)
        {
            return Err("Intervalo ou permissao de segmento invalida");
        }
        let s = Segment {
            address,
            data,
            end: address + size,
            write,
            execute,
        };
        if self
            .segments
            .iter()
            .flatten()
            .any(|t| s.first() < t.limit() && t.first() < s.limit())
        {
            return Err("Segmentos compartilham paginas");
        }
        let pages = self.pages + ((s.limit() - s.first()) / PAGE) as usize;
        if pages
            > (if self.abi == Abi::Linux {
                MAX_PAGES
            } else {
                256
            })
        {
            return Err("Memoria do programa excede o limite");
        }
        *self
            .segments
            .iter_mut()
            .find(|v| v.is_none())
            .ok_or("Limite de segmentos")? = Some(s);
        self.pages = pages;
        Ok(())
    }
    pub fn patch(&mut self, address: u64, api: Api) -> Check {
        if self.abi == Abi::Linux
            || (self.abi == Abi::WinDriver) != (api as u8 >= Api::BusInfo as u8)
            || !address.is_multiple_of(8)
            || self.patches.iter().flatten().any(|(a, _)| *a == address)
            || !self
                .segments
                .iter()
                .flatten()
                .any(|s| !s.execute && address >= s.address && address <= s.end - 8)
        {
            return Err("Posicao da importacao Win64 invalida");
        }
        *self
            .patches
            .iter_mut()
            .find(|v| v.is_none())
            .ok_or("Limite de importacoes")? = Some((address, api));
        Ok(())
    }
    pub fn finish(&self) -> Check {
        if self.segments.iter().flatten().any(|s| {
            s.execute && (s.address..s.address + s.data.len() as u64).contains(&self.entry)
        }) {
            Ok(())
        } else {
            Err("Entrada sem codigo executavel")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limites_e_permissoes() {
        let mut p = Plan::new(Abi::Linux, FIRST);
        assert!(p.segment(FIRST, &[1], PAGE, true, true).is_err());
        assert!(p.segment(0, &[1], PAGE, false, true).is_err());
        assert!(p.segment(END - 1, &[1], PAGE, false, true).is_err());
        assert!(p.segment(FIRST, &[1], u64::MAX, false, true).is_err());
        p.segment(FIRST, &[1], PAGE - 1, false, true).unwrap();
        assert!(p.segment(FIRST + PAGE - 1, &[], 1, false, false).is_err());
        assert!(p
            .segment(FIRST + PAGE, &[], MAX_PAGES as u64 * PAGE, true, false)
            .is_err());
        p.segment(FIRST + PAGE, &[], 255 * PAGE, true, false)
            .unwrap();
        assert!(p.finish().is_ok());
        p.entry += 1;
        assert!(p.finish().is_err());
    }
    #[test]
    fn importacoes_ficam_em_dados() {
        let mut p = Plan::new(Abi::Win64, FIRST);
        p.segment(FIRST, &[1], PAGE, false, true).unwrap();
        p.segment(FIRST + PAGE, &[0; 16], 16, false, false).unwrap();
        assert!(p.patch(FIRST, Api::Exit).is_err());
        assert!(p.patch(FIRST + PAGE + 16, Api::Exit).is_err());
        assert!(p.patch(FIRST + PAGE + 4, Api::Exit).is_err());
        assert!(p.patch(u64::MAX - 7, Api::Exit).is_err());
        p.patch(FIRST + PAGE + 8, Api::Exit).unwrap();
        assert!(p.patch(FIRST + PAGE + 8, Api::Write).is_err());
    }
}
