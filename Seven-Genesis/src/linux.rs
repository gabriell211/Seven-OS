//! Perfil experimental de ELF64. Os bytes do convidado são apenas dados.
//! Nenhum endereço do arquivo é convertido em ponteiro nativo.
#![forbid(unsafe_code)]

#[cfg(test)]
pub const SAMPLE: &[u8] = include_bytes!("../tests/linux/prova.elf");

type Result<T> = core::result::Result<T, &'static str>;
const HEADERS: usize = 64 + 3 * 56;
const PAGE: u64 = 4096;

fn read<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N]> {
    bytes
        .get(at..)
        .and_then(|s| s.first_chunk())
        .copied()
        .ok_or("campo truncado")
}

fn short(bytes: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(read(bytes, at)?))
}

fn word(bytes: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(read(bytes, at)?))
}

#[derive(Clone, Copy)]
struct Segment<'a> {
    base: u64,
    data: &'a [u8],
}

impl<'a> Segment<'a> {
    fn load(elf: &'a [u8], header: &[u8], flags: u32, offset: u64) -> Result<Self> {
        let base = word(header, 16)?;
        let size = word(header, 32)?;
        // Cada PT_LOAD deste perfil ocupa no máximo uma página, sem BSS.
        if u32::from_le_bytes(read(header, 0)?) != 1
            || u32::from_le_bytes(read(header, 4)?) != flags
            || word(header, 8)? != offset
            || !(PAGE..(1 << 47)).contains(&base)
            || base % PAGE != 0
            || word(header, 24)? != base
            || !(1..=PAGE).contains(&size)
            || word(header, 40)? != size
            || word(header, 48)? != PAGE
        {
            return Err("segmento ELF incompatível");
        }
        let data = elf
            .get(offset as usize..(offset + size) as usize)
            .ok_or("segmento truncado")?;
        Ok(Self { base, data })
    }

    fn from(&self, address: u64) -> Result<&'a [u8]> {
        address
            .checked_sub(self.base)
            .and_then(|off| usize::try_from(off).ok())
            .and_then(|off| self.data.get(off..))
            .ok_or("endereço fora do segmento")
    }
}

// Perfil ET_EXEC sem seções, duas páginas virtuais ordenadas RX e R, pilha NX.
fn compact(elf: &[u8]) -> Result<(u64, Segment<'_>, Segment<'_>)> {
    if elf.len() < HEADERS
        || elf.len() > 2 * PAGE as usize
        || short(elf, 56)? != 3 // e_phnum
        || elf[58..64] != [0; 6]
    {
        return Err("perfil ELF64 incompatível");
    }
    let entry = word(elf, 24)?;
    let code = Segment::load(elf, &elf[64..120], 5, 0)?;
    let data = Segment::load(elf, &elf[120..176], 4, PAGE)?;
    let stack = &elf[176..HEADERS];
    if u32::from_le_bytes(read(stack, 0)?) != 0x6474_e551
        || u32::from_le_bytes(read(stack, 4)?) != 6
        || stack[8..48] != [0; 40]
        || word(stack, 48)? != 8
        || data.base <= code.base
        || entry < code.base + HEADERS as u64
        || code.from(entry)?.is_empty()
        || PAGE as usize + data.data.len() != elf.len()
    {
        return Err("layout ELF inválido");
    }
    Ok((entry, code, data))
}

fn dword(bytes: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(read(bytes, offset)?))
}

fn range(bytes: &[u8], offset: u64, size: u64) -> Result<&[u8]> {
    let off = usize::try_from(offset).map_err(|_| "deslocamento inválido")?;
    let len = usize::try_from(size).map_err(|_| "tamanho inválido")?;
    bytes
        .get(off..)
        .and_then(|s| s.get(..len))
        .ok_or("intervalo ELF truncado")
}

struct Image<'a> {
    entry: u64,
    code: Segment<'a>,
    readable: [Option<Segment<'a>>; 8],
}

impl<'a> Image<'a> {
    fn output(&self, address: u64, len: u64) -> Result<&'a [u8]> {
        self.readable
            .iter()
            .flatten()
            .find_map(|segment| segment.from(address).ok()?.get(..len as usize))
            .ok_or("write excede o segmento")
    }
}

