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
pub const VARS: u64 = PEB + 2 * PAGE;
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
        mem.store(
            VARS,
            &wide("PROCESSOR_ARCHITECTURE=AMD64\0SystemDrive=C:\0"),
        )?;
        mem.store(CMD_W, &wide(&self.command))?;
        mem.store(CMD_A, &ansi(&self.command))
    }
    pub fn metadata(&self, page: &mut [u8], base: u64) {
        // PEB, RTL_USER_PROCESS_PARAMETERS normalizado, caminho e ambiente
        // em página privada. Sem inventar uma lista de DLLs.
        for (off, val) in [
            (0x10, base),
            (0x20, PEB + PARAM as u64),
            (0x30, Heap::HANDLE),
            (PARAM + 0x28, 0x101),
            (PARAM + 0x30, 0x102),
            (PARAM + 0x80, VARS),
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
    if (Api::EnvGetA as u64..=Api::EnvExpandW as u64).contains(&api) {
        return Ok(match variables(mem, api, handle, dst, size) {
            Ok(n) => n,
            Err(code) => {
                *error = code;
                0
            }
        });
    }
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

// O processo pode alterar toda a página pelo PEB. Validar o bloco completo
// em cada chamada antes de usá-lo. Nenhuma variável vem do hospedeiro.
type EnvResult<T> = Result<T, u32>;
const INVALID: u32 = 87;
const ACCESS: u32 = 998;
const MISSING: u32 = 203;
const LARGE: u32 = 206; // ERROR_FILENAME_EXCED_RANGE
const UNITS: usize = PAGE as usize / 2;

fn input(mem: &Space, ptr: u64, utf16: bool) -> EnvResult<String> {
    if ptr == 0 {
        return Err(INVALID);
    }
    let width = if utf16 { 2 } else { 1 };
    let mut text = Vec::new();
    for i in 0..UNITS {
        let p = ptr.checked_add((i * width) as u64).ok_or(ACCESS)?;
        let bytes = mem.read(p, width).map_err(|_| ACCESS)?;
        let unit = u16::from(bytes[0]) | u16::from(*bytes.get(1).unwrap_or(&0)) << 8;
        if unit == 0 {
            return String::from_utf16(&text).map_err(|_| 1113u32);
        }
        text.push(unit);
    }
    Err(LARGE)
}

fn environment(mem: &Space) -> EnvResult<Vec<(String, String)>> {
    let page = mem.read(VARS, PAGE as usize).map_err(|_| ACCESS)?;
    let mut units = Vec::new();
    let mut entries = Vec::new();
    for pair in page.as_chunks::<2>().0 {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit != 0 {
            units.push(unit);
        } else if units.is_empty() {
            return Ok(entries);
        } else {
            let entry = String::from_utf16(&units).map_err(|_| INVALID)?;
            let (name, value) = entry.split_once('=').ok_or(INVALID)?;
            if name.is_empty() || entries.len() >= 64 || lookup(&entries, name).is_some() {
                return Err(INVALID);
            }
            entries.push((String::from(name), String::from(value)));
            units.clear();
        }
    }
    Err(INVALID)
}

fn lookup<'a>(entries: &'a [(String, String)], name: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn expand(entries: &[(String, String)], mut text: &str) -> EnvResult<String> {
    let mut out = String::new();
    while let Some(start) = text.find('%') {
        let Some(end) = text[start + 1..].find('%').map(|n| n + start + 1) else {
            break;
        };
        out.push_str(&text[..start]);
        out.push_str(lookup(entries, &text[start + 1..end]).unwrap_or(&text[start..=end]));
        if out.len() > UNITS * 3 {
            return Err(LARGE);
        }
        text = &text[end + 1..];
    }
    out.push_str(text);
    if out.encode_utf16().count() >= UNITS {
        return Err(LARGE);
    }
    Ok(out)
}

fn variables(mem: &mut Space, api: u64, name: u64, ptr: u64, capacity: u32) -> EnvResult<u64> {
    let wide_api = [Api::EnvGetW, Api::EnvSetW, Api::EnvExpandW]
        .iter()
        .any(|&n| api == n as u64);
    let expanding = api == Api::EnvExpandA as u64 || api == Api::EnvExpandW as u64;
    let key = input(mem, name, wide_api)?;
    if !expanding && (key.is_empty() || key.contains('=')) {
        return Err(INVALID);
    }
    let mut entries = environment(mem)?;
    if api == Api::EnvSetA as u64 || api == Api::EnvSetW as u64 {
        let existing = entries
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(&key));
        if ptr == 0 {
            entries.remove(existing.ok_or(MISSING)?);
        } else {
            let value = input(mem, ptr, wide_api)?;
            if let Some(i) = existing {
                entries[i].1 = value;
            } else {
                if entries.len() >= 64 {
                    return Err(8);
                }
                entries.push((key, value));
            }
        }
        entries.sort_by_cached_key(|(name, _)| name.to_ascii_uppercase());
        let mut block = String::new();
        for (k, v) in entries {
            block.push_str(&k);
            block.push('=');
            block.push_str(&v);
            block.push('\0');
        }
        let mut bytes = wide(&block);
        if bytes.len() > PAGE as usize {
            return Err(LARGE);
        }
        bytes.resize(PAGE as usize, 0);
        mem.store(VARS, &bytes).map_err(|_| ACCESS)?;
        return Ok(1);
    }
    let expanded;
    let value = if expanding {
        expanded = expand(&entries, &key)?;
        &expanded
    } else {
        lookup(&entries, &key).ok_or(MISSING)?
    };
    let output = if wide_api { wide(value) } else { ansi(value) };
    let size = (output.len() / if wide_api { 2 } else { 1 }) as u64;
    if u64::from(capacity) < size {
        return Ok(size);
    }
    mem.store(ptr, &output).map_err(|_| ACCESS)?;
    Ok(if expanding { size } else { size - 1 })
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
    fn variaveis_por_processo_sem_herdar_dados_ou_tocar_area_protegida() {
        let mut mem = Space::create().unwrap();
        let plan = crate::pe_loader::parse(C_EXE).unwrap();
        mem.load_command(&plan, "A.exe", "").unwrap();
        assert_eq!(word(&mem, word(&mem, PEB + 0x20) + 0x80), VARS);
        mem.store(CMD_A, b"teste\0").unwrap();
        mem.store(CMD_W, &wide("Teste")).unwrap();
        let value = CMD_W + 64;
        mem.store(value, &wide("São Paulo")).unwrap();
        assert_eq!(
            variables(&mut mem, Api::EnvSetW as u64, CMD_W, value, 0),
            Ok(1)
        );
        let get = Api::EnvGetA as u64;
        assert_eq!(variables(&mut mem, get, CMD_A, PEB, 1), Ok(10));
        assert_eq!(variables(&mut mem, get, CMD_A, PEB, 10), Err(ACCESS));
        assert_eq!(variables(&mut mem, get, CMD_A, u64::MAX, 10), Err(ACCESS));
        assert_eq!(variables(&mut mem, get, CMD_A, 0, 0), Ok(10));
        assert_eq!(variables(&mut mem, get, CMD_A, value, 10), Ok(9));
        assert_eq!(mem.read(value, 10).unwrap(), ansi("São Paulo"));
        mem.load_command(&plan, "B.exe", "").unwrap();
        mem.store(CMD_A, b"teste\0").unwrap();
        assert_eq!(variables(&mut mem, get, CMD_A, value, 10), Err(MISSING));
    }

    #[test]
    fn ambiente_adulterado_e_expansao_limitada() {
        let mut mem = Space::create().unwrap();
        mem.load(&crate::pe_loader::parse(C_EXE).unwrap()).unwrap();
        for data in ["a=1\0A=2\0", "sem separador\0", "=invalido\0"] {
            mem.store(VARS, &wide(data)).unwrap();
            assert_eq!(environment(&mem), Err(INVALID));
        }
        mem.store(VARS, &[1; PAGE as usize]).unwrap();
        assert_eq!(environment(&mem), Err(INVALID));
        let entries = [(String::from("a"), String::from("%b%"))];
        assert_eq!(expand(&entries, "%A%/%c%/fim%").unwrap(), "%b%/%c%/fim%");
        assert_eq!(expand(&entries, &"%a%".repeat(700)), Err(LARGE));
    }

    #[test]
    fn ambiente_do_exe_em_c_com_espacos_e_argumentos() {
        let mut mem = Space::create().unwrap();
        let plan = crate::pe_loader::parse(C_EXE).unwrap();
        assert_eq!(plan.patches.iter().flatten().count(), 19);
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
