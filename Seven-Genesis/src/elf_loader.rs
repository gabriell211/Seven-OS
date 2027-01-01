//! Plano de carga para ELF64 estático em modo usuário. Apenas PT_LOAD
//! fornece bytes e permissões. Nenhum endereço do arquivo vira ponteiro.
#![forbid(unsafe_code)]

use crate::image::{Abi, Plan, PAGE};

const ELF_SIZE: u64 = 64;
const PH_SIZE: u64 = 56;
const SH_SIZE: u64 = 64;

fn span(bytes: &[u8], offset: u64, size: u64) -> Result<&[u8], &'static str> {
    let end = offset.checked_add(size).ok_or("intervalo ELF excedido")?;
    if end > bytes.len() as u64 {
        return Err("dados ELF truncados");
    }
    Ok(&bytes[offset as usize..end as usize])
}

// Chamadas com posições fixas em registros já conferidos por span().
fn half(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from(half(b, i)) | (u32::from(half(b, i + 2)) << 16)
}
fn wide(b: &[u8], i: usize) -> u64 {
    u64::from(word(b, i)) | (u64::from(word(b, i + 4)) << 32)
}

const LOAD: u32 = 1;
const DYNAMIC: u32 = 2;
const NOTE: u32 = 4;
const PHDR: u32 = 6;
const TLS: u32 = 7;
const EH_FRAME: u32 = 0x6474_e550;
const STACK: u32 = 0x6474_e551;
const RELRO: u32 = 0x6474_e552;
const PROPERTY: u32 = 0x6474_e553;
type Check<T> = Result<T, &'static str>;

#[derive(Copy, Clone)]
struct Header {
    kind: u32,
    flags: u32,
    offset: u64,
    address: u64,
    filesz: u64,
    memsz: u64,
    align: u64,
}
impl Header {
    fn new(ph: &[u8]) -> Self {
        Self {
            kind: word(ph, 0),
            flags: word(ph, 4),
            offset: wide(ph, 8),
            address: wide(ph, 16),
            filesz: wide(ph, 32),
            memsz: wide(ph, 40),
            align: wide(ph, 48),
        }
    }
    // A faixa de memória e a de arquivo precisam vir do mesmo segmento.
    // Nenhum byte de preenchimento de página vira dado declarado no ELF.
    fn contains(self, addr: u64, memsz: u64, offset: u64, filesz: u64) -> bool {
        let Some(delta) = addr.checked_sub(self.address) else {
            return false;
        };
        delta <= self.memsz
            && memsz <= self.memsz - delta
            && filesz <= memsz
            && (filesz == 0
                || (delta <= self.filesz
                    && filesz <= self.filesz - delta
                    && offset.checked_sub(self.offset) == Some(delta)))
    }
    fn covers(self, part: Self) -> bool {
        self.kind == LOAD && self.contains(part.address, part.memsz, part.offset, part.filesz)
    }
}

fn notes(mut data: &[u8], property: bool) -> Check<()> {
    if data.is_empty() {
        return Err("PT_NOTE vazio");
    }
    while !data.is_empty() {
        let head = span(data, 0, 12)?;
        let name = u64::from(word(head, 0));
        let size = u64::from(word(head, 4));
        let desc = 12 + name.next_multiple_of(4);
        let end = desc + size.next_multiple_of(4);
        let record = span(data, 0, end)?;
        if property {
            if name != 4
                || &record[12..16] != b"GNU\0"
                || word(head, 8) != 5
                || size == 0
                || !size.is_multiple_of(8)
                || end as usize != data.len()
            {
                return Err("PT_GNU_PROPERTY inválido");
            }
            let mut items = &record[16..];
            while !items.is_empty() {
                let h = span(items, 0, 8)?;
                let bytes = u64::from(word(h, 4)).next_multiple_of(8);
                let item = span(items, 0, 8 + bytes)?;
                items = &items[item.len()..];
            }
        }
        data = &data[record.len()..];
    }
    Ok(())
}