fn parse(elf: &[u8]) -> Result<Image<'_>> {
    if elf.len() < 64 || elf.len() > 128 * 1024
        || &elf[..16] != b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0"
        || short(elf, 16)? != 2 // ET_EXEC
        || short(elf, 18)? != 62 // EM_X86_64
        || dword(elf, 20)? != 1
        || word(elf, 32)? != 64
        || dword(elf, 48)? != 0
        || short(elf, 52)? != 64
        || short(elf, 54)? != 56
    {
        return Err("perfil ELF64 incompatível");
    }
    let mut readable = [None; 8];
    let section_offset = word(elf, 40)?;
    if section_offset == 0 {
        let (entry, code, data) = compact(elf)?;
        readable[0] = Some(data);
        return Ok(Image {
            entry,
            code,
            readable,
        });
    }

    let phnum = short(elf, 56)? as u64;
    let shnum = short(elf, 60)? as u64;
    let strtab = short(elf, 62)? as u64;
    let header_end = 64 + phnum * 56;
    if !(1..=9).contains(&phnum)
        || !(2..=64).contains(&shnum)
        || short(elf, 58)? != 64
        || !(1..shnum).contains(&strtab)
        || section_offset < header_end
        || !section_offset.is_multiple_of(8)
        || section_offset.checked_add(shnum * 64) != Some(elf.len() as u64)
    {
        return Err("tabelas ELF inválidas");
    }
    let body = &elf[..section_offset as usize];
    let headers = range(body, 64, phnum * 56)?;
    let sections = &elf[section_offset as usize..];
    let strings = range(sections, strtab * 64, 64)?;
    let names = range(body, word(strings, 24)?, word(strings, 32)?)?;
    if sections[..64] != [0; 64]
        || dword(strings, 4)? != 3
        || names.first() != Some(&0)
        || names.last() != Some(&0)
    {
        return Err("índice de seções inválido");
    }

    // O perfil não usa mapeamentos sobrepostos, BSS, intérprete nem relocação.
    let mut load_count = 0;
    let mut last_addr = 0;
    let mut last_file = 0;
    let mut stack = false;
    for header in headers.as_chunks::<56>().0 {
        let flags = dword(header, 4)?;
        let align = word(header, 48)?;
        match dword(header, 0)? {
            0x6474_e551
                if !stack
                    && flags == 6
                    && header[8..48] == [0; 40]
                    && matches!(align, 0 | 8 | 16) =>
            {
                stack = true;
                continue;
            }
            1 if load_count < 8 && matches!(flags, 4..=6) => {}
            _ => return Err("segmento ou permissões fora do perfil"),
        }
        let offset = word(header, 8)?;
        let base = word(header, 16)?;
        let size = word(header, 32)?;
        let data = range(body, offset, size)?;
        if data.is_empty()
            || base < PAGE
            || base >= (1 << 47) - size
            || base < last_addr
            || offset < last_file
            || word(header, 24)? != base
            || word(header, 40)? != size
            || !align.is_power_of_two()
            || !(PAGE..=0x20_0000).contains(&align)
            || (offset % align) != (base % align)
        {
            return Err("layout PT_LOAD inválido");
        }
        last_addr = (base + size).next_multiple_of(PAGE);
        last_file = offset + size;
        readable[load_count] = Some(Segment { base, data });
        load_count += 1;
    }
    let entry = word(elf, 24)?;
    let mut code = None;
    for section in sections[64..].as_chunks::<64>().0 {
        let name = dword(section, 0)? as usize;
        let kind = dword(section, 4)?;
        let flags = word(section, 8)?;
        let base = word(section, 16)?;
        let offset = word(section, 24)?;
        let size = word(section, 32)?;
        let align = word(section, 48)?;
        let data = range(body, offset, size)?;
        if name >= names.len()
            || offset < header_end
            || (align != 0 && (!align.is_power_of_two() || !offset.is_multiple_of(align)))
            || dword(section, 40)? as u64 >= shnum
        {
            return Err("cabeçalho de seção inválido");
        }
        if flags == 0 && base == 0 && matches!(kind, 1..=3) {
            continue; // Símbolos, texto de depuração e nomes não são executados.
        }
        if kind != 1 || !matches!(flags, 2 | 3 | 6) {
            return Err("seção fora do perfil");
        }
        // SHF_ALLOC precisa corresponder ao mesmo intervalo de arquivo e memória.
        let mut mapped = false;
        for ph in headers.as_chunks::<56>().0 {
            if dword(ph, 0)? != 1 {
                continue;
            }
            let Some(delta) = base.checked_sub(word(ph, 16)?) else {
                continue;
            };
            if delta <= offset
                && offset - delta == word(ph, 8)?
                && delta + size <= word(ph, 32)?
                && (flags & 1 == 0 || dword(ph, 4)? == 6)
                && (flags & 4 == 0 || dword(ph, 4)? == 5)
            {
                mapped = true;
                break;
            }
        }
        if !mapped {
            return Err("seção sem segmento correspondente");
        }
        if flags == 6 && entry >= base && entry - base < size {
            if code.is_some() {
                return Err("entrada ELF ambígua");
            }
            code = Some(Segment { base, data });
        }
    }
    Ok(Image {
        entry,
        code: code.ok_or("entrada fora do código")?,
        readable,
    })
}

