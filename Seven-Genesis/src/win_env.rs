//! Ambiente por aplicativo Win64, sem ponteiros para estruturas do núcleo.
//! A aplicação pode alterar seu TEB, inclusive o último erro. Os serviços
//! usam os endereços fixos da arena, nunca seguem o ponteiro de GS:0x60.
#![forbid(unsafe_code)]

use super::{thread_id, Check};
use crate::{
    address::Space,
    image::{Api, PAGE},
    win_heap::Heap,
};
use alloc::{format, string::String, vec::Vec};

pub const TEB: u64 = 0x5_1800_0000;
pub const ERROR: u64 = TEB + 0x68;
const CMD_W: u64 = TEB + 2 * PAGE;
const CMD_A: u64 = CMD_W + 2048;
pub const PEB: u64 = TEB + 3 * PAGE;
const PARAM: usize = 0x400;
const PATH_W: usize = 0x900;
const PATH_A: usize = 0xc00;
const MAX_PATH: usize = 260;
const UNIT_LIMIT: usize = 1024;

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
// O mesmo subconjunto latino exibido pelas funções de console A.
fn ansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| u8::try_from(c as u32).unwrap_or(b'?'))
        .chain([0])
        .collect()
}
pub struct Strings {
    path: String,
    command: String,
}
impl Strings {
    pub fn new(name: &str, args: &str) -> Check<Self> {
        if name.is_empty()
            || matches!(name, "." | "..")
            || name.len() > MAX_PATH - 4
            || name.contains(['\\', '/', ':', '"'])
            || name.chars().any(char::is_control)
            || args.len() > UNIT_LIMIT
            || args.contains('\0')
        {
            return Err("Nome ou argumentos Win64 inválidos");
        }
        let path = format!(r"C:\{name}");
        let mut command = if path.contains(' ') {
            format!("\"{path}\"")
        } else {
            path.clone()
        };
        if !args.is_empty() {
            command.push(' ');
            command.push_str(args);
        }
        if command.encode_utf16().count() >= UNIT_LIMIT {
            return Err("Linha de comando Win64 longa demais");
        }
        Ok(Self { path, command })
    }
    pub fn initialize(&self, mem: &mut Space, low: u64, high: u64) -> Check<()> {
        for (off, val) in [
            (0x08, high),
            (0x10, low),
            (0x30, TEB),
            (0x60, PEB),
            (0x1478, low),
        ] {
            mem.store(TEB + off, &val.to_le_bytes())?;
        }
        mem.store(CMD_W, &wide(&self.command))?;
        mem.store(CMD_A, &ansi(&self.command))
    }
    pub fn metadata(&self, page: &mut [u8], base: u64) {
        // PEB, RTL_USER_PROCESS_PARAMETERS normalizado, caminho e ambiente
        // vazio na mesma página de leitura. Sem inventar uma lista de DLLs.
        for (off, val) in [
            (0x10, base),
            (0x20, PEB + PARAM as u64),
            (0x30, Heap::HANDLE),
            (PARAM + 0x28, 0x101),
            (PARAM + 0x30, 0x102),
            (PARAM + 0x80, PEB + 0x880),
        ] {
            page[off..off + 8].copy_from_slice(&val.to_le_bytes());
        }
        for (off, val) in [(PARAM, 0x480u32), (PARAM + 4, 0x480), (PARAM + 8, 1)] {
            page[off..off + 4].copy_from_slice(&val.to_le_bytes());
        }
        for (off, addr, text) in [
            (PARAM + 0x60, PEB + PATH_W as u64, &self.path),
            (PARAM + 0x70, CMD_W, &self.command),
        ] {
            let len = (2 * text.encode_utf16().count()) as u16;
            page[off..off + 2].copy_from_slice(&len.to_le_bytes());
            page[off + 2..off + 4].copy_from_slice(&(len + 2).to_le_bytes());
            page[off + 8..off + 16].copy_from_slice(&addr.to_le_bytes());
        }
        for (off, bytes) in [(PATH_A, ansi(&self.path)), (PATH_W, wide(&self.path))] {
            page[off..off + bytes.len()].copy_from_slice(&bytes);
        }
    }
}
pub fn identify(mem: &mut Space, pid: u32) -> Check<u64> {
    mem.store(TEB + 0x40, &u64::from(pid).to_le_bytes())?;
    mem.store(TEB + 0x48, &thread_id(pid).to_le_bytes())?;
    Ok(TEB)
}
fn requested(mem: &Space, ptr: u64, width: usize) -> Option<Vec<u8>> {
    let mut name = Vec::new();
    for i in 0..MAX_PATH {
        let part = mem.read(ptr.checked_add((i * width) as u64)?, width).ok()?;
        if part.iter().all(|b| *b == 0) {
            return Some(name);
        }
        name.extend_from_slice(part);
    }
    None
}
pub fn call(
    mem: &mut Space,
    api: u64,
    handle: u64,
    dst: u64,
    size: u32,
    error: &mut u32,
) -> Check<u64> {
    if api == Api::CmdA as u64 {
        return Ok(CMD_A);
    }
    if api == Api::CmdW as u64 {
        return Ok(CMD_W);
    }
    let base = u64::from_le_bytes(mem.read(PEB + 0x10, 8)?.try_into().unwrap());
    let (off, width) = if api == Api::ModuleW as u64 || api == Api::FileNameW as u64 {
        (PATH_W, 2)
    } else {
        (PATH_A, 1)
    };
    let path = requested(mem, PEB + off as u64, width).ok_or("Caminho Win64 inválido")?;
    if api == Api::ModuleA as u64 || api == Api::ModuleW as u64 {
        if handle == 0 {
            return Ok(base);
        }
        let Some(name) = requested(mem, handle, width) else {
            *error = 998;
            return Ok(0);
        };
        if path.eq_ignore_ascii_case(&name) || path[3 * width..].eq_ignore_ascii_case(&name) {
            return Ok(base);
        }
        *error = 126;
        return Ok(0);
    }
    if handle != 0 && handle != base {
        *error = 126;
        return Ok(0);
    }
    let cap = size as usize;
    if cap == 0 {
        *error = 122;
        return Ok(0);
    }
    let units = path.len() / width;
    let count = units.min(cap - 1);
    let mut result = path[..count * width].to_vec();
    result.resize((count + 1) * width, 0);
    if mem.store(dst, &result).is_err() {
        *error = 998;
        return Ok(0);
    }
    if units >= cap {
        *error = 122;
        return Ok(size.into());
    }
    Ok(units as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        address::WIN_BASE,
        image::Abi,
        services::{Action, Console},
    };

    const C_EXE: &[u8] = include_bytes!("../tests/windows/env/ambiente.exe");

    fn word(s: &Space, at: u64) -> u64 {
        u64::from_le_bytes(s.read(at, 8).unwrap().try_into().unwrap())
    }

    #[test]
    fn ambiente_do_exe_em_c_com_espacos_e_argumentos() {
        let mut mem = Space::create().unwrap();
        let plan = crate::pe_loader::parse(C_EXE).unwrap();
        assert_eq!(plan.patches.iter().flatten().count(), 13);
        let sp = mem
            .load_command(&plan, "Meu app.exe", r#""São Paulo" 7"#)
            .unwrap();
        assert_eq!(identify(&mut mem, 19), Ok(TEB));
        assert!(word(&mem, TEB + 8) > sp);
        assert!(word(&mem, TEB + 16) < sp);
        assert_eq!(word(&mem, TEB + 0x30), TEB);
        assert_eq!(word(&mem, TEB + 0x40), 19);
        assert_eq!(word(&mem, TEB + 0x48), thread_id(19));
        assert_eq!(word(&mem, TEB + 0x60), PEB);
        assert_eq!(word(&mem, PEB + 0x10), plan.segments[0].unwrap().address);
        let params = word(&mem, PEB + 0x20);
        assert_eq!(word(&mem, params + 0x78), CMD_W);
        let command = r#""C:\Meu app.exe" "São Paulo" 7"#;
        let a = ansi(command);
        let w = wide(command);
        assert_eq!(mem.read(CMD_W, w.len()).unwrap(), w);
        assert_eq!(mem.read(CMD_A, a.len()).unwrap(), a);
        assert_eq!(
            mem.read(params + 0x70, 2).unwrap(),
            ((w.len() - 2) as u16).to_le_bytes()
        );
    }

    #[test]
    fn gs_last_error_e_reuso_sem_residuos() {
        let mut mem = Space::create().unwrap();
        let plan = crate::pe_loader::parse(C_EXE).unwrap();
        mem.load_command(&plan, "A.EXE", "resíduo").unwrap();
        let mut cpu = Console::default();
        mem.store(ERROR, &123u32.to_le_bytes()).unwrap();
        let id = WIN_BASE + Api::GetError as u64;
        assert_eq!(
            cpu.call(&mut mem, Abi::Win64, 8, id, [0; 5]),
            Ok(Action::Return(123))
        );
        mem.store(TEB + 0x60, &u64::MAX.to_le_bytes()).unwrap();
        let base = plan.segments[0].unwrap().address;
        assert_eq!(
            cpu.call(
                &mut mem,
                Abi::Win64,
                8,
                WIN_BASE + Api::ModuleW as u64,
                [0; 5]
            ),
            Ok(Action::Return(base))
        );
        mem.load_command(&plan, "B.EXE", "").unwrap();
        assert_eq!(mem.read(ERROR, 4).unwrap(), [0; 4]);
        assert_eq!(word(&mem, TEB + 0x60), PEB);
        assert_eq!(mem.read(CMD_A + 8, 12).unwrap(), [0; 12]);
    }

    #[test]
    fn caminho_consulta_truncamento_e_limites_de_escrita() {
        let mut mem = Space::create().unwrap();
        let plan = crate::pe_loader::parse(C_EXE).unwrap();
        let dst = mem.load_command(&plan, "TESTE.EXE", "").unwrap() - 128;
        let base = plan.segments[0].unwrap().address;
        let mut err = 0;
        mem.store(dst, &[0xaa; 128]).unwrap();
        let wanted = wide(r"C:\TESTE.EXE");
        let api = Api::FileNameW as u64;
        for (handle, output, cap, expected) in [
            (base, PEB, 8, 998),
            (base, u64::MAX, 2, 998),
            (base, dst, 0, 122),
            (123, dst, 12, 126),
        ] {
            assert_eq!(call(&mut mem, api, handle, output, cap, &mut err), Ok(0));
            assert_eq!(err, expected);
            assert_eq!(mem.read(dst, 128).unwrap(), [0xaa; 128]);
        }
        assert_eq!(call(&mut mem, api, base, dst, 1, &mut err), Ok(1));
        assert_eq!(err, 122);
        assert_eq!(mem.read(dst, 4).unwrap(), [0, 0, 0xaa, 0xaa]);
        assert_eq!(call(&mut mem, api, 0, dst, u32::MAX, &mut err), Ok(12));
        assert_eq!(mem.read(dst, wanted.len()).unwrap(), wanted);
        assert_eq!(
            call(&mut mem, Api::ModuleW as u64, dst, 0, 0, &mut err),
            Ok(base)
        );
        mem.store(dst, b"outro.exe\0").unwrap();
        assert_eq!(
            call(&mut mem, Api::ModuleA as u64, dst, 0, 0, &mut err),
            Ok(0)
        );
        assert_eq!(err, 126);
    }

    #[test]
    fn parametros_recusam_nulos_caminhos_e_excesso() {
        for name in ["", "..", "A\0.EXE", r"..\a.exe", "D:test", "../a", "a\"b"] {
            assert!(Strings::new(name, "").is_err());
        }
        assert!(Strings::new("a.exe", "\0b").is_err());
        assert!(Strings::new("a.exe", &"a".repeat(1024)).is_err());
    }
}