const PIE_BASE: u64 = 0x400000;
const BAD_DYN: &str = "PIE exige carregador ou contrato dinâmico incompatível";
const BAD_RELOC: &str = "Realocação ELF fora de dados graváveis";
const DT_RELA: usize = 7;
const DT_RELASZ: usize = 8;
const DT_RELAENT: usize = 9;
const DT_RELRSZ: usize = 35;
const DT_RELR: usize = 36;
const DT_RELRENT: usize = 37;

// PIE estático com autorrealocação pela biblioteca incorporada no programa.
// Nenhum caminho de pesquisa de biblioteca ou símbolo externo é aceito.
struct Pie {
    header: Header,
    tags: [Option<u64>; 38],
}
impl Pie {
    fn read(h: Header, data: &[u8]) -> Check<Self> {
        let mut tags = [None; 38];
        let mut done = false;
        let mut flags = None;
        let mut count = None;
        let mut gnu_hash = None;
        for pair in data.as_chunks::<16>().0 {
            let (tag, value) = (wide(pair, 0), wide(pair, 8));
            if tag == 0 && value == 0 {
                done = true;
                continue;
            }
            let slot = match tag {
                4..=13 | 21 | 25..=28 | 30 | 32..=33 | 35..=37 => &mut tags[tag as usize],
                0x6fff_fef5 => &mut gnu_hash,
                0x6fff_fff9 => &mut count,
                0x6fff_fffb => &mut flags,
                _ => return Err(BAD_DYN),
            };
            if done || slot.replace(value).is_some() {
                return Err(BAD_DYN);
            }
        }
        // DT_FLAGS_1 exige DF_1_PIE. Aceitar também DF_1_NOW e DF_BIND_NOW.
        if !done
            || !matches!(flags, Some(0x0800_0000 | 0x0800_0001))
            || tags[30].unwrap_or(0) & !8 != 0
            || tags[21].unwrap_or(0) != 0
            || count.unwrap_or(0) > tags[DT_RELASZ].unwrap_or(0) / 24
            || tags[10] != Some(1)
            || tags[11] != Some(24)
        {
            return Err(BAD_DYN);
        }
        Ok(Self { header: h, tags })
    }
    fn check(&self, plan: &Plan<'_>) -> Check<()> {
        // Tabelas de relocação e nomes têm de permanecer fora dos dados mutáveis.
        let original = |raw: u64, n: u64| {
            let addr = PIE_BASE.checked_add(raw).ok_or(BAD_DYN)?;
            for s in plan
                .segments
                .iter()
                .flatten()
                .filter(|s| !s.write && !s.execute)
            {
                if let Some(delta) = addr.checked_sub(s.address) {
                    if let Ok(bytes) = span(s.data, delta, n) {
                        return Ok(bytes);
                    }
                }
            }
            Err(BAD_DYN)
        };
        let tags = &self.tags;
        if original(tags[5].ok_or(BAD_DYN)?, 1)? != [0]
            || original(tags[6].ok_or(BAD_DYN)?, 24)? != [0; 24]
        {
            return Err(BAD_DYN);
        }
        for entry in [12, 13].into_iter().filter_map(|idx| tags[idx]) {
            let address = PIE_BASE.checked_add(entry).ok_or(BAD_DYN)?;
            if !plan.segments.iter().flatten().any(|s| {
                s.execute && (s.address..s.address + s.data.len() as u64).contains(&address)
            }) {
                return Err(BAD_DYN);
            }
        }
        for (array, size) in [(25, 27), (26, 28), (32, 33)] {
            if let (Some(raw), Some(n)) = (tags[array], tags[size]) {
                let addr = PIE_BASE.checked_add(raw).ok_or(BAD_DYN)?;
                if !addr.is_multiple_of(8)
                    || !n.is_multiple_of(8)
                    || n > 65536
                    || !plan
                        .segments
                        .iter()
                        .flatten()
                        .any(|s| s.write && addr >= s.address && addr <= s.end && n <= s.end - addr)
                {
                    return Err(BAD_DYN);
                }
            } else if tags[array].is_some() || tags[size].is_some() {
                return Err(BAD_DYN);
            }
        }

        // Uma codificação não vazia por vez. Cada palavra é validada em
        // ordem, sem escrever nos dados, sem repetir alvos nem tocar o PT_DYNAMIC.
        let mut next = 0u64;
        let mut target = |raw: u64| -> Check<()> {
            let addr = PIE_BASE.checked_add(raw).ok_or(BAD_RELOC)?;
            if raw < next
                || !raw.is_multiple_of(8)
                || !plan
                    .segments
                    .iter()
                    .flatten()
                    .any(|s| s.write && addr >= s.address && addr <= s.end - 8)
                || (raw < self.header.address + self.header.memsz && raw + 8 > self.header.address)
            {
                return Err(BAD_RELOC);
            }
            next = raw + 8;
            Ok(())
        };
        if tags[DT_RELASZ].unwrap_or(0) > 0 && tags[DT_RELRSZ].unwrap_or(0) > 0 {
            return Err(BAD_DYN);
        }
        for (ptr, len, ent, width) in [
            (DT_RELA, DT_RELASZ, DT_RELAENT, 24),
            (DT_RELR, DT_RELRSZ, DT_RELRENT, 8),
        ] {
            if tags[ptr].is_none() && tags[ent].is_none() && tags[len].is_none() {
                continue;
            }
            let raw = tags[ptr].ok_or(BAD_DYN)?;
            let size = tags[len].ok_or(BAD_DYN)?;
            if tags[ent] != Some(width)
                || !size.is_multiple_of(width)
                || !raw.is_multiple_of(8)
                || size > 512 * 1024
            {
                return Err(BAD_DYN);
            }
            if size == 0 {
                continue;
            }
            let mut cursor = None;
            for item in original(raw, size)?.chunks_exact(width as usize) {
                let value = wide(item, 0);
                if ptr == DT_RELA {
                    // R_X86_64_RELATIVE com índice de símbolo zero.
                    if wide(item, 8) != 8 {
                        return Err(BAD_RELOC);
                    }
                    target(value)?;
                } else if value & 1 == 0 {
                    target(value)?;
                    cursor = Some(value + 8);
                } else {
                    let start = cursor.ok_or(BAD_RELOC)?;
                    for bit in 1..64 {
                        if value & (1u64 << bit) != 0 {
                            target(start + 8 * (bit - 1))?;
                        }
                    }
                    cursor = Some(start + 63 * 8);
                }
            }
        }
        Ok(())
    }

