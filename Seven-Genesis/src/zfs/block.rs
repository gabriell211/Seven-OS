//! Leitura de blkptr_t ZFS na ordem little-endian. Um único vdev de dados, com
//! réplicas internas. Todos os endereços aqui são setores de 512 bytes.
#![forbid(unsafe_code)]

use super::{le64, sha256, Disk, Result};
use alloc::vec::Vec;
use ring::digest;

const INVALID: &str = "Ponteiro de bloco ZFS inválido";
const OUTSIDE: &str = "Endereço ZFS fora da área de dados";
const CORRUPT: &str = "Dados comprimidos ZFS inválidos";
const NO_COPY: &str = "Nenhuma cópia íntegra do bloco ZFS";
const DATA_START: u64 = 8192; // Duas etiquetas e área de inicialização.
const LABEL: u64 = 512;
const MAX_SECTORS: usize = 256;

fn buffer(size: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    data.try_reserve_exact(size)
        .map_err(|_| "Memória insuficiente para o bloco ZFS")?;
    Ok(data)
}

// Calcula sobre os bytes físicos completos, inclusive o preenchimento.
// A SHA-256 histórica do ZFS armazena o valor de cada palavra de 64 bits
// em ordem nativa do bloco, aqui little-endian.
fn checksum(algorithm: u8, data: &[u8]) -> [u8; 32] {
    if algorithm == 8 {
        return little_words(sha256(data));
    }
    let mut sums = [0u64; 4];
    fletcher_update(&mut sums, data);
    fletcher_finish(sums)
}

fn little_words(mut digest: [u8; 32]) -> [u8; 32] {
    for word in digest.as_chunks_mut::<8>().0 {
        word.reverse();
    }
    digest
}

fn fletcher_update(sums: &mut [u64; 4], data: &[u8]) {
    for &word in data.as_chunks::<4>().0 {
        let mut value = u32::from_le_bytes(word) as u64;
        for sum in sums.iter_mut() {
            *sum = sum.wrapping_add(value);
            value = *sum;
        }
    }
}

fn fletcher_finish(sums: [u64; 4]) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    for (dst, value) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(sums) {
        *dst = value.to_le_bytes();
    }
    bytes
}

// O endereço relativo ao vdev fica depois da área de inicialização. O
// tamanho alocado pode incluir alinhamento adicional em discos de 4 KiB.
fn locations(bp: &[u8], sectors: u64, count: usize) -> Result<[u64; 3]> {
    let end = (sectors / LABEL * LABEL)
        .checked_sub(2 * LABEL)
        .ok_or(OUTSIDE)?;
    let mut lbas = [0; 3];
    let mut limits = [0; 3];
    for i in 0..3 {
        let word = le64(bp, 16 * i)?;
        let offset = le64(bp, 16 * i + 8)?;
        if (word, offset) == (0, 0) {
            if i == 0 {
                return Err(INVALID);
            }
            continue;
        }
        // Os 24 bits baixos indicam a alocação. Grid e vdev devem ser
        // zero. Um endereço com o bit gang não é uma extensão contígua.
        if word >> 24 != 0 || offset >> 63 != 0 {
            return Err("Distribuição de blocos ZFS não suportada");
        }
        if word < count as u64 || word > MAX_SECTORS as u64 || (i > 0 && lbas[i - 1] == 0) {
            return Err(INVALID);
        }
        let first = DATA_START + offset;
        let limit = first + word;
        if limit > end {
            return Err(OUTSIDE);
        }
        if (0..i).any(|j| first < limits[j] && lbas[j] < limit) {
            return Err(INVALID);
        }
        lbas[i] = first;
        limits[i] = limit;
    }
    Ok(lbas)
}

struct Block<'a> {
    compression: u8,
    algorithm: u8,
    logical: usize,
    physical: usize,
    copies: [u64; 3],
    sum: &'a [u8],
}

