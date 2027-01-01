//! Plano de carga para PE32+ em modo usuário. O arquivo nunca fornece
//! ponteiros do kernel. A resolução de imports só produz identificadores Api.
#![forbid(unsafe_code)]

use crate::image::{Abi, Plan};

type Check<T> = Result<T, &'static str>;
const BOUNDS: &str = "PE truncado ou endereco invalido";
const BAD_IMPORT: &str = "importacao PE invalida";
const PAGE: u32 = 4096;
const MAX_SECTIONS: usize = 15; // Um segmento adicional para os cabeçalhos.

fn bytes<const N: usize>(src: &[u8], off: usize) -> Check<[u8; N]> {
    src.get(off..)
        .and_then(|tail| tail.first_chunk())
        .copied()
        .ok_or(BOUNDS)
}
fn word(src: &[u8], off: usize) -> Check<u16> {
    Ok(u16::from_le_bytes(bytes(src, off)?))
}
fn dword(src: &[u8], off: usize) -> Check<u32> {
    Ok(u32::from_le_bytes(bytes(src, off)?))
}
fn qword(src: &[u8], off: usize) -> Check<u64> {
    Ok(u64::from_le_bytes(bytes(src, off)?))
}
fn address(base: u64, rva: u32) -> Check<u64> {
    base.checked_add(u64::from(rva)).ok_or(BOUNDS)
}

// Somente bytes inicializados de seções de dados podem descrever imports.
#[derive(Clone, Copy, Default)]
struct Data<'a> {
    rva: u32,
    bytes: &'a [u8],
}

fn at<'a>(data: &[Data<'a>], rva: u32) -> Check<&'a [u8]> {
    data.iter()
        .find_map(|area| {
            let off = rva.checked_sub(area.rva)? as usize;
            area.bytes.get(off..).filter(|s| !s.is_empty())
        })
        .ok_or(BOUNDS)
}

fn name(src: &[u8]) -> Check<&[u8]> {
    let end = src
        .iter()
        .take(64)
        .position(|&v| v == 0)
        .ok_or(BAD_IMPORT)?;
    Ok(&src[..end])
}

fn imports(plan: &mut Plan<'_>, base: u64, dirs: &[u8], data: &[Data<'_>]) -> Check<()> {
    for (index, dir) in dirs.as_chunks::<8>().0.iter().enumerate() {
        if !matches!(index, 1 | 12) && *dir != [0; 8] {
            return Err("diretorio PE nao suportado");
        }
    }
    let table = dword(dirs, 8)?;
    let size = dword(dirs, 12)? as usize;
    let iat = dword(dirs, 96)?;
    let len = dword(dirs, 100)?;
    if (table, size, iat, len) == (0, 0, 0, 0) {
        return Ok(());
    }
    // Um descritor por biblioteca e um descritor final zerado.
    const MODULES: usize = crate::win_abi::MAX_DLL;
    if !(40..=(MODULES + 1) * 20).contains(&size)
        || !size.is_multiple_of(20)
        || !table.is_multiple_of(4)
        || !iat.is_multiple_of(8)
        || !len.is_multiple_of(8)
        || !(16..=(32 + MODULES as u32) * 8).contains(&len)
    {
        return Err(BAD_IMPORT);
    }
    let end = iat.checked_add(len).ok_or(BOUNDS)?;
    let slots = at(data, iat)?.get(..len as usize).ok_or(BOUNDS)?;
    // Nenhum metadado pode depender dos bytes que as correções irão substituir.
    let metadata = |rva: u32| {
        let tail = at(data, rva)?;
        if rva < iat {
            Ok(&tail[..tail.len().min((iat - rva) as usize)])
        } else if rva >= end {
            Ok(tail)
        } else {
            Err(BAD_IMPORT)
        }
    };
    let descriptors = metadata(table)?.get(..size).ok_or(BOUNDS)?;
    let (descriptors, terminator) = descriptors.split_at(size - 20);
    if terminator != [0; 20] {
        return Err(BAD_IMPORT);
    }
    let mut cursor = 0;
    let mut seen = [false; MODULES];
    for desc in descriptors.as_chunks::<20>().0 {
        let dll = name(metadata(dword(desc, 12)?)?)?;
        let module = if plan.abi == Abi::WinDriver {
            if dll.eq_ignore_ascii_case(b"ntoskrnl.exe") {
                0
            } else if dll.eq_ignore_ascii_case(b"hal.dll") {
                1
            } else {
                return Err(BAD_IMPORT);
            }
        } else {
            crate::win_abi::module(dll)?
        };
        let lookup = dword(desc, 0)?;
        if seen[module]
            || !lookup.is_multiple_of(8)
            || desc[4..12] != [0; 8]
            || dword(desc, 16)? != iat + cursor as u32
        {
            return Err(BAD_IMPORT);
        }
        seen[module] = true;
        let names = metadata(lookup)?;
        let start = cursor;
        loop {
            let value = qword(slots, cursor)?;
            if value != qword(names, cursor - start)? {
                return Err("IAT divergente da tabela de nomes");
            }
            let slot = iat + cursor as u32;
            cursor += 8;
            if value == 0 {
                if cursor == start + 8 {
                    return Err(BAD_IMPORT);
                }
                break;
            }
            // Cada elemento é um RVA de 32 bits, nunca um ordinal ou ponteiro.
            let symbol = u32::try_from(value).map_err(|_| BAD_IMPORT)?;
            if !symbol.is_multiple_of(2) {
                return Err(BAD_IMPORT);
            }
            let text = name(metadata(symbol)?.get(2..).ok_or(BOUNDS)?)?;
            let api = if plan.abi == Abi::WinDriver {
                crate::win_driver::resolve(module == 0, text)?
            } else {
                crate::win_abi::resolve(module, text)?
            };
            plan.patch(address(base, slot)?, api)?;
        }
    }
    if cursor != slots.len() {
        return Err("IAT com entradas excedentes");
    }
    Ok(())
}