    fn section(&self, sh: &[u8]) -> bool {
        let (addr, bytes, width) = (wide(sh, 16), wide(sh, 32), wide(sh, 56));
        match word(sh, 4) {
            6 => {
                addr == self.header.address
                    && wide(sh, 24) == self.header.offset
                    && bytes == self.header.filesz
                    && width == 16
            }
            11 => Some(addr) == self.tags[6] && bytes == 24 && width == 24,
            4 => {
                width == 24
                    && Some(bytes) == self.tags[DT_RELASZ]
                    && (bytes == 0 || Some(addr) == self.tags[DT_RELA])
            }
            19 => {
                width == 8
                    && Some(bytes) == self.tags[DT_RELRSZ]
                    && (bytes == 0 || Some(addr) == self.tags[DT_RELR])
            }
            _ => false,
        }
    }
}

// Seções são opcionais. Não usamos a tabela para criar mapeamentos.
fn sections(
    elf: &[u8],
    phoff: u64,
    phsize: u64,
    tls: Option<Header>,
    pie: Option<&Pie>,
) -> Check<()> {
    let offset = wide(elf, 40);
    let count = u64::from(half(elf, 60));
    let names = u64::from(half(elf, 62));
    if offset == 0 && count == 0 && names == 0 && matches!(half(elf, 58), 0 | 64) {
        return Ok(());
    }
    if offset < ELF_SIZE
        || !offset.is_multiple_of(8)
        || half(elf, 58) != 64
        || !(1..=4096).contains(&count)
        || names >= count
    {
        return Err("tabela de seções ELF inválida");
    }
    let size = count * SH_SIZE;
    let table = span(elf, offset, size)?;
    if (offset < phoff + phsize && phoff < offset + size) || table[..64] != [0; 64] {
        return Err("índice ELF inconsistente");
    }
    let mut name_count = 1;
    if names != 0 {
        let sh = span(table, names * SH_SIZE, SH_SIZE)?;
        let strings = span(elf, wide(sh, 24), wide(sh, 32))?;
        if word(sh, 4) != 3 || strings.first() != Some(&0) || strings.last() != Some(&0) {
            return Err("nomes de seções ELF inválidos");
        }
        name_count = strings.len();
    }
    for sh in table.as_chunks::<{ SH_SIZE as usize }>().0.iter().skip(1) {
        let kind = word(sh, 4);
        let flags = wide(sh, 8);
        let dynamic = matches!(kind, 6 | 11) || (flags & 2 != 0 && matches!(kind, 4 | 9 | 19));
        if word(sh, 0) as usize >= name_count || (dynamic && !pie.is_some_and(|p| p.section(sh))) {
            return Err("seção ELF incompatível");
        }
        if flags & 0x400 != 0 {
            let tls = tls.ok_or("Seção TLS sem segmento")?;
            let (addr, off, len) = (wide(sh, 16), wide(sh, 24), wide(sh, 32));
            if flags & 6 != 2
                || !matches!(kind, 1 | 8)
                || !tls.contains(addr, len, off, if kind == 8 { 0 } else { len })
                || (kind == 8 && addr - tls.address < tls.filesz)
            {
                return Err("Seção TLS fora do modelo");
            }
        }
        if kind != 8 {
            // SHT_NOBITS não consome bytes no arquivo.
            span(elf, wide(sh, 24), wide(sh, 32))?;
        }
    }
    Ok(())
}

