//! Serviço comum de saída dos três perfis de laboratório.
//! Os módulos são dados de leitura, sem acesso a ponteiros ou registradores do kernel.
#![forbid(unsafe_code)]
use crate::sevendroid;
#[cfg(test)]
use crate::{linux, windows};

#[derive(Copy, Clone, Debug, PartialEq)]
enum Profile {
    Linux,
    Windows,
    SevenDroid,
}

#[cfg(test)]
type Output<'a> = Result<(i32, Option<&'a [u8]>), &'static str>;

fn identify(data: &[u8]) -> Option<Profile> {
    match data {
        [0x7f, b'E', b'L', b'F', ..] => Some(Profile::Linux),
        [b'M', b'Z', ..] => Some(Profile::Windows),
        [b'P', b'K', 3, 4, ..] => Some(Profile::SevenDroid),
        _ => None,
    }
}

#[cfg(test)]
impl Profile {
    fn execute<'a>(self, data: &'a [u8], buffer: &'a mut [u8; 96]) -> Output<'a> {
        match self {
            Self::Linux => linux::execute(data),
            Self::Windows => windows::execute(data),
            Self::SevenDroid => sevendroid::execute_into(data, buffer),
        }
    }
}

// Uma linha por módulo. Bloqueia caracteres de controle da porta serial.
fn printable(out: &[u8]) -> Option<&str> {
    if (1..=48).contains(&out.len()) && out.iter().all(|b| (32..=126).contains(b)) {
        core::str::from_utf8(out).ok()
    } else {
        None
    }
}
use crate::console::Line;
pub const EXT: [&str; 3] = ["elf", "exe", "apk"];
pub const PAGES: usize = 8;
use core::cell::Cell;
#[derive(Default)]
pub struct Board<'a> {
    modules: [Option<&'a [u8]>; PAGES * 3],
    names: [Line; PAGES * 3],
    sizes: [Line; PAGES * 3],
    counts: [usize; 3],
    lengths: [usize; PAGES * 3],
    #[cfg(not(test))]
    library: Option<crate::disk::Library>,
    page: Cell<usize>,
    #[cfg(not(test))]
    engine: core::cell::RefCell<crate::process::Engine>,
}