pub fn parse(pe: &[u8]) -> Check<Plan<'_>> {
    parse_image(pe, Abi::Win64)
}

// Somente o binário compilado com o núcleo pode chegar ao perfil Native.
// Abertura de arquivo, inclusive renomeado como EXE, sempre usa parse().
pub fn included_driver(kind: crate::win_driver::Kind) -> Check<Plan<'static>> {
    parse_image(kind.binary(), Abi::WinDriver)
}

fn parse_image(pe: &[u8], abi: Abi) -> Check<Plan<'_>> {
    if !pe.starts_with(b"MZ") {
        return Err("assinatura DOS invalida");
    }
    let nt = dword(pe, 0x3c)? as usize;
    let coff = pe.get(nt..).ok_or(BOUNDS)?;
    let count = usize::from(word(coff, 6)?);
    if nt < 64
        || !nt.is_multiple_of(4)
        || !coff.starts_with(b"PE\0\0")
        || word(coff, 4)? != 0x8664
        || !(1..=MAX_SECTIONS).contains(&count)
        || qword(coff, 12)? != 0
        || word(coff, 20)? != 240
        || word(coff, 22)? & !0x21 != 2
    {
        return Err("esperado executavel PE AMD64");
    }
    let opt = coff.get(24..264).ok_or(BOUNDS)?;
    let base = qword(opt, 24)?;
    let align = dword(opt, 36)?;
    let image_size = dword(opt, 56)?;
    let header_size = dword(opt, 60)?;
    let end = 264 + 40 * count;
    if word(opt, 0)? != 0x20b
        || !base.is_multiple_of(65536)
        || dword(opt, 32)? != PAGE
        || !(512..=PAGE).contains(&align)
        || !align.is_power_of_two()
        || !header_size.is_multiple_of(align)
        || nt.checked_add(end).ok_or(BOUNDS)? > header_size as usize
        || !matches!(
            (abi, word(opt, 68)?),
            (Abi::Win64, 2 | 3) | (Abi::WinDriver, 1)
        )
        || word(opt, 70)? & !0x8160 != 0
        || dword(opt, 104)? != 0
        || dword(opt, 108)? != 16
    {
        return Err("cabecalho PE32+ invalido");
    }

    let mut plan = Plan::new(abi, address(base, dword(opt, 16)?)?);
    let mut raw = header_size as usize;
    let mut next = header_size.checked_next_multiple_of(PAGE).ok_or(BOUNDS)?;
    let mut data = [Data::default(); MAX_SECTIONS];
    let mut code = None;
    plan.segment(
        base,
        pe.get(..raw).ok_or(BOUNDS)?,
        u64::from(header_size),
        false,
        false,
    )?;
    for (i, section) in coff
        .get(264..end)
        .ok_or(BOUNDS)?
        .as_chunks::<40>()
        .0
        .iter()
        .enumerate()
    {
        let mem = dword(section, 8)?;
        let rva = dword(section, 12)?;
        let size = dword(section, 16)?;
        let offset = dword(section, 20)? as usize;
        let flags = dword(section, 36)?;
        let (writable, executable) = match flags {
            0x6000_0020 if size != 0 => (false, true),
            0x4000_0040 if size != 0 => (false, false),
            0xc000_0040 | 0xc000_00c0 => (true, false),
            0xc000_0080 if size == 0 => (true, false),
            _ => return Err("tipo ou permissoes da secao PE invalidos"),
        };
        if rva != next
            || mem == 0
            || !size.is_multiple_of(align)
            || size > mem.checked_next_multiple_of(align).ok_or(BOUNDS)?
            || offset != if size == 0 { 0 } else { raw }
            || section[24..36] != [0; 12]
        {
            return Err("layout de secao PE invalido");
        }
        next = rva
            .checked_add(mem)
            .and_then(|v| v.checked_next_multiple_of(PAGE))
            .ok_or(BOUNDS)?;
        let limit = raw.checked_add(size as usize).ok_or(BOUNDS)?;
        let stored = pe.get(raw..limit).ok_or(BOUNDS)?;
        raw = limit;
        // O alinhamento de arquivo não vira código. O plano preenche com
        // zeros a parte virtual que ultrapassa o conteúdo de arquivo.
        let content = &stored[..stored.len().min(mem as usize)];
        plan.segment(
            address(base, rva)?,
            content,
            u64::from(mem),
            writable,
            executable,
        )?;
        if executable {
            code.get_or_insert(rva);
        } else {
            data[i] = Data {
                rva,
                bytes: content,
            };
        }
    }
    if next != image_size || raw != pe.len() || code != Some(dword(opt, 20)?) {
        return Err("tamanho ou base de codigo PE inconsistente");
    }
    imports(&mut plan, base, &opt[112..], &data[..count])?;
    plan.finish()?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Api;

    const LEAF: &[u8] = include_bytes!("../tests/windows/normal.exe");
    const EXIT: &[u8] = include_bytes!("../tests/windows/prova.exe");
    const LOG: &[u8] = include_bytes!("../tests/windows/saida.exe");
    const GUI: &[u8] = include_bytes!("../tests/windows/janela.exe");
    const BASE: u64 = 0x1_4000_0000;

    fn put(pe: &mut [u8], off: usize, value: u32) {
        pe[off..off + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn importa_enderecos_das_quatro_provas() {
        for (pe, expected) in [
            (LEAF, [None, None]),
            (EXIT, [Some((BASE + 0x2038, Api::Exit)), None]),
            (
                LOG,
                [
                    Some((BASE + 0x2050, Api::Exit)),
                    Some((BASE + 0x2058, Api::Debug)),
                ],
            ),
            (
                GUI,
                [
                    Some((BASE + 0x2078, Api::Exit)),
                    Some((BASE + 0x2088, Api::Message)),
                ],
            ),
        ] {
            let plan = parse(pe).unwrap();
            assert_eq!(plan.abi, Abi::Win64);
            assert_eq!(plan.entry, BASE + 0x1000);
            assert_eq!(plan.patches[..2], expected);
            assert!(plan.patches[2..].iter().all(Option::is_none));
            let header = plan.segments[0].unwrap();
            assert_eq!(header.address, BASE);
            assert!(!header.write && !header.execute);
            let code = plan.segments[1].unwrap();
            assert!(code.execute && !code.write);
            assert_eq!(code.address, plan.entry);
            assert_eq!(code.data.len(), dword(pe, 0x188).unwrap() as usize);
            for size in 0..pe.len() {
                assert!(parse(&pe[..size]).is_err(), "prefixo de {size} bytes");
            }
        }
    }

    #[test]
    fn aceita_contratos_exatos_de_tres_bibliotecas() {
        let exe = include_bytes!("../tests/windows/abi/relogio.exe");
        let plan = parse(exe).unwrap();
        assert_eq!(plan.patches.iter().flatten().count(), 14);
        let mut invalid = exe.to_vec();
        let addr = invalid
            .windows(12)
            .position(|name| name == b"api-ms-win-c")
            .unwrap();
        invalid[addr] = b'z';
        assert!(parse(&invalid).is_err());
        for prefix in 0..exe.len() {
            assert!(parse(&exe[..prefix]).is_err());
        }
    }

    #[test]
    fn simbolos_de_console_e_processo() {
        // Acrescenta o nome na parte inicializada de .rdata da prova.
        for (symbol, api) in [
            ("GetStdHandle", Api::Handle),
            ("WriteFile", Api::Write),
            ("GetCurrentProcessId", Api::Pid),
        ] {
            let mut pe = EXIT.to_vec();
            put(&mut pe, 0x1b0, 0x90);
            put(&mut pe, 0x628, 0x2070);
            put(&mut pe, 0x638, 0x2070);
            pe[0x672..0x672 + symbol.len()].copy_from_slice(symbol.as_bytes());
            let plan = parse(&pe).unwrap();
            assert_eq!(plan.patches[0], Some((BASE + 0x2038, api)));
        }
    }

    #[test]
    fn separa_escrita_codigo_e_cauda_de_zeros() {
        let mut pe = EXIT.to_vec();
        pe.resize(0xa00, 0);
        pe[0x7e] = 4;
        put(&mut pe, 0x98, 0x400);
        put(&mut pe, 0x9c, 0x2000);
        put(&mut pe, 0xc8, 0x6000);
        let rw = 0x1d0;
        pe[rw..rw + 5].copy_from_slice(b".data");
        put(&mut pe, rw + 8, 0x300);
        put(&mut pe, rw + 12, 0x3000);
        put(&mut pe, rw + 16, 0x200);
        put(&mut pe, rw + 20, 0x800);
        put(&mut pe, rw + 36, 0xc000_0040);
        pe[0x800] = 42;
        let bss = rw + 40;
        pe[bss..bss + 4].copy_from_slice(b".bss");
        put(&mut pe, bss + 8, 0x2000);
        put(&mut pe, bss + 12, 0x4000);
        put(&mut pe, bss + 36, 0xc000_0080);
        let plan = parse(&pe).unwrap();
        let data = plan.segments[3].unwrap();
        assert!(data.write && !data.execute);
        assert_eq!(data.data, &pe[0x800..0xa00]);
        assert_eq!(data.end, BASE + 0x3300);
        let zeros = plan.segments[4].unwrap();
        assert!(zeros.write && !zeros.execute && zeros.data.is_empty());
        assert_eq!((zeros.address, zeros.end), (BASE + 0x4000, BASE + 0x6000));
        put(&mut pe, bss + 12, 0x3000);
        assert!(parse(&pe).is_err());
    }

    #[test]
    fn recusa_cabecalhos_paginas_e_permissoes_invalidos() {
        for (off, value) in [
            (0x3c, u32::MAX),
            (0x7c, 0x0002_014c),
            (0x8c, 0x2022_00f0),
            (0xa0, 0x2000),
            (0xa0, 0x1012),
            (0xa8, 0x4000_0001),
            (0xac, u32::MAX),
            (0xb4, 0),
            (0xc8, 0x2000),
            (0xcc, 0x100),
            (0x148, 0x2070),
            (0x188, u32::MAX),
            (0x194, 0),
            (0x1a4, 0xe000_0020),
            (0x1b4, 0x1000),
            (0x1bc, 0x400),
            (0x1cc, 0x6000_0020),
        ] {
            let mut pe = EXIT.to_vec();
            put(&mut pe, off, value);
            assert!(parse(&pe).is_err(), "campo em {off:#x}");
        }
    }

    #[test]
    fn rejeita_importacoes_malformadas_ou_desconhecidas() {
        for (off, value) in [
            (0x108, 0x1000),
            (0x10c, 20),
            (0x160, 0xffff_fff8),
            (0x164, 24),
            (0x600, 0x2038),
            (0x600, 0x1000),
            (0x610, 0x2039),
            (0x614, 1),
            (0x638, 0x2050),
            (0x640, 1),
            (0x64a, 0),
            (0x656, 0),
            (0x65f, u32::MAX),
        ] {
            let mut pe = EXIT.to_vec();
            put(&mut pe, off, value);
            assert!(parse(&pe).is_err(), "campo em {off:#x}");
        }
        let mut pe = EXIT.to_vec();
        pe[0x62f] = 0x80;
        pe[0x63f] = 0x80;
        assert!(parse(&pe).is_err());
        let mut pe = GUI.to_vec();
        put(&mut pe, 0x63c, 0x20b4); // USER32.dll substituída por KERNEL32.dll.
        assert!(parse(&pe).is_err());
    }
}
