//! Mídia V2 e cápsulas V3/V4/V5. As duas FAT reutilizam o ELF carregado pelo Limine.
//! A V3 envolve a V2 sem modificá-la e acrescenta a GPT esparsa de laboratório.
//! A V4 aponta para setores iguais na V2 ou na própria GPT, sem heap nem cópia.
//! A V5 compacta o mapa e o índice. Descompactamos apenas esses 129 KiB.
//! SHA-256 e CRC detectam corrupção, mas não autenticam o autor da mídia.
#![forbid(unsafe_code)]
use crate::store::extend_crc32;
use crate::zfs;
use ring::digest;

const COUNT: usize = 16_384;
const BITMAP: usize = COUNT / 8;
const LIMIT: usize = 3 * 1024 * 1024;
const GPT_COUNT: usize = 1_024_000;
const GPT_BITMAP: usize = GPT_COUNT / 8;
const GROUP: usize = 512;
const COUNTS: usize = GPT_COUNT / GROUP * 2;
const INDEX: usize = COUNTS.next_multiple_of(512);
type Sector = [u8; 512];
const ZERO: Sector = [0; 512];

#[derive(Clone, Copy)]
pub struct Image<'a> {
    v2: Sparse<'a>,
    gpt: Option<Gpt<'a>>,
}

#[derive(Clone, Copy)]
pub struct Gpt<'a> {
    sparse: Sparse<'a>,
    index: &'a [[u8; 2]],
}

#[derive(Clone, Copy)]
struct Sparse<'a> {
    mask: &'a [u8],
    blocks: &'a [Sector],
    references: &'a [[u8; 2]],
    shared: &'a [Sector],
    first: usize,
    kernel: &'a [Sector],
}

fn field(header: &Sector, offset: usize) -> usize {
    u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap()) as usize
}

fn checksum(module: &[u8], elf: &[u8]) -> digest::Digest {
    // Todos os bytes, exceto o próprio resumo, seguidos do núcleo completo.
    let mut hash = digest::Context::new(&digest::SHA256);
    hash.update(&module[..32]);
    hash.update(&module[64..]);
    hash.update(elf);
    hash.finish()
}

impl<'a> Image<'a> {
    // Os dados pertencem ao carregador até a máquina ser desligada. A V2
    // interna é analisada diretamente, sem aceitar cápsulas aninhadas.
    #[cfg(test)]
    pub fn open(module: &'a [u8], elf: &'a [u8]) -> Option<Self> {
        Self::open_in(module, elf, &mut [])
    }

    pub fn workspace(module: &[u8]) -> usize {
        if module.starts_with(b"GENESIS-IMAGE-V5") {
            GPT_BITMAP + INDEX
        } else {
            0
        }
    }