impl<'a> Block<'a> {
    fn parse(sectors: u64, bp: &'a [u8]) -> Result<Self> {
        if bp.len() != 128 {
            return Err(INVALID);
        }
        let props = le64(bp, 48)?;
        if props >> 61 != 4 || props & (1 << 39) != 0 || bp[56..72] != [0; 16] {
            return Err("Perfil de bloco ZFS não suportado");
        }
        if le64(bp, 80)? == 0 || bp[54] == 0 {
            return Err(INVALID);
        }
        let compression = bp[52];
        let algorithm = bp[53];
        if !matches!(compression, 2 | 3 | 15) {
            return Err("Compressão ZFS não suportada");
        }
        if !matches!(algorithm, 7 | 8) {
            return Err("Soma de verificação ZFS não suportada");
        }
        let logical = (props & 0xffff) as usize + 1;
        let physical = ((props >> 16) & 0xffff) as usize + 1;
        if logical > MAX_SECTORS || physical > logical || (compression == 2 && physical != logical)
        {
            return Err(INVALID);
        }
        Ok(Self {
            compression,
            algorithm,
            logical: logical * 512,
            physical: physical * 512,
            copies: locations(bp, sectors, physical)?,
            sum: &bp[96..128],
        })
    }

    // Os setores úteis completos vão direto para o destino. As extremidades
    // e os bytes descartados passam por uma janela fixa de 4 KiB. Uma nova
    // réplica sempre recomeça no setor inicial, com somas zeradas.
    fn partial(
        &self,
        disk: &mut impl Disk,
        lba: u64,
        start: usize,
        dst: &mut [u8],
    ) -> Result<[u8; 32]> {
        let mut sums = [0; 4];
        let mut hash = (self.algorithm == 8).then(|| digest::Context::new(&digest::SHA256));
        let mut scratch = [[0; 512]; 8];
        let end = start + dst.len();
        let whole = start.next_multiple_of(512)..end / 512 * 512;
        let mut offset = 0;
        while offset < self.physical {
            let direct = whole.contains(&offset);
            let batch = if direct {
                dst[offset - start..whole.end - start]
                    .as_chunks_mut::<512>()
                    .0
            } else {
                let limit = if offset < whole.start {
                    whole.start
                } else {
                    self.physical
                };
                let count = ((limit - offset) / 512).min(scratch.len());
                &mut scratch[..count]
            };
            disk.read_run(lba + (offset / 512) as u64, batch)?;
            let bytes = batch.as_flattened();
            if let Some(ctx) = &mut hash {
                ctx.update(bytes);
            } else {
                fletcher_update(&mut sums, bytes);
            }
            let next = offset + bytes.len();
            let first = start.max(offset);
            let last = end.min(next);
            if !direct && first < last {
                dst[first - start..last - start]
                    .copy_from_slice(&scratch.as_flattened()[first - offset..last - offset]);
            }
            offset = next;
        }
        Ok(match hash {
            Some(ctx) => little_words(ctx.finish().as_ref().try_into().unwrap()),
            None => fletcher_finish(sums),
        })
    }

    fn fetch(&self, disk: &mut impl Disk, start: usize, dst: &mut [u8]) -> Result<()> {
        if dst.is_empty()
            || start
                .checked_add(dst.len())
                .is_none_or(|n| n > self.physical)
        {
            return Err(INVALID);
        }
        for lba in self.copies.into_iter().take_while(|&lba| lba != 0) {
            let sum = if dst.len() == self.physical {
                if disk.read_run(lba, dst.as_chunks_mut::<512>().0).is_err() {
                    continue;
                }
                checksum(self.algorithm, dst)
            } else if let Ok(sum) = self.partial(disk, lba, start, dst) {
                sum
            } else {
                continue;
            };
            if sum == self.sum {
                return Ok(());
            }
        }
        Err(NO_COPY)
    }