#[derive(Clone, Copy)]
pub struct Cards<'a> {
    pub items: [(&'a str, &'a str); 3],
    pub page: usize,
    pub count: usize,
}
impl<'a> Board<'a> {
    #[cfg(not(test))]
    pub fn driver(&self, kind: crate::win_driver::Kind) -> Result<u32, &'static str> {
        self.engine.borrow_mut().driver(kind)
    }
    fn pages(&self) -> usize {
        self.counts.into_iter().max().unwrap_or(0).max(1)
    }
    pub fn next(&self) -> bool {
        let count = self.pages();
        if count < 2 {
            return false;
        }
        self.page.set((self.page.get() + 1) % count);
        crate::log!("PAGINA {}/{}", self.page.get() + 1, count);
        true
    }
    pub fn lines(&self) -> Cards<'_> {
        let page = self.page.get();
        Cards {
            page: page + 1,
            count: self.pages(),
            items: core::array::from_fn(|i| {
                let j = page * 3 + i;
                if self.lengths[j] != 0 {
                    (self.names[j].text(), self.sizes[j].text())
                } else {
                    (EXT[i], "Sem arquivo")
                }
            }),
        }
    }
    pub fn catalog(&self) -> [(&'static str, usize); 3] {
        core::array::from_fn(|i| (EXT[i], self.lengths[self.page.get() * 3 + i]))
    }
    #[cfg(test)]
    fn dialog(&self) -> Option<windows::Dialog<'_>> {
        let file = self.modules[self.page.get() * 3 + 1]?;
        windows::dialog(file).ok().flatten()
    }
    pub fn rerun(&self, ext: &str) -> Result<(i32, Line), &'static str> {
        self.launch(ext, false).map(|(code, line, _)| (code, line))
    }
    pub fn answer(&self) -> Result<(i32, Line), &'static str> {
        #[cfg(not(test))]
        {
            self.engine
                .borrow_mut()
                .resume()
                .map(|(code, line, _)| (code, line))
        }
        #[cfg(test)]
        {
            self.rerun("exe")
        }
    }
    pub fn launch(
        &self,
        ext: &str,
        interactive: bool,
    ) -> Result<(i32, Line, Option<Line>), &'static str> {
        let (ext, args) = ext.split_once(' ').unwrap_or((ext, ""));
        if !ext.eq_ignore_ascii_case("elf") && !ext.eq_ignore_ascii_case("exe") && !args.is_empty()
        {
            return Err("Argumentos apenas para ELF e EXE");
        }
        let idx = EXT
            .iter()
            .position(|p| ext.eq_ignore_ascii_case(p))
            .ok_or("Use run elf, run exe ou run apk")?;
        let slot = self.page.get() * 3 + idx;
        #[cfg(not(test))]
        let opened;
        let data = match self.modules[slot] {
            Some(data) => data,
            #[cfg(not(test))]
            None if self.library.is_some() => {
                opened = self
                    .library
                    .as_ref()
                    .ok_or("Arquivo ausente")?
                    .load(idx, self.page.get())?;
                opened.as_slice()
            }
            None => return Err("Arquivo ausente"),
        };
        let profile = identify(data)
            .filter(|p| *p as usize == idx)
            .ok_or("Arquivo desconhecido")?;
        #[cfg(not(test))]
        if !matches!(profile, Profile::SevenDroid) {
            let plan = match profile {
                Profile::Linux => crate::elf_loader::parse(data)?,
                Profile::Windows => crate::pe_loader::parse(data)?,
                _ => return Err("Formato desconhecido"),
            };
            let name = self.names[self.page.get() * 3 + idx].text();
            return self
                .engine
                .borrow_mut()
                .start(&plan, interactive, name, args);
        }
        let mut buffer = [0; 96];
        #[cfg(test)]
        let (status, output) = profile.execute(data, &mut buffer)?;
        #[cfg(not(test))]
        let (status, output) = sevendroid::execute_into(data, &mut buffer)?;
        let text = match output {
            Some(out) => printable(out).ok_or("Texto fora do perfil")?,
            None => "Sem texto",
        };
        #[cfg(test)]
        let title = if idx == 1 && interactive {
            self.dialog().map(|dialog| Line::from(dialog.title))
        } else {
            None
        };
        #[cfg(not(test))]
        let title = None;
        Ok((status, Line::from(text), title))
    }
    #[cfg(not(test))]
    pub fn library(&mut self, library: crate::disk::Library) -> Result<(), &'static str> {
        if self.library.is_some() || self.counts != [0; 3] {
            return Err("Catálogos de origens diferentes");
        }
        for file in &library.files {
            let i = file.idx;
            let slot = self.counts[i] * 3 + i;
            self.names[slot] = Line::from(file.name.as_str());
            self.sizes[slot] = Line::format(format_args!("{} bytes", file.size));
            self.lengths[slot] = file.size;
            self.counts[i] += 1;
        }
        self.library = Some(library);
        Ok(())
    }
    // Apenas cataloga arquivos. A execução começa por ação do usuário.
    pub fn file(&mut self, idx: usize, name: &str, data: &'a [u8]) {
        let Some(profile) = identify(data).filter(|pr| *pr as usize == idx) else {
            crate::log!("MODULO {idx} REJEITADO formato");
            return;
        };
        if self.counts[idx] == PAGES {
            return;
        }
        let pos = self.counts[idx] * 3 + idx;
        self.lengths[pos] = data.len();
        self.modules[pos] = Some(data);
        self.names[pos] = Line::from(name);
        self.sizes[pos] = Line::format(format_args!("{} bytes", data.len()));
        self.counts[idx] += 1;
        crate::log!("MODULO {profile:?} bytes={} arquivo={name}", data.len());
    }
    pub fn start(&mut self, data: &'a [u8]) {
        let Some(profile) = identify(data) else {
            crate::log!("MODULO desconhecido REJEITADO formato");
            return;
        };
        let idx = profile as usize;
        self.file(idx, ["teste.elf", "teste.exe", "teste.apk"][idx], data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ELF: &[u8] = include_bytes!("../tests/linux/saida.elf");
    const EXE: &[u8] = include_bytes!("../tests/windows/saida.exe");
    const APK: &[u8] = include_bytes!("../tests/android/saida.apk");
    #[test]
    fn seleciona_por_conteudo() {
        for (sample, profile) in [
            (linux::SAMPLE, Profile::Linux),
            (windows::SAMPLE, Profile::Windows),
            (sevendroid::SAMPLE, Profile::SevenDroid),
        ] {
            assert_eq!(identify(sample), Some(profile));
            assert_eq!(profile.execute(sample, &mut [0; 96]).unwrap().0, 42);
            assert!(profile.execute(&sample[..8], &mut [0; 96]).is_err());
        }
        assert!(identify(&[]).is_none());
        assert!(identify(b"teste").is_none());
    }
    #[test]
    fn texto_da_mensagem() {
        assert_eq!(printable(b"A B 123"), Some("A B 123"));
        for bad in [&b""[..], b"\x1b[H", b"test\n", &[65; 49], b"\x00"] {
            assert_eq!(printable(bad), None);
        }
    }
    #[test]
    fn uma_linha_por_programa() {
        let mut board = Board::default();
        board.file(0, "invalido.elf", EXE);
        assert!(board.rerun("elf").is_err());
        for file in [APK, ELF, EXE, linux::SAMPLE] {
            board.start(file)
        }
        assert_eq!(
            EXT.map(|ext| board.rerun(ext).unwrap().1),
            ["Ola do ELF", "Ola do EXE", "Ola do APK"].map(Line::from)
        );
        assert!(board.next());
        assert_eq!(board.rerun("elf"), Ok((42, Line::from("Seven Genesis"))));
        assert!(board.rerun("apk").is_err());
        assert!(board.next());
        assert_eq!(board.rerun("exe"), Ok((42, Line::from("Ola do EXE"))));
    }
    #[test]
    fn entradas_malformadas_nao_afetam_as_outras() {
        let mut board = Board::default();
        for file in [APK, &ELF[..32], EXE] {
            board.start(file)
        }
        assert!(board.rerun("elf").is_err());
        assert_eq!(board.rerun("exe"), Ok((42, Line::from("Ola do EXE"))));
        assert_eq!(board.rerun("apk"), Ok((42, Line::from("Ola do APK"))));
    }
    #[test]
    fn leituras_limitadas_com_um_byte_alterado() {
        for sample in [
            linux::SAMPLE,
            windows::SAMPLE,
            sevendroid::SAMPLE,
            ELF,
            EXE,
            APK,
        ] {
            let mut data = sample.to_vec();
            for i in 0..data.len() {
                let current = data[i];
                for byte in [0x00, 0x80, 0xff] {
                    data[i] = byte;
                    if let Some(profile) = identify(&data) {
                        let _ = profile.execute(&data, &mut [0; 96]);
                    }
                }
                data[i] = current;
            }
        }
    }
}