    pub fn open_in(module: &'a [u8], elf: &'a [u8], scratch: &'a mut [u8]) -> Option<Self> {
        if module.len() > LIMIT || elf.len() > COUNT * 512 || !elf.starts_with(b"\x7fELF") {
            return None;
        }
        let compact = Self::workspace(module) > 0;
        let v4 = compact || module.starts_with(b"GENESIS-IMAGE-V4");
        let (v2, packed) = if v4 || module.starts_with(b"GENESIS-IMAGE-V3") {
            let (header, payload) = module.split_first_chunk::<512>()?;
            if field(header, 20) != GPT_COUNT
                || field(header, 28) != elf.len()
                || header[64..].iter().any(|&b| b != 0)
                || &header[32..64] != checksum(module, elf).as_ref()
            {
                return None;
            }
            let (v2, extra) = payload.split_at_checked(field(header, 16))?;
            (v2, Some((extra, field(header, 24))))
        } else {
            (module, None)
        };
        let (header, payload) = v2.split_first_chunk::<512>()?;
        let (mask, data) = payload.split_at_checked(BITMAP)?;
        if &header[..16] != b"GENESIS-IMAGE-V2"
            || field(header, 16) != COUNT * 512
            || field(header, 28) != elf.len()
            || header[32..].iter().any(|&b| b != 0)
        {
            return None;
        }
        let sparse = Sparse::open(mask, data, field(header, 24), elf, 2048..COUNT, None)?;
        let gpt = match packed {
            Some((extra, first)) => {
                let (tables, data) = if compact {
                    let size = u32::from_le_bytes(*extra.first_chunk()?) as usize;
                    if size == 0
                        || size > GPT_BITMAP + INDEX - 4
                        || scratch.len() != GPT_BITMAP + INDEX
                    {
                        return None;
                    }
                    let (span, data) = extra.split_at_checked((size + 4).next_multiple_of(512))?;
                    if span[size + 4..].iter().any(|&x| x != 0) {
                        return None;
                    }
                    crate::deflate::inflate(&span[4..4 + size], scratch).ok()?;
                    (&*scratch, data)
                } else {
                    extra.split_at_checked(GPT_BITMAP + INDEX)?
                };
                Some(Gpt::open(
                    tables,
                    data,
                    first,
                    elf,
                    v4.then_some(sparse.blocks),
                )?)
            }
            None => None,
        };
        let (kernel, last) = elf.as_chunks::<512>();
        let end = sparse.first + kernel.len();
        let mut sum = 0;
        for (i, block) in sparse.sectors().enumerate() {
            if i == end && !block.starts_with(last) {
                return None;
            }
            sum = extend_crc32(sum, block);
        }
        (header[20..24] == sum.to_le_bytes()).then_some(Self { v2: sparse, gpt })
    }

    pub fn sectors(self) -> impl Iterator<Item = &'a Sector> + Clone {
        self.v2.sectors()
    }

    pub fn gpt(&self) -> Option<Gpt<'a>> {
        self.gpt
    }
}

impl<'a> Sparse<'a> {
    fn open(
        mask: &'a [u8],
        data: &'a [u8],
        first: usize,
        elf: &'a [u8],
        fat: core::ops::Range<usize>,
        previous: Option<&'a [Sector]>,
    ) -> Option<Self> {
        let count = popcount(mask);
        let shared = previous.unwrap_or_default();
        let (references, data) = if previous.is_some() {
            if count > u16::MAX as usize {
                return None;
            }
            let bytes = count * 2;
            let (table, blocks) = data.split_at_checked(bytes.next_multiple_of(512))?;
            if table[bytes..].iter().any(|&b| b != 0) {
                return None;
            }
            (table[..bytes].as_chunks::<2>().0, blocks)
        } else {
            (&[][..], data)
        };
        let (blocks, tail) = data.as_chunks::<512>();
        if previous.is_some() {
            // O dicionário começa com todos os blocos presentes da V2. Um
            // bloco novo só pode criar a próxima posição, sem lacunas.
            let mut next = shared.len();
            for &reference in references {
                let id = u16::from_le_bytes(reference) as usize;
                if id > next {
                    return None;
                }
                if id == next {
                    next += 1;
                }
            }
            if next != shared.len() + blocks.len() {
                return None;
            }
        } else if count != blocks.len() {
            return None;
        }
        let (kernel, last) = elf.as_chunks::<512>();
        let end = first.checked_add(kernel.len())?;
        if kernel.is_empty()
            || first < fat.start
            || end > fat.end
            || (!last.is_empty() && end == fat.end)
            || !tail.is_empty()
            || (first..end).any(|i| present(mask, i))
        {
            return None;
        }
        Some(Self {
            mask,
            blocks,
            references,
            shared,
            first,
            kernel,
        })
    }