    fn bytes(&self, disk: &mut impl Disk) -> Result<Vec<u8>> {
        let mut data = buffer(self.physical)?;
        data.resize(self.physical, 0);
        self.fetch(disk, 0, &mut data)?;
        Ok(data)
    }

    fn window(
        &self,
        disk: &mut impl Disk,
        expected: usize,
        start: usize,
        dst: &mut [u8],
    ) -> Result<()> {
        if self.logical != expected
            || dst.is_empty()
            || start.checked_add(dst.len()).is_none_or(|n| n > expected)
        {
            return Err(INVALID);
        }
        if self.compression == 2 {
            return self.fetch(disk, start, dst);
        }
        let packed = self.bytes(disk)?;
        if self.compression == 3 {
            return lzjb_into(&packed, expected, start, dst);
        }
        let bytes = lz4(&packed, expected)?;
        dst.copy_from_slice(&bytes[start..start + dst.len()]);
        Ok(())
    }
}

pub(super) fn read(disk: &mut impl Disk, bp: &[u8]) -> Result<Vec<u8>> {
    let block = Block::parse(disk.sectors(), bp)?;
    let data = block.bytes(disk)?;
    match block.compression {
        3 => lzjb(&data, block.logical),
        15 => lz4(&data, block.logical),
        _ => Ok(data),
    }
}

/// Preenche diretamente o espaço reservado pelo carregador, incluindo o
/// último bloco com comprimento útil menor. Descartar o destino após erro.
pub(super) fn read_into(
    disk: &mut impl Disk,
    bp: &[u8],
    expected: usize,
    dst: &mut [u8],
) -> Result<()> {
    Block::parse(disk.sectors(), bp)?.window(disk, expected, 0, dst)
}

/// O DMU só precisa de um ponteiro de 128 bytes. Para LZJB a distância
/// usa dez bits, portanto basta uma janela de 1 KiB para expandir, inclusive
/// quando o bloco indireto completo ocuparia 128 KiB.
pub(super) fn indirect(
    disk: &mut impl Disk,
    bp: &[u8],
    expected: usize,
    slot: usize,
) -> Result<[u8; 128]> {
    let mut ptr = [0; 128];
    indirect_into(disk, bp, expected, slot, core::slice::from_mut(&mut ptr))?;
    Ok(ptr)
}

/// Lê até 4 KiB de ponteiros contíguos na mesma passagem de validação.
/// Nenhum ponteiro do lote pode ser consumido se a leitura falhar.
pub(super) fn indirect_into(
    disk: &mut impl Disk,
    bp: &[u8],
    expected: usize,
    slot: usize,
    ptrs: &mut [[u8; 128]],
) -> Result<()> {
    if !(1..=32).contains(&ptrs.len())
        || slot
            .checked_add(ptrs.len())
            .is_none_or(|n| n > expected / 128)
    {
        return Err(INVALID);
    }
    Block::parse(disk.sectors(), bp)?.window(disk, expected, slot * 128, ptrs.as_flattened_mut())
}

fn byte(src: &mut &[u8]) -> Result<u8> {
    let (first, rest) = src.split_first().ok_or(CORRUPT)?;
    *src = rest;
    Ok(*first)
}

fn repeat(out: &mut Vec<u8>, distance: usize, count: usize, size: usize) -> Result<()> {
    if distance == 0 || distance > out.len() || count > size - out.len() {
        return Err(CORRUPT);
    }
    // O trecho de origem pode incluir os próprios bytes recém-copiados.
    for _ in 0..count {
        out.push(out[out.len() - distance]);
    }
    Ok(())
}

fn lzjb(input: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut out = buffer(size)?;
    out.resize(size, 0);
    lzjb_into(input, size, 0, &mut out)?;
    Ok(out)
}