pub fn parse(elf: &[u8]) -> Result<Plan<'_>, &'static str> {
    let head = span(elf, 0, ELF_SIZE)?;
    if &head[..7] != b"\x7fELF\x02\x01\x01"
        || !matches!(head[7], 0 | 3)
        || head[8..16] != [0; 8]
        || !matches!(half(head, 16), 2 | 3)
        || half(head, 18) != 62
        || word(head, 20) != 1
        || word(head, 48) != 0
        || half(head, 52) != 64
        || half(head, 54) != 56
    {
        return Err("esperado ELF64 x86-64 estático");
    }
    let phoff = wide(head, 32);
    let count = u64::from(half(head, 56));
    if phoff < ELF_SIZE || !phoff.is_multiple_of(8) || !(1..=64).contains(&count) {
        return Err("tabela de segmentos ELF inválida");
    }
    let phsize = count * PH_SIZE;
    let headers = span(elf, phoff, phsize)?;
    let pie = half(head, 16) == 3;
    let base = if pie { PIE_BASE } else { 0 };
    let mut dynamic = None;
    let mut plan = Plan::new(Abi::Linux, base.checked_add(wide(head, 24)).ok_or(BAD_DYN)?);
    let mut previous = None;
    let mut declared_phdr = None;
    let mut tls = None;
    let mut stack = false;
    let mut eh = false;
    let mut props = false;
    let mut relro = false;
    let entries = headers.as_chunks::<{ PH_SIZE as usize }>().0;
    let loads = || entries.iter().map(|ph| Header::new(ph));
    for ph in entries {
        let h = Header::new(ph);
        let Header {
            kind,
            flags,
            offset,
            address,
            filesz,
            memsz,
            align,
        } = h;
        let physical = wide(ph, 24);
        if (physical != 0 && physical != address)
            || (align > 1 && (!align.is_power_of_two() || offset % align != address % align))
            || base
                .checked_add(address)
                .and_then(|a| a.checked_add(memsz))
                .is_none()
            || filesz > memsz
        {
            return Err("endereço ou alinhamento ELF inválido");
        }
        let data = span(elf, offset, filesz)?;
        match kind {
            LOAD => {
                if !matches!(flags, 4..=6)
                    || offset % PAGE != address % PAGE
                    || (align > 1 && !base.is_multiple_of(align))
                    || previous.is_some_and(|last| address <= last)
                {
                    return Err("PT_LOAD incompatível");
                }
                plan.segment(base + address, data, memsz, flags & 2 != 0, flags & 1 != 0)?;
                previous = Some(address);
                // AT_PHDR também está disponível sem um PT_PHDR explícito.
                if offset <= phoff && phoff + phsize <= offset + filesz && plan.phdr.is_none() {
                    plan.phdr = Some((base + address + (phoff - offset), count as u16));
                }
            }
            DYNAMIC
                if pie
                    && dynamic.is_none()
                    && flags == 6
                    && filesz == memsz
                    && filesz.is_multiple_of(16)
                    && (16..=1024).contains(&filesz)
                    && address.is_multiple_of(8)
                    && loads().any(|s| s.flags == 6 && s.covers(h)) =>
            {
                dynamic = Some(Pie::read(h, data)?);
            }
            PHDR if previous.is_none()
                && declared_phdr.is_none()
                && flags == 4
                && offset == phoff
                && filesz == phsize
                && memsz == phsize =>
            {
                declared_phdr = Some(base + address);
            }
            NOTE | PROPERTY if flags == 4 && filesz == memsz => {
                if kind == PROPERTY {
                    if props
                        || align != 8
                        || !offset.is_multiple_of(8)
                        || !loads().any(|s| s.flags == 4 && s.covers(h))
                    {
                        return Err("Propriedade GNU sem mapeamento somente leitura");
                    }
                    props = true;
                }
                notes(data, kind == PROPERTY)?;
            }
            EH_FRAME
                if !eh
                    && flags == 4
                    && filesz == memsz
                    && memsz >= 4
                    && loads().any(|s| s.flags & 2 == 0 && s.covers(h)) =>
            {
                eh = true;
            }
            STACK
                if !stack
                    && flags == 6
                    && ph[8..40] == [0; 32]
                    && memsz <= crate::address::STACK_PAGES as u64 * PAGE =>
            {
                stack = true;
            }
            TLS if tls.is_none()
                && flags == 4
                && (1..=65536).contains(&memsz)
                && align <= 65536
                && loads().any(|s| s.flags & 1 == 0 && s.covers(h)) =>
            {
                tls = Some(h);
            }
            RELRO
                if !relro
                    && flags == 4
                    && memsz > 0
                    && loads().any(|s| s.flags == 6 && s.covers(h)) =>
            {
                let first = address & !(PAGE - 1);
                let limit = (address + memsz) & !(PAGE - 1);
                let range = (first < limit).then_some((base + first, base + limit));
                if pie {
                    plan.pie_relro = range;
                } else {
                    plan.relro = range;
                }
                relro = true;
            }
            _ => return Err("tipo de segmento ou permissão ELF sem suporte"),
        }
    }
    if declared_phdr.is_some_and(|p| plan.phdr.map(|(addr, _)| addr) != Some(p))
        || (tls.is_some() && plan.phdr.is_none())
    {
        return Err("PT_PHDR fora dos segmentos");
    }
    if pie {
        if plan.phdr.is_none() || plan.pie_relro.is_none() {
            return Err(BAD_DYN);
        }
        dynamic.as_ref().ok_or(BAD_DYN)?.check(&plan)?;
    }
    sections(elf, phoff, phsize, tls, dynamic.as_ref())?;
    plan.finish()?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::parse;
    const SAMPLE: &[u8] = include_bytes!("../tests/linux/prova.elf");
    const RX: usize = 64;
    const DATA: usize = 64 + 56;
    const STACK: usize = 64 + 2 * 56;

    fn put(b: &mut [u8], i: usize, n: u64) {
        b[i..i + 8].copy_from_slice(&n.to_le_bytes());
    }

    #[test]
    fn arquivos_reais_e_todos_os_prefixos_truncados() {
        for elf in [
            SAMPLE,
            include_bytes!("../tests/linux/saida.elf"),
            include_bytes!("../tests/linux/normal.elf"),
            include_bytes!("../tests/linux/console.elf"),
        ] {
            assert!(parse(elf).is_ok());
            for i in 0..elf.len() {
                assert!(
                    parse(&elf[..i]).is_err(),
                    "aceitou {i} de {} bytes",
                    elf.len()
                );
            }
        }
    }

    #[test]
    fn segmento_com_deslocamento_bss_e_varias_paginas() {
        let mut b = SAMPLE.to_vec();
        b[7] = 3;
        b[DATA + 4] = 6;
        put(&mut b, DATA + 8, 0x100b);
        put(&mut b, DATA + 16, 0x40100b);
        put(&mut b, DATA + 24, 0);
        put(&mut b, DATA + 32, 5000);
        put(&mut b, DATA + 40, 10000);
        b.resize(0x100b + 5000, 0x42);
        assert!(parse(&b).is_ok());
        put(&mut b, DATA + 32, 0);
        b.truncate(0x100b);
        assert!(parse(&b).is_ok());
        put(&mut b, DATA + 8, 0x100a);
        put(&mut b, DATA + 48, 1);
        assert!(parse(&b).is_err());
    }

    #[test]
    fn recusa_tabelas_corrompidas_ou_arquitetura_errada() {
        for pos in [
            0, 4, 5, 6, 7, 8, 15, 16, 18, 20, 32, 40, 48, 52, 54, 56, 58, 60, 62,
        ] {
            let mut b = SAMPLE.to_vec();
            b[pos] = 0xff;
            assert!(parse(&b).is_err(), "campo {pos}");
        }
        for (pos, n) in [
            (24, 0x401000),
            (24, 0x40010c),
            (32, u64::MAX - 7),
            (DATA + 8, u64::MAX - 4095),
            (RX + 32, u64::MAX),
            (RX + 40, 8),
            (DATA + 40, u64::MAX),
            (DATA + 48, 0x3000),
            (DATA + 48, 0x800000),
            (DATA + 24, 0x501000),
            (STACK + 32, 1),
        ] {
            let mut b = SAMPLE.to_vec();
            put(&mut b, pos, n);
            assert!(parse(&b).is_err(), "campo {pos}, valor {n}");
        }
    }

    #[test]
    fn recusa_interprete_metadados_invalidos_pilha_executavel_e_wx() {
        for kind in [2u32, 3, 7, 0x6474_e552, 0xffff_ffff] {
            let mut b = SAMPLE.to_vec();
            b[STACK..STACK + 4].copy_from_slice(&kind.to_le_bytes());
            assert!(parse(&b).is_err());
        }
        for pos in [RX, DATA, STACK] {
            for flags in [0, 1, 3, 7, 0xff] {
                let mut b = SAMPLE.to_vec();
                b[pos + 4] = flags;
                assert!(parse(&b).is_err());
            }
        }
    }

    #[test]
    fn phdr_descreve_a_tabela_mapeada() {
        let mut b = SAMPLE.to_vec();
        b.copy_within(RX..STACK, DATA);
        b[RX..DATA].fill(0);
        b[RX] = 6;
        b[RX + 4] = 4;
        put(&mut b, RX + 8, 64);
        put(&mut b, RX + 16, 0x400040);
        put(&mut b, RX + 32, 168);
        put(&mut b, RX + 40, 168);
        put(&mut b, RX + 48, 8);
        assert!(parse(&b).is_ok());
        put(&mut b, RX + 16, 0x401040);
        assert!(parse(&b).is_err());
    }

    fn short(b: &mut [u8], pos: usize, n: u16) {
        b[pos..pos + 2].copy_from_slice(&n.to_le_bytes());
    }
    fn put32(b: &mut [u8], pos: usize, n: u32) {
        b[pos..pos + 4].copy_from_slice(&n.to_le_bytes());
    }
    fn ph(b: &mut [u8], row: [u64; 7]) -> usize {
        let n = super::half(b, 56);
        let i = 64 + n as usize * 56;
        let [kind, flags, off, addr, file, mem, align] = row;
        short(b, 56, n + 1);
        put(b, i, kind | (flags << 32));
        put(b, i + 8, off);
        let base = if b[16] == 2 && kind != super::STACK as u64 {
            0x400000
        } else {
            0
        };
        put(b, i + 16, addr + base);
        put(b, i + 32, file);
        put(b, i + 40, mem);
        put(b, i + 48, align);
        i
    }
    fn layout(pie: bool) -> Vec<u8> {
        let mut b = vec![0u8; 0x3100];
        b[..24].copy_from_slice(&SAMPLE[..24]);
        if pie {
            b[16] = 3;
        }
        put(&mut b, 24, if pie { 0x1000 } else { 0x401000 });
        put(&mut b, 32, 64);
        short(&mut b, 52, 64);
        short(&mut b, 54, 56);
        ph(&mut b, [1, 4, 0, 0, 0x600, 0x600, 4096]);
        ph(&mut b, [1, 5, 0x1000, 0x1000, 1, 1, 4096]);
        ph(&mut b, [1, 6, 0x2200, 0x2200, 0xf00, 0x2f00, 4096]);
        b[0x1000] = 0xc3;
        b
    }

    #[test]
    fn phdr_implicito_e_relro_nao_alinhado() {
        let mut b = layout(false);
        let r = ph(
            &mut b,
            [super::RELRO as u64, 4, 0x2240, 0x2240, 0xdc0, 0xe40, 1],
        );
        let p = parse(&b).unwrap();
        assert_eq!(p.phdr, Some((0x400040, 4)));
        assert_eq!(p.relro, Some((0x402000, 0x403000)));
        assert_eq!(p.pie_relro, None);
        for (field, bad) in [(8, 0x2241), (16, 0x401000), (40, u64::MAX), (40, 0x3000)] {
            let mut src = b.clone();
            put(&mut src, r + field, bad);
            assert!(parse(&src).is_err());
        }
        let mut src = b.clone();
        src[STACK + 4] = 4;
        assert!(parse(&src).is_err());
        ph(&mut b, [super::RELRO as u64, 4, 0x2200, 0x2200, 16, 16, 1]);
        assert!(parse(&b).is_err());
    }

    #[test]
    fn tls_precisa_de_modelo_mapeado_e_secoes_coerentes() {
        let mut b = layout(false);
        let tls = ph(&mut b, [7, 4, 0x2200, 0x2200, 8, 64, 8]);
        put(&mut b, 40, 0x800);
        short(&mut b, 58, 64);
        short(&mut b, 60, 3);
        for (i, kind, delta, size) in [(0x840, 1, 0, 8), (0x880, 8, 8, 56)] {
            put32(&mut b, i + 4, kind);
            put(&mut b, i + 8, 0x403);
            put(&mut b, i + 16, 0x402200 + delta);
            put(&mut b, i + 24, 0x2200 + delta);
            put(&mut b, i + 32, size);
        }
        assert!(parse(&b).is_ok());
        for (field, bad) in [
            (tls + 8, 0x2210),
            (tls + 40, 65537),
            (0x850, 0x402204),
            (0x858, 0x2000),
            (0x860, u64::MAX),
            (0x890, 0x402201),
            (0x8a0, 57),
            (0x848, 0x407),
        ] {
            let mut src = b.clone();
            put(&mut src, field, bad);
            assert!(parse(&src).is_err(), "campo {field:x}");
        }
        short(&mut b, 56, 3);
        assert!(parse(&b).is_err());
    }

    #[test]
    fn gnu_stack_property_e_eh_frame() {
        let mut b = layout(false);
        let max = crate::address::STACK_PAGES as u64 * super::PAGE;
        let st = ph(&mut b, [super::STACK as u64, 6, 0, 0, 0, max, 16]);
        let eh = ph(&mut b, [super::EH_FRAME as u64, 4, 0x500, 0x500, 4, 4, 4]);
        let note = ph(&mut b, [4, 4, 0x480, 0x480, 32, 32, 8]);
        let prop = ph(&mut b, [super::PROPERTY as u64, 4, 0x480, 0x480, 32, 32, 8]);
        put32(&mut b, 0x480, 4);
        put32(&mut b, 0x484, 16);
        put32(&mut b, 0x488, 5);
        b[0x48c..0x490].copy_from_slice(b"GNU\0");
        put32(&mut b, 0x490, 0xc0008002);
        put32(&mut b, 0x494, 4);
        assert!(parse(&b).is_ok());
        for (field, bad) in [
            (st + 40, max + 1),
            (st + 8, 16),
            (eh + 16, 0x402500),
            (note + 32, 31),
            (prop + 48, 4),
            (0x480, u64::MAX),
            (0x48c, 0),
            (0x494, 9),
        ] {
            let mut src = b.clone();
            put(&mut src, field, bad);
            assert!(parse(&src).is_err(), "campo {field:x}");
        }
    }

    fn pie(relr: bool) -> Vec<u8> {
        let mut b = layout(true);
        ph(
            &mut b,
            [super::RELRO as u64, 4, 0x2200, 0x2200, 0xe00, 0xe00, 1],
        );
        ph(&mut b, [2, 6, 0x2500, 0x2500, 0x90, 0x90, 8]);
        let fields = if relr {
            [(36, 0x410), (35, 16), (37, 8)]
        } else {
            [(7, 0x410), (8, 24), (9, 24)]
        };
        for (i, (key, value)) in [
            (5, 0x380),
            (6, 0x388),
            (10, 1),
            (11, 24),
            (0x6ffffffb, 0x8000001),
        ]
        .into_iter()
        .chain(fields)
        .enumerate()
        {
            put(&mut b, 0x2500 + i * 16, key);
            put(&mut b, 0x2508 + i * 16, value);
        }
        put(&mut b, 0x410, 0x2200);
        put(&mut b, 0x418, if relr { 7 } else { 8 });
        b
    }
    #[test]
    fn distingue_pie_autonomo_de_imagens_com_dependencias() {
        for relr in [true, false] {
            let b = pie(relr);
            let p = parse(&b).unwrap();
            assert_eq!(p.phdr, Some((0x400040, 5)));
            assert_eq!(p.entry, 0x401000);
            assert_eq!(p.relro, None);
            assert_eq!(p.pie_relro, Some((0x402000, 0x403000)));
            for (field, bad) in [
                (24, u64::MAX),
                (0x2500, 1),
                (0x2500, 22),
                (0x2500, 6),
                (0x2508, 0x2300),
                (0x2528, 64),
                (0x2548, 1),
                (0x2558, u64::MAX),
                (0x2568, 21),
                (0x2578, 32),
                (0x2580, 30),
                (0x410, 0x1000),
                (0x410, 0x2500),
                (0x410, 0x5100),
                (0x410, 0x2202),
                (0x410, u64::MAX),
            ] {
                let mut src = b.clone();
                put(&mut src, field, bad);
                assert!(parse(&src).is_err(), "campo {field:x} {bad:x}, relr={relr}");
            }
            let mut src = b.clone();
            put32(&mut src, 64 + 4 * 56, 3);
            assert!(parse(&src).is_err());
            for i in 0..b.len() {
                assert!(parse(&b[..i]).is_err(), "prefixo {i}");
            }
        }
    }
    #[test]
    fn relr_limita_bitmap_e_rela_exige_indice_zero() {
        for (relr, dst, entry) in [
            (true, 0x50f8, 3),
            (true, 0x2208, 0x2208),
            (true, 0x2201, 7),
            (false, 0x2200, 0x100000008),
            (false, 0x2200, 1),
        ] {
            let mut b = pie(relr);
            put(&mut b, 0x410, dst);
            put(&mut b, 0x418, entry);
            assert!(parse(&b).is_err());
        }
    }
}