// Somente RAX, RDX, RSI e RDI. MOV é limitado a registradores. LEA
// calcula base + deslocamento sem acessar a memória do endereço calculado.
fn transfer(op: &[u8], regs: &[Option<u64>; 8]) -> Result<(u8, u64, u64)> {
    let (instruction, prefix) = match op {
        [0x48, body @ ..] => (body, 1),
        _ => (op, 0),
    };
    let [opcode, modrm] = read(instruction, 0)?;
    let reg = (modrm >> 3) & 7;
    let base = modrm & 7;
    if !matches!(reg, 0 | 2 | 6 | 7) || !matches!(base, 0 | 2 | 6 | 7) {
        return Err("registrador fora do perfil");
    }
    let (dest, source, displacement, length) = match (opcode, modrm >> 6) {
        (0x89, 3) => (base, reg, 0, 2),
        (0x8b, 3) => (reg, base, 0, 2),
        (0x8d, 0) => (reg, base, 0, 2),
        (0x8d, 1) => (reg, base, read::<1>(instruction, 2)?[0] as i8 as i64, 3),
        (0x8d, 2) => (reg, base, dword(instruction, 2)? as i32 as i64, 6),
        _ => return Err("modo de endereçamento incompatível"),
    };
    let source = regs[source as usize].ok_or("registrador indefinido")?;
    let value = source.wrapping_add_signed(displacement);
    // Uma escrita no registrador de 32 bits zera a metade superior.
    let result = if prefix == 0 {
        value as u32 as u64
    } else {
        value
    };
    Ok((dest, result, length + prefix))
}

// x86-64 em linha reta. Registradores começam indefinidos. Nenhuma instrução
// transfere o controle do processador real para um endereço do programa.
fn execute_raw(elf: &[u8]) -> Result<(i32, Option<&[u8]>)> {
    let image = parse(elf)?;
    let mut pc = image.entry;
    let mut regs = [None; 8];
    let mut stdout = None;
    for _ in 0..32 {
        let op = image.code.from(pc)?;
        let (register, value, length) = match op {
            [reg @ (0xb8 | 0xba | 0xbe | 0xbf), ..] => (reg & 7, dword(op, 1)? as u64, 5),
            [0x48, reg @ (0xb8 | 0xba | 0xbe | 0xbf), ..] => (reg & 7, word(op, 2)?, 10),
            [0x48, 0xc7, reg @ (0xc0 | 0xc2 | 0xc6 | 0xc7), ..] => {
                (reg & 7, dword(op, 3)? as i32 as i64 as u64, 7)
            }
            [0x31 | 0x33, reg @ (0xc0 | 0xd2 | 0xf6 | 0xff), ..] => (reg & 7, 0, 2),
            [0x48, 0x31 | 0x33, reg @ (0xc0 | 0xd2 | 0xf6 | 0xff), ..] => (reg & 7, 0, 3),
            [0x48, 0x8d, 0x35, ..] => {
                let disp = dword(op, 3)? as i32;
                let address = (pc + 7)
                    .checked_add_signed(i64::from(disp))
                    .ok_or("endereço inválido")?;
                (6, address, 7)
            }
            [0x89 | 0x8b | 0x8d, ..] | [0x48, 0x89 | 0x8b | 0x8d, ..] => transfer(op, &regs)?,
            [0x0f, 0x05, ..] => match (regs[0], regs[7], regs[6], regs[2]) {
                (Some(1), Some(1), Some(ptr), Some(len @ 1..=64)) if stdout.is_none() => {
                    stdout = Some(image.output(ptr, len)?);
                    (0, len, 2)
                }
                (Some(60), Some(status), _, _) => return Ok(((status & 255) as i32, stdout)),
                _ => return Err("chamada Linux incompatível"),
            },
            _ => return Err("instrução x86-64 incompatível"),
        };
        regs[register as usize] = Some(value);
        pc += length;
    }
    Err("limite de instruções")
}