fn lzjb_into(mut input: &[u8], size: usize, start: usize, dst: &mut [u8]) -> Result<()> {
    let end = start
        .checked_add(dst.len())
        .filter(|&n| n <= size)
        .ok_or(CORRUPT)?;
    let mut window = [0u8; 1024];
    let mut pos = 0;
    while pos < size {
        let group = byte(&mut input)?;
        for bit in 0..8 {
            if pos == size {
                break;
            }
            let literal = byte(&mut input)?;
            let (len, dist) = if group & (1 << bit) == 0 {
                (1, 0)
            } else {
                let pair = u16::from_be_bytes([literal, byte(&mut input)?]) as usize;
                let distance = pair & 1023;
                let len = (pair >> 10) + 3;
                if distance == 0 || distance > pos || len > size - pos {
                    return Err(CORRUPT);
                }
                (len, distance)
            };
            for _ in 0..len {
                let value = if dist == 0 {
                    literal
                } else {
                    window[(pos - dist) & 1023]
                };
                window[pos & 1023] = value;
                if (start..end).contains(&pos) {
                    dst[pos - start] = value;
                }
                pos += 1;
            }
        }
    }
    Ok(())
}

fn length(src: &mut &[u8], code: u8) -> Result<usize> {
    let mut n = code as usize;
    if code == 15 {
        loop {
            let extension = byte(src)?;
            n += extension as usize;
            if extension != 255 {
                break;
            }
        }
    }
    Ok(n)
}