    fn stored(&self, i: usize) -> &'a Sector {
        if self.references.is_empty() {
            return &self.blocks[i];
        }
        let id = u16::from_le_bytes(self.references[i]) as usize;
        if id < self.shared.len() {
            &self.shared[id]
        } else {
            &self.blocks[id - self.shared.len()]
        }
    }

    fn implicit(&self, i: usize) -> &'a Sector {
        self.kernel.get(i.wrapping_sub(self.first)).unwrap_or(&ZERO)
    }

    fn sectors(self) -> impl Iterator<Item = &'a Sector> + Clone {
        let mut index = 0;
        (0..self.mask.len() * 8).map(move |i| {
            if present(self.mask, i) {
                // open verificou a cardinalidade e a ausência de sobreposição.
                let block = self.stored(index);
                index += 1;
                block
            } else {
                self.implicit(i)
            }
        })
    }
}

impl<'a> Gpt<'a> {
    fn open(
        tables: &'a [u8],
        data: &'a [u8],
        first: usize,
        elf: &'a [u8],
        previous: Option<&'a [Sector]>,
    ) -> Option<Self> {
        let (mask, table) = tables.split_at_checked(GPT_BITMAP)?;
        if present(mask, 1024) || table[COUNTS..].iter().any(|&b| b != 0) {
            return None;
        }
        let index = table[..COUNTS].as_chunks::<2>().0;
        let mut before = 0;
        for (value, group) in index.iter().zip(mask.as_chunks::<{ GROUP / 8 }>().0) {
            if u16::from_le_bytes(*value) as usize != before {
                return None;
            }
            before += popcount(group);
        }
        // Seven Inicio abrange os MiB 3 a 99 (fim exclusivo) no laboratório.
        let sparse = Sparse::open(mask, data, first, elf, 3 * 2048..99 * 2048, previous)?;
        let gpt = Self { sparse, index };
        let (full, last) = elf.as_chunks::<512>();
        if !last.is_empty() && !gpt.sector(first + full.len()).starts_with(last) {
            return None;
        }
        Some(gpt)
    }

    // Na gravação sequencial, percorre o mapa uma única vez.
    pub fn sectors(self) -> impl Iterator<Item = &'a Sector> + Clone {
        self.sparse.sectors()
    }

    fn sector(&self, i: usize) -> &'a Sector {
        let mask = self.sparse.mask;
        if !present(mask, i) {
            return self.sparse.implicit(i);
        }
        // No máximo 64 bytes de mapa por leitura avulsa, mesmo na GPT reserva.
        let group = i / GROUP;
        let start = u16::from_le_bytes(self.index[group]) as usize;
        let preceding = popcount(&mask[group * (GROUP / 8)..i / 8]);
        let bits = mask[i / 8] & ((1u8 << (i % 8)) - 1);
        self.sparse
            .stored(start + preceding + bits.count_ones() as usize)
    }
}

impl zfs::Disk for Gpt<'_> {
    fn sectors(&self) -> u64 {
        GPT_COUNT as u64
    }

    fn read(&mut self, lba: u64, dst: &mut Sector) -> zfs::Result<()> {
        if lba >= GPT_COUNT as u64 {
            return Err("Setor fora da mídia de instalação");
        }
        dst.copy_from_slice(self.sector(lba as usize));
        Ok(())
    }
}

fn popcount(bytes: &[u8]) -> usize {
    bytes.iter().map(|b| b.count_ones() as usize).sum()
}