pub fn execute(elf: &[u8]) -> Result<(i32, Option<&[u8]>)> {
    let (status, out) = execute_raw(elf)?;
    Ok((status, out.map(|s| s.strip_suffix(b"\n").unwrap_or(s))))
}

#[cfg(test)]
fn interpret(elf: &[u8]) -> Result<(&[u8], i32)> {
    let (status, output) = execute_raw(elf)?;
    Ok((output.ok_or("exit sem write")?, status))
}

/// A prova exige a saída exata da amostra e devolve o status de saída interpretado.
#[cfg(test)]
pub fn run(elf: &[u8]) -> core::result::Result<i32, &'static str> {
    let (out, status) = interpret(elf)?;
    if out != b"Seven Genesis\n" {
        return Err("saída Linux divergente");
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONSOLE: &[u8] = include_bytes!("../tests/linux/console.elf");
    const NORMAL: &[u8] = include_bytes!("../tests/linux/normal.elf");

    #[test]
    fn elf_c_usa_o_numero_escrito_para_calcular_exit() {
        assert_eq!(execute(CONSOLE), Ok((73, Some(b"Genesis em C".as_slice()))));
        let mut elf = CONSOLE.to_vec();
        // GCC 14.2.0. Tamanho de write em EDX. Alterar o tamanho muda
        // tanto os bytes de stdout quanto o status computado pelo código C.
        elf[0x100b] = 7;
        assert_eq!(execute(&elf), Ok((67, Some(b"Genesis".as_slice()))));
        elf[0x1017] = 0xfe; // LEA com deslocamento negativo, 7 - 2.
        assert_eq!(execute(&elf), Ok((5, Some(b"Genesis".as_slice()))));
    }

    #[test]
    fn recusa_codigo_c_truncado_escrita_fora_da_faixa_e_mov_em_memoria() {
        for n in 0..CONSOLE.len() {
            assert!(execute(&CONSOLE[..n]).is_err(), "{n}");
        }
        for (at, byte) in [
            (0x100b, 15),
            (0x1011, 0x07),
            (0x1011, 0xd8),
            (0x1016, 0x7c),
            (0x1016, 0xf8),
        ] {
            let mut elf = CONSOLE.to_vec();
            elf[at] = byte;
            assert!(execute(&elf).is_err(), "{at:x} {byte:x}");
        }
    }

    #[test]
    fn transferencia_de_registradores_respeita_largura_sinal_e_limites() {
        let mut regs = [None; 8];
        assert!(transfer(&[0x48, 0x89, 0xc7], &regs).is_err());
        regs[0] = Some(0x1_0000_0001);
        assert_eq!(transfer(&[0x89, 0xc7], &regs), Ok((7, 1, 2)));
        assert_eq!(
            transfer(&[0x48, 0x8b, 0xf8], &regs),
            Ok((7, 0x1_0000_0001, 3))
        );
        assert_eq!(
            transfer(&[0x8d, 0xb8, 0xfe, 0xff, 0xff, 0xff], &regs),
            Ok((7, u32::MAX as u64, 6))
        );
        assert!(transfer(&[0x8d, 0xb8, 0], &regs).is_err());
        assert!(transfer(&[0x48, 0x8d, 0x78], &regs).is_err());
    }

    #[test]
    fn elf_estatico_do_linker_padrao() {
        assert_eq!(execute(NORMAL), Ok((7, Some(b"Outro ELF".as_slice()))));
        let mut modified = NORMAL.to_vec();
        modified[0x2000..0x2009].copy_from_slice(b"Ola mundo");
        modified[0x1028] = 123;
        assert_eq!(execute(&modified), Ok((123, Some(b"Ola mundo".as_slice()))));
        // mov $60,%eax; xor %edi,%edi; syscall
        modified[0x1000..0x1009].copy_from_slice(&[0xb8, 60, 0, 0, 0, 0x31, 0xff, 0xf, 5]);
        assert_eq!(execute(&modified), Ok((0, None)));
        modified[0x1005..0x1007].copy_from_slice(&[0x0f, 5]);
        assert!(execute(&modified).is_err()); // EDI não inicializado
    }

    #[test]
    fn elf_normal_truncado_ou_inconsistente() {
        for n in 0..NORMAL.len() {
            assert!(execute(&NORMAL[..n]).is_err(), "{n}");
        }
        let mut elf = NORMAL.to_vec();
        let table = word(NORMAL, 40).unwrap() as usize;
        for i in [
            16,
            24,
            40,
            56,
            58,
            60,
            62,
            64,
            68,
            88,
            120,
            124,
            128,
            136,
            152,
            160,
            168,
            176,
            236,
            table,
            table + 64,
            table + 68,
            table + 72,
            table + 80,
            table + 88,
            table + 96,
            table + 112,
            0x1000,
            0x1011,
            0x1018,
        ] {
            elf[i] ^= 0xff;
            assert!(execute(&elf).is_err(), "posição {i:#x}");
            elf[i] = NORMAL[i];
        }
        for (offset, value) in [(120, 2), (120, 3), (124, 7), (236, 7), (0x1018, 65)] {
            elf[offset] = value;
            assert!(execute(&elf).is_err(), "posição {offset:#x}");
            elf[offset] = NORMAL[offset];
        }
    }

    #[test]
    fn reproduz_write_e_exit() {
        assert_eq!(run(SAMPLE), Ok(42));
        let mut other = SAMPLE.to_vec();
        other[HEADERS + 30] = 77;
        assert_eq!(run(&other), Ok(77));
        other[PAGE as usize] = b'X';
        assert_eq!(interpret(&other), Ok((&b"Xeven Genesis\n"[..], 77)));
        assert!(run(&other).is_err());
    }

    #[test]
    fn recusa_todos_os_prefixos_incompletos() {
        for end in 0..SAMPLE.len() {
            assert!(run(&SAMPLE[..end]).is_err(), "{end}");
        }
    }

    #[test]
    fn recusa_layout_permissoes_e_enderecos_invalidos() {
        for index in [
            0, 4, 5, 18, 24, 32, 56, 64, 68, 72, 80, 96, 104, 112, 124, 128, 152, 180,
        ] {
            let mut other = SAMPLE.to_vec();
            other[index] = 0xff;
            assert!(run(&other).is_err(), "{index}");
        }
        let mut other = SAMPLE.to_vec();
        other[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(run(&other).is_err());
        other[24..32].copy_from_slice(&0x401000u64.to_le_bytes());
        assert!(run(&other).is_err());
    }

    #[test]
    fn respeita_fim_do_codigo_e_limite_de_passos() {
        let mut other = SAMPLE.to_vec();
        for size in [HEADERS + 3, HEADERS + 160] {
            for offset in [96, 104] {
                other[offset..offset + 8].copy_from_slice(&(size as u64).to_le_bytes());
            }
            if size == HEADERS + 3 {
                assert_eq!(run(&other), Err("campo truncado"));
            } else {
                for mov in other[HEADERS..size].as_chunks_mut::<5>().0 {
                    mov.copy_from_slice(&[0xb8, 1, 0, 0, 0]);
                }
                assert_eq!(run(&other), Err("limite de instruções"));
            }
        }
    }

    #[test]
    fn recusa_operacao_desconhecida_e_write_fora_dos_limites() {
        for (offset, value) in [
            (0, 0x90),
            (1, 9),
            (6, 2),
            (13, 255),
            (18, 15),
            (18, 65),
            (25, 0),
        ] {
            let mut other = SAMPLE.to_vec();
            other[HEADERS + offset] = value;
            assert!(run(&other).is_err(), "{offset}");
        }
    }
}