fn lz4(data: &[u8], size: usize) -> Result<Vec<u8>> {
    // Prefixo ZFS em big-endian. Os deslocamentos do LZ4 são little-endian.
    let (header, payload) = data.split_first_chunk::<4>().ok_or(CORRUPT)?;
    let packed = u32::from_be_bytes(*header) as usize;
    let mut src = payload.get(..packed).ok_or(CORRUPT)?;
    let mut out = buffer(size)?;
    while !src.is_empty() {
        let token = byte(&mut src)?;
        let literal = length(&mut src, token >> 4)?;
        if literal > size - out.len() {
            return Err(CORRUPT);
        }
        let (copy, rest) = src.split_at_checked(literal).ok_or(CORRUPT)?;
        out.extend_from_slice(copy);
        src = rest;
        if src.is_empty() && out.len() == size {
            return Ok(out);
        }
        let distance = u16::from_le_bytes([byte(&mut src)?, byte(&mut src)?]);
        let count = length(&mut src, token & 15)? + 4;
        repeat(&mut out, distance as usize, count, size)?;
    }
    Err(CORRUPT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn janela_indireta_valida_antes_e_depois_do_ponteiro() {
        let mut encoded = Vec::new();
        let mut plain = Vec::new();
        for i in 0..256 {
            // O literal seguido de 7 pares sobrepostos atravessa a janela.
            encoded.extend([0xfe, i as u8]);
            for _ in 0..7 {
                encoded.extend([0xfc, 1]);
            }
            plain.extend(core::iter::repeat_n(i as u8, 463));
        }
        for start in [0, 912, 1024, 7777, plain.len() - 128] {
            let mut slot = [0; 128];
            lzjb_into(&encoded, plain.len(), start, &mut slot).unwrap();
            assert_eq!(&slot[..], &plain[start..start + 128]);
        }
        encoded.pop();
        assert!(lzjb_into(&encoded, plain.len(), 0, &mut [0; 128]).is_err());
        assert!(lzjb_into(&encoded, plain.len(), usize::MAX, &mut [0; 128]).is_err());
    }

    struct Memory {
        data: [u8; 512],
        visits: Vec<u64>,
    }
    impl Disk for Memory {
        fn sectors(&self) -> u64 {
            262_144
        }
        fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
            self.visits.push(lba);
            match lba {
                DATA_START => return Err("Leitura indisponível"),
                8193 => dst.fill(0x55),
                8194 => *dst = self.data,
                _ => panic!("setor inesperado {lba}"),
            }
            Ok(())
        }
    }

    fn fixture() -> (Memory, [u8; 128]) {
        let mut data = [0; 512];
        data[0] = 1;
        let mut bp = [0u8; 128];
        bp[0] = 1;
        bp[8] = 2;
        bp[52..56].copy_from_slice(&[2, 7, 19, 128]);
        bp[80] = 5;
        // Soma Fletcher4 independente para a sequência de palavras 1, 0, ..., 0.
        for (i, n) in [1u64, 128, 8256, 357760].into_iter().enumerate() {
            let pos = 96 + 8 * i;
            bp[pos..pos + 8].copy_from_slice(&n.to_le_bytes());
        }
        (
            Memory {
                data,
                visits: Vec::new(),
            },
            bp,
        )
    }

    struct Runs {
        sectors: Vec<[u8; 512]>,
        batches: Vec<(usize, usize, usize)>,
    }

    impl Disk for Runs {
        fn sectors(&self) -> u64 {
            262_144
        }

        fn read(&mut self, _: u64, _: &mut [u8; 512]) -> Result<()> {
            panic!("esperada leitura em lote")
        }

        fn read_run(&mut self, lba: u64, dst: &mut [[u8; 512]]) -> Result<()> {
            self.check_run(lba, dst.len())?;
            let offset = (lba - DATA_START) as usize;
            self.batches
                .push((offset, dst.len(), dst.as_ptr() as usize));
            dst.copy_from_slice(&self.sectors[offset..offset + dst.len()]);
            Ok(())
        }
    }

    impl Runs {
        fn checked_once(&mut self) {
            let mut next = 0;
            for (start, n, _) in self.batches.drain(..) {
                assert_eq!(start, next);
                next += n;
            }
            assert_eq!(next, self.sectors.len());
        }
    }

    #[test]
    fn le_bloco_maximo_direto_no_aplicativo_e_verifica_a_cauda_descartada() {
        let mut disk = Runs {
            sectors: (0..256)
                .map(|i| core::array::from_fn(|j| (i + j) as u8))
                .collect(),
            batches: Vec::new(),
        };
        let (_, mut bp) = fixture();
        bp[..16].fill(0);
        bp[1] = 1;
        bp[48] = 255;
        bp[50] = 255;
        let size = 128 * 1024;
        let mut out = vec![0; size + 2];
        let mut ptrs = [[0; 128]; 32];
        for algorithm in [7, 8] {
            bp[53] = algorithm;
            bp[96..].copy_from_slice(&checksum(algorithm, disk.sectors.as_flattened()));
            for n in [size, size - 1, 513, 512, 511, 1] {
                out.fill(0xee);
                read_into(&mut disk, &bp, size, &mut out[1..1 + n]).unwrap();
                assert_eq!(out[0], 0xee);
                assert_eq!(out[1 + n], 0xee);
                assert_eq!(&out[1..1 + n], &disk.sectors.as_flattened()[..n]);
                if n >= 512 {
                    assert_eq!(disk.batches[0], (0, n / 512, out[1..].as_ptr() as usize));
                }
                disk.checked_once();
            }
            for (slot, count) in [(0, 1), (1, 2), (3, 32), (43, 17), (992, 32), (1023, 1)] {
                indirect_into(&mut disk, &bp, size, slot, &mut ptrs[..count]).unwrap();
                assert_eq!(
                    ptrs[..count].as_flattened(),
                    &disk.sectors.as_flattened()[slot * 128..(slot + count) * 128]
                );
                disk.checked_once();
            }
            disk.sectors[255][511] ^= 1;
            assert_eq!(read_into(&mut disk, &bp, size, &mut out[..1]), Err(NO_COPY));
            disk.checked_once();
            assert_eq!(
                indirect_into(&mut disk, &bp, size, 3, &mut ptrs),
                Err(NO_COPY)
            );
            disk.checked_once();
            disk.sectors[255][511] ^= 1;
        }
    }

    #[test]
    fn recusa_janelas_invalidas_antes_de_ler_setores() {
        let (mut disk, bp) = fixture();
        let mut data = [0; 513];
        let mut ptrs = [[0; 128]; 33];
        for (expected, len) in [
            (512, 0),
            (512, 513),
            (511, 511),
            (1024, 128),
            (usize::MAX, 1),
        ] {
            assert_eq!(
                read_into(&mut disk, &bp, expected, &mut data[..len]),
                Err(INVALID)
            );
        }
        for (slot, count) in [(0, 0), (3, 2), (4, 1), (usize::MAX, 2)] {
            assert_eq!(
                indirect_into(&mut disk, &bp, 512, slot, &mut ptrs[..count]),
                Err(INVALID)
            );
        }
        assert_eq!(
            indirect_into(&mut disk, &bp, 1024, 0, &mut ptrs[..1]),
            Err(INVALID)
        );
        let mut large = bp;
        large[0] = 16;
        large[48] = 15;
        large[50] = 15;
        assert_eq!(
            indirect_into(&mut disk, &large, 8192, 0, &mut ptrs),
            Err(INVALID)
        );
        assert!(disk.visits.is_empty());
    }

    #[test]
    fn le_terceira_copia_apos_erro_de_io_e_soma_divergente() {
        let (mut disk, mut bp) = fixture();
        bp[8] = 0;
        bp[16] = 1;
        bp[24] = 1;
        bp[32] = 1;
        bp[40] = 2;
        assert_eq!(read(&mut disk, &bp).unwrap(), disk.data);
        assert_eq!(disk.visits, [8192, 8193, 8194]);
        let mut data = [0; 512];
        for len in [512, 122] {
            disk.visits.clear();
            read_into(&mut disk, &bp, 512, &mut data[..len]).unwrap();
            assert_eq!(disk.visits, [8192, 8193, 8194]);
            assert_eq!(data[..len], disk.data[..len]);
        }
        assert_eq!(indirect(&mut disk, &bp, 512, 0).unwrap(), disk.data[..128]);
        disk.data[511] ^= 1;
        assert_eq!(read(&mut disk, &bp), Err(NO_COPY));
        assert_eq!(
            read_into(&mut disk, &bp, 512, &mut data[..122]),
            Err(NO_COPY)
        );
    }

    #[test]
    fn sha256_do_bloco_em_palavras_little_endian() {
        let (mut disk, mut bp) = fixture();
        disk.data.fill(0x5a);
        bp[53] = 8;
        let words = [
            0xa863_e215_77e5_4cd7u64,
            0x6372_9803_a621_804d,
            0xa4b5_030a_fa35_bcf8,
            0x79ea_3b34_1348_8a66,
        ];
        for (i, n) in words.into_iter().enumerate() {
            let pos = 96 + 8 * i;
            bp[pos..pos + 8].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(read(&mut disk, &bp).unwrap(), disk.data);
        disk.data[0] ^= 1;
        assert_eq!(read(&mut disk, &bp), Err(NO_COPY));
    }

    #[test]
    fn recusa_metadados_invalidos_antes_de_consultar_disco() {
        let (mut disk, bp) = fixture();
        for size in 0..128 {
            assert!(read(&mut disk, &bp[..size]).is_err());
        }
        for (offset, value) in [
            (0, 0),
            (3, 1),
            (4, 1),
            (15, 0x80),
            (16, 3),
            (32, 1),
            (48, 1),
            (49, 1),
            (50, 1),
            (52, 0x82),
            (52, 16),
            (53, 2),
            (54, 0),
            (55, 0),
            (55, 0xa0),
            (55, 0xc0),
            (56, 1),
            (64, 1),
            (80, 0),
        ] {
            let mut bad = bp;
            bad[offset] = value;
            assert!(
                read(&mut disk, &bad).is_err(),
                "campo {offset} valor {value}"
            );
        }
        for offset in [disk.sectors() - DATA_START - 2 * LABEL, i64::MAX as u64] {
            let mut bad = bp;
            bad[8..16].copy_from_slice(&offset.to_le_bytes());
            assert_eq!(read(&mut disk, &bad), Err(OUTSIDE));
        }
        let mut overlap = bp;
        overlap.copy_within(..16, 16);
        assert_eq!(read(&mut disk, &overlap), Err(INVALID));
        assert!(disk.visits.is_empty());
    }

    #[test]
    fn expande_lzjb_e_lz4_so_apos_conferir_setor_inteiro() {
        let (mut disk, mut bp) = fixture();
        let mut jb = vec![0xfe, b'Z'];
        for i in 0..15 {
            if i == 7 {
                jb.push(0xff);
            }
            jb.extend([252, 1]);
        }
        jb.extend([1, 120, 1]);
        let l4 = vec![
            0, 0, 0, 14, 0x1f, b'Z', 1, 0, 255, 255, 255, 234, 0x50, b'Z', b'Z', b'Z', b'Z', b'Z',
        ];
        for (code, bytes) in [(3, jb), (15, l4)] {
            disk.data.fill(0);
            disk.data[..bytes.len()].copy_from_slice(&bytes);
            bp[48] = 1;
            bp[52] = code;
            bp[96..].copy_from_slice(&checksum(7, &disk.data));
            assert_eq!(read(&mut disk, &bp).unwrap(), [b'Z'; 1024]);
            let mut out = [0; 1024];
            for n in [1, 3, 888, 1024] {
                out.fill(0);
                read_into(&mut disk, &bp, 1024, &mut out[..n]).unwrap();
                assert_eq!(out[..n], [b'Z'; 1024][..n]);
            }
            let mut ptrs = [[0; 128]; 7];
            disk.visits.clear();
            indirect_into(&mut disk, &bp, 1024, 1, &mut ptrs).unwrap();
            assert_eq!(ptrs, [[b'Z'; 128]; 7]);
            assert_eq!(disk.visits, [8194]);
            disk.data[511] = 1;
            assert_eq!(read(&mut disk, &bp), Err(NO_COPY));
            assert_eq!(read_into(&mut disk, &bp, 1024, &mut out[..1]), Err(NO_COPY));
            // A soma ainda pode bater para um fluxo que termina mal após
            // todos os bytes solicitados. Validar também o resto da expansão.
            if code == 3 {
                disk.data[bytes.len() - 1] = 0;
            } else {
                disk.data[3] -= 1;
            }
            bp[96..].copy_from_slice(&checksum(7, &disk.data));
            assert_eq!(read_into(&mut disk, &bp, 1024, &mut out[..1]), Err(CORRUPT));
            assert_eq!(
                indirect_into(&mut disk, &bp, 1024, 0, &mut ptrs[..1]),
                Err(CORRUPT)
            );
            for end in 0..bytes.len() {
                let partial = &bytes[..end];
                let result = if code == 3 {
                    lzjb(partial, 1024)
                } else {
                    lz4(partial, 1024)
                };
                assert_eq!(result, Err(CORRUPT));
            }
        }
    }

    #[test]
    fn recusa_referencias_inexistentes_e_expansao_excessiva() {
        for src in [&[1, 0, 0][..], &[2, 70, 0, 2], &[2, 70, 252, 1]] {
            assert_eq!(lzjb(src, 5), Err(CORRUPT));
        }
        for src in [
            &[0, 0, 0, 3, 0, 0, 0][..],
            &[0, 0, 0, 3, 0, 1, 0],
            &[0, 0, 0, 3, 0xf0, 255, 255],
            &[0, 0, 0, 4, 0x10, 70, 1, 0],
        ] {
            assert_eq!(lz4(src, 4), Err(CORRUPT));
        }
    }
}