fn present(mask: &[u8], sector: usize) -> bool {
    mask[sector / 8] & (1 << (sector % 8)) != 0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::store::crc32;

    pub(crate) fn media() -> Image<'static> {
        static PACKED: std::sync::LazyLock<(Vec<u8>, Vec<u8>)> = std::sync::LazyLock::new(example);
        Image::open(&PACKED.0, &PACKED.1).unwrap()
    }

    fn example() -> (Vec<u8>, Vec<u8>) {
        let mut elf = vec![0xab; 1025];
        elf[..4].copy_from_slice(b"\x7fELF");
        let mut module = vec![0; 512 + BITMAP + 3 * 512];
        module[..16].copy_from_slice(b"GENESIS-IMAGE-V2");
        module[16..20].copy_from_slice(&8388608u32.to_le_bytes());
        module[24..28].copy_from_slice(&2048u32.to_le_bytes());
        module[28..32].copy_from_slice(&1025u32.to_le_bytes());
        let mut raw = vec![0; COUNT * 512];
        raw[2048 * 512..2048 * 512 + elf.len()].copy_from_slice(&elf);
        for (slot, lba) in [0, 2050, COUNT - 1].into_iter().enumerate() {
            module[512 + lba / 8] |= 1 << (lba % 8);
            raw[lba * 512 + 511] = 1;
            let offset = 512 + BITMAP + 512 * slot;
            module[offset..offset + 512].copy_from_slice(&raw[lba * 512..(lba + 1) * 512]);
        }
        module[20..24].copy_from_slice(&crc32(&raw).to_le_bytes());
        (module, elf)
    }

    #[test]
    fn reuses_loaded_kernel_and_preserves_partial_sector() {
        let (module, elf) = example();
        let image = Image::open(&module, &elf).unwrap();
        assert!(image.gpt().is_none());
        let mut sectors = image.sectors();
        assert_eq!(sectors.clone().count(), COUNT);
        assert_eq!(sectors.next().unwrap()[511], 1);
        assert_eq!(sectors.nth(2046), Some(&ZERO));
        assert_eq!(sectors.next().unwrap().as_ptr(), elf.as_ptr());
        assert_eq!(sectors.next().unwrap(), &[0xab; 512]);
        let tail = sectors.next().unwrap();
        assert_eq!((tail[0], tail[511]), (0xab, 1));
        assert_eq!(sectors.last().unwrap()[511], 1);
    }

    #[test]
    fn rejects_truncation_overlap_excess_and_corruption() {
        let (mut module, mut elf) = example();
        for n in [
            0,
            511,
            512,
            512 + BITMAP - 1,
            module.len() - 512,
            module.len() - 1,
        ] {
            assert!(Image::open(&module[..n], &elf).is_none());
        }
        for i in [0, 16, 20, 26, 28, 32, 511, 512, module.len() - 1] {
            module[i] ^= 1;
            assert!(Image::open(&module, &elf).is_none());
            module[i] ^= 1;
        }
        let i = 512 + 2048 / 8;
        module[i] ^= 5; // mantém o número de bits e invade o ELF.
        assert!(Image::open(&module, &elf).is_none());
        module[i] ^= 5;
        for i in [4, 1024] {
            elf[i] ^= 1;
            assert!(Image::open(&module, &elf).is_none());
            elf[i] ^= 1;
        }
        module.extend_from_slice(&ZERO);
        assert!(Image::open(&module, &elf).is_none());
    }

    const FIRST: usize = 8192;

    fn seal(module: &mut [u8], elf: &[u8]) {
        let sha = checksum(module, elf);
        module[32..64].copy_from_slice(sha.as_ref());
    }

    fn combined() -> (Vec<u8>, Vec<u8>, usize) {
        let (v2, elf) = example();
        let bitmap = 512 + v2.len();
        let table = bitmap + GPT_BITMAP;
        let mut bytes = vec![0; table + INDEX];
        bytes[..16].copy_from_slice(b"GENESIS-IMAGE-V3");
        for (slot, n) in bytes[16..32].as_chunks_mut::<4>().0.iter_mut().zip([
            v2.len(),
            GPT_COUNT,
            FIRST,
            elf.len(),
        ]) {
            slot.copy_from_slice(&(n as u32).to_le_bytes());
        }
        bytes[512..bitmap].copy_from_slice(&v2);
        let slots = [0, 1, 7, 8, 511, 512, 1023, 1025, FIRST + 2, GPT_COUNT - 1];
        for (n, i) in slots.into_iter().enumerate() {
            bytes[bitmap + i / 8] |= 1 << (i % 8);
            let mut block = [n as u8 + 1; 512];
            if i == FIRST + 2 {
                block[0] = elf[1024];
            }
            bytes.extend_from_slice(&block);
        }
        for (i, value) in bytes[table..table + COUNTS]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .enumerate()
        {
            let before = slots.partition_point(|&lba| lba < i * GROUP);
            value.copy_from_slice(&(before as u16).to_le_bytes());
        }
        seal(&mut bytes, &elf);
        (bytes, elf, bitmap)
    }

    #[test]
    fn v3_sequential_and_random_access_agree() {
        use zfs::Disk;
        let (module, elf, bitmap) = combined();
        let expected = Image::open(&module[512..bitmap], &elf).unwrap();
        let image = Image::open(&module, &elf).unwrap();
        assert!(image.sectors().eq(expected.sectors()));
        let mut disk = image.gpt().unwrap();
        assert_eq!(Disk::sectors(&disk), GPT_COUNT as u64);
        assert_eq!(disk.sector(FIRST).as_ptr(), elf.as_ptr());
        assert_eq!(disk.sector(FIRST + 2)[0], elf[1024]);
        assert_eq!(disk.sector(FIRST + 2)[511], 9);
        assert_eq!(disk.sector(1024), &ZERO);
        let stream = disk.sectors();
        assert_eq!(stream.clone().count(), GPT_COUNT);
        let mut dst = ZERO;
        for (i, block) in stream.enumerate() {
            disk.read(i as u64, &mut dst).unwrap();
            assert_eq!(block, &dst);
        }
        for i in [GPT_COUNT as u64, u64::MAX] {
            assert!(disk.read(i, &mut dst).is_err());
        }
    }

    #[test]
    fn v3_rejects_corruption_and_invalid_maps_even_with_recomputed_hash() {
        let (module, elf, bitmap) = combined();
        let table = bitmap + GPT_BITMAP;
        let data = table + INDEX;
        for i in [0, 32, 63, 512, bitmap, table, data, module.len() - 1] {
            let mut changed = module.clone();
            changed[i] ^= 1;
            assert!(Image::open(&changed, &elf).is_none());
        }
        let mut changed_elf = elf.clone();
        changed_elf[500] ^= 1;
        assert!(Image::open(&module, &changed_elf).is_none());
        for (i, bits) in [
            (16, 1),
            (20, 1),
            (26, 0xff),
            (28, 1),
            (64, 1),
            (511, 1),
            (512 + 15, 1),
            (512 + 20, 1),
            (bitmap + 1024 / 8, 3), // Move o bloco 1025 para o setor reservado.
            (bitmap + FIRST / 8, 5), // Move a cauda para um bloco do próprio ELF.
            (table + 2, 1),
            (table + COUNTS, 1),
            (data + 8 * 512, 1),
        ] {
            let mut changed = module.clone();
            changed[i] ^= bits;
            seal(&mut changed, &elf);
            assert!(Image::open(&changed, &elf).is_none(), "posição {i}");
        }
        for n in [
            512,
            bitmap,
            table - 1,
            data - 1,
            module.len() - 1,
            module.len() - 512,
            module.len() + 512,
            LIMIT + 1,
        ] {
            let mut changed = module.clone();
            changed.resize(n, 0);
            seal(&mut changed, &elf);
            assert!(Image::open(&changed, &elf).is_none(), "tamanho {n}");
        }
    }

    fn dictionary() -> (Vec<u8>, Vec<u8>, usize) {
        let (mut module, elf, bitmap) = combined();
        let refs = bitmap + GPT_BITMAP + INDEX;
        module[..16].copy_from_slice(b"GENESIS-IMAGE-V4");
        module.truncate(refs);
        // IDs 0 a 2 são os setores da V2. Só os dois últimos são novos.
        for id in [0u16, 1, 2, 3, 3, 0, 2, 4, 1, 4] {
            module.extend_from_slice(&id.to_le_bytes());
        }
        module.resize(refs + 512, 0);
        module.extend_from_slice(&[0x56; 512]);
        module.extend_from_slice(&[0x87; 512]);
        seal(&mut module, &elf);
        (module, elf, refs)
    }

    #[test]
    fn v4_shares_v2_and_gpt_blocks_without_copying() {
        use zfs::Disk;
        let (module, elf, refs) = dictionary();
        let image = Image::open(&module, &elf).unwrap();
        let mut disk = image.gpt().unwrap();
        assert!(core::ptr::eq(
            disk.sector(0),
            image.sectors().next().unwrap()
        ));
        assert!(core::ptr::eq(disk.sector(0), disk.sector(512)));
        assert!(core::ptr::eq(disk.sector(8), disk.sector(511)));
        assert!(core::ptr::eq(disk.sector(1025), disk.sector(GPT_COUNT - 1)));
        assert_eq!(disk.sector(8).as_ptr(), module[refs + 512..].as_ptr());
        assert_eq!(disk.sector(FIRST).as_ptr(), elf.as_ptr());
        assert_eq!(disk.sector(FIRST + 2)[0], elf[1024]);
        let mut dst = ZERO;
        for (i, block) in disk.sectors().enumerate() {
            disk.read(i as u64, &mut dst).unwrap();
            assert_eq!(block, &dst);
        }
    }

    #[test]
    fn v4_rejects_forward_references_padding_missing_and_unused_blocks() {
        let (module, elf, refs) = dictionary();
        for (offset, value) in [
            (0, 4),   // não pode criar 4 antes de criar 3
            (3, 255), // referência fora do dicionário
            (16, 0),  // substitui a cauda do núcleo por um bloco válido diferente
            (20, 1),
            (511, 1), // preenchimento reservado
        ] {
            let mut bad = module.clone();
            bad[refs + offset] = value;
            seal(&mut bad, &elf);
            assert!(Image::open(&bad, &elf).is_none(), "posição {offset}");
        }
        for length in [
            refs + 19,
            refs + 511,
            refs + 1024,
            module.len() - 1,
            module.len() + 512,
        ] {
            let mut bad = module.clone();
            bad.resize(length, 0);
            seal(&mut bad, &elf);
            assert!(Image::open(&bad, &elf).is_none(), "tamanho {length}");
        }
        for offset in [refs, refs + 512, module.len() - 1] {
            let mut bad = module.clone();
            bad[offset] ^= 1;
            assert!(Image::open(&bad, &elf).is_none());
        }
    }

    #[test]
    fn packed_gpt_matches_source_when_provided() {
        use std::io::{BufReader, Read};
        use zfs::Disk;
        let Some(path) = std::env::var_os("GENESIS_GPT_MODULE") else {
            return;
        };
        let module = std::fs::read(path).unwrap();
        let elf = std::fs::read(std::env::var_os("GENESIS_GPT_ELF").unwrap()).unwrap();
        let source = std::fs::File::open(std::env::var_os("GENESIS_GPT_RAW").unwrap()).unwrap();
        let mut raw = BufReader::new(source);
        let mut scratch = alloc::vec![0;Image::workspace(&module)];
        let image = Image::open_in(&module, &elf, &mut scratch).unwrap();
        let mut disk = image.gpt().unwrap();
        let mut expected = ZERO;
        let mut actual = ZERO;
        if let Some(path) = std::env::var_os("GENESIS_V2_RAW") {
            let mut small = BufReader::new(std::fs::File::open(path).unwrap());
            for (i, block) in image.sectors().enumerate() {
                small.read_exact(&mut expected).unwrap();
                assert_eq!(block, &expected, "V2, setor {i}");
            }
            assert_eq!(small.read(&mut expected).unwrap(), 0);
        }
        for (i, block) in disk.sectors().enumerate() {
            raw.read_exact(&mut expected).unwrap();
            disk.read(i as u64, &mut actual).unwrap();
            assert_eq!(block, &expected, "sequencial, setor {i}");
            assert_eq!(actual, expected, "aleatório, setor {i}");
        }
        assert_eq!(raw.read(&mut expected).unwrap(), 0);
    }
}
