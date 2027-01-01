//! Catálogo somente leitura da raiz FAT16. Endereços em setores de 512 bytes.
#![forbid(unsafe_code)]

use alloc::vec::Vec;

type Sector = [u8; 512];
type Reader<'a> = dyn FnMut(u32, &mut Sector) -> bool + 'a;
type Check<T> = Result<T, &'static str>;

const SMALL_LIMIT: usize = 128 * 1024;
const ELF_LIMIT: usize = 3 * 1024 * 1024;
const CATALOG_LIMIT: usize = 8 * 1024 * 1024;
const NO_MEMORY: &str = "Sem memoria para o catalogo FAT16";
const FULL: &str = "Limite do catalogo FAT16";
const TOO_LARGE: &str = "Arquivo grande demais";
const PAGE: usize = 4096;
const BAD_VOLUME: &str = "Volume FAT16 invalido";
const BAD_CHAIN: &str = "Cadeia FAT16 invalida";

// Todos os campos abaixo são lidos em deslocamentos fixos de setores ou entradas.
fn short(s: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([s[i], s[i + 1]])
}

fn long(s: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([s[i], s[i + 1], s[i + 2], s[i + 3]])
}

fn sector(read: &mut Reader<'_>, lba: u32, buf: &mut Sector) -> Check<()> {
    if read(lba, buf) {
        Ok(())
    } else {
        Err("Falha ao ler o disco")
    }
}

#[derive(Clone, Copy, Default)]
pub struct Entry {
    pub name: [u8; 11],
    first: u16,
    size: usize,
}

impl Entry {
    fn reservation(self) -> Check<usize> {
        let limit = match &self.name[8..] {
            b"ELF" | b"   " => ELF_LIMIT,
            _ => SMALL_LIMIT,
        };
        if self.size > limit {
            return Err(TOO_LARGE);
        }
        if self.size == 0 {
            return Err("Arquivo vazio");
        }
        Ok(self.size.next_multiple_of(PAGE))
    }
}

pub struct Volume {
    // Um par por setor consultável. O campo FAT16 tem no máximo 65.536
    // entradas, independentemente do tamanho de FAT declarado no disco.
    cache: Vec<Option<[Sector; 2]>>,
    remaining: usize,
    fat: u32,
    fat_size: u32,
    copies: u32,
    root: u32,
    data: u32,
    sectors_per_cluster: u32,
    clusters: u32,
}

impl Volume {
    fn open(read: &mut Reader<'_>, buf: &mut Sector) -> Check<Self> {
        sector(read, 0, buf)?;
        if short(buf, 510) != 0xaa55 {
            return Err(BAD_VOLUME);
        }
        let (start, partition_size) = if short(buf, 11) == 512 && matches!(buf[0], 0xeb | 0xe9) {
            (0, u32::MAX)
        } else {
            let start = long(buf, 454);
            let size = long(buf, 458);
            if !matches!(buf[446], 0 | 0x80)
                || !matches!(buf[450], 4 | 6 | 0x0e)
                || start == 0
                || size == 0
                || start.checked_add(size).is_none()
            {
                return Err(BAD_VOLUME);
            }
            sector(read, start, buf)?;
            (start, size)
        };
        let spc = u32::from(buf[13]);
        let reserved = u32::from(short(buf, 14));
        let copies = u32::from(buf[16]);
        let entries = u32::from(short(buf, 17));
        let size = match (u32::from(short(buf, 19)), long(buf, 32)) {
            (0, n) | (n, 0) => n,
            _ => return Err(BAD_VOLUME),
        };
        let media = buf[21];
        let fat_size = u32::from(short(buf, 22));
        if short(buf, 510) != 0xaa55
            || !matches!(buf[0], 0xeb | 0xe9)
            || short(buf, 11) != 512
            || !spc.is_power_of_two()
            || reserved == 0
            || !matches!(copies, 1 | 2)
            || entries == 0
            || !entries.is_multiple_of(16)
            || !matches!(media, 0xf0 | 0xf8..=0xff)
            || fat_size == 0
            || size > partition_size
        {
            return Err(BAD_VOLUME);
        }

        // Os três tamanhos são limitados por campos de 16 bits e duas FATs.
        let overhead = reserved + copies * fat_size + entries / 16;
        let clusters = size.checked_sub(overhead).ok_or(BAD_VOLUME)? / spc;
        if !(4085..65525).contains(&clusters) || fat_size * 256 < clusters + 2 {
            return Err(BAD_VOLUME);
        }
        // A leitura da última posição verifica a extensão declarada do volume.
        // start + size já foi limitado pelo contêiner acima.
        sector(read, start + size - 1, buf)?;
        let fat = start + reserved;
        let root = fat + copies * fat_size;
        let count = (clusters + 2).div_ceil(256) as usize;
        let mut cache = Vec::new();
        cache.try_reserve_exact(count).map_err(|_| NO_MEMORY)?;
        cache.resize(count, None);
        let first = cache[0].insert([[0; 512]; 2]);
        for copy in 0..copies {
            let head = &mut first[copy as usize];
            sector(read, fat + copy * fat_size, head)?;
            if head[0] != media || head[1] != 0xff || short(head, 2) & 0x3fff != 0x3fff {
                return Err(BAD_VOLUME);
            }
        }
        Ok(Self {
            cache,
            remaining: CATALOG_LIMIT,
            fat,
            fat_size,
            copies,
            root,
            data: start + overhead,
            sectors_per_cluster: spc,
            clusters,
        })
    }

    fn next(&mut self, read: &mut Reader<'_>, cluster: u16) -> Check<u16> {
        let index = u32::from(cluster) / 256;
        let cached = self.cache.get_mut(index as usize).ok_or(BAD_CHAIN)?;
        let page = if let Some(copies) = cached {
            copies
        } else {
            let mut copies = [[0; 512]; 2];
            for copy in 0..self.copies {
                sector(
                    read,
                    self.fat + index + copy * self.fat_size,
                    &mut copies[copy as usize],
                )?;
            }
            cached.insert(copies)
        };
        let offset = (cluster as usize % 256) * 2;
        let next = short(&page[0], offset);
        if self.copies == 2 && short(&page[1], offset) != next {
            return Err("Copias da FAT divergentes");
        }
        Ok(next)
    }

    /// O destino só passa para o catálogo depois que o último setor é lido.
    /// A cota debitada inclui as páginas que não podem ser devolvidas se
    /// houver erro de E/S durante a cópia.
    pub fn read_file<'a>(
        &mut self,
        read: &mut Reader<'_>,
        file: Entry,
        allocate: impl FnOnce(usize) -> Check<&'a mut [u8]>,
    ) -> Check<&'a [u8]> {
        let charge = file.reservation()?;
        let remaining = self.remaining.checked_sub(charge).ok_or(FULL)?;
        let needed = file.size.div_ceil(self.sectors_per_cluster as usize * 512);
        // Uma única passagem, no máximo 6.144 IDs. Como a FAT fica em cache,
        // um ciclo nunca alcança o marcador de fim exigido após o último ID.
        let mut chain = Vec::new();
        chain.try_reserve_exact(needed).map_err(|_| NO_MEMORY)?;
        let mut id = file.first;
        for _ in 0..needed {
            if !(2..0xfff0).contains(&id) || u32::from(id) - 2 >= self.clusters {
                return Err(BAD_CHAIN);
            }
            chain.push(id);
            id = self.next(read, id)?;
        }
        if id < 0xfff8 {
            return Err(BAD_CHAIN);
        }
        let dst = allocate(file.size)?;
        self.remaining = remaining;
        let dst = dst.get_mut(..file.size).ok_or(TOO_LARGE)?;
        let mut buf = [0; 512];
        let mut chunks = dst.chunks_mut(512);
        for cluster in chain {
            let first = self.data + (u32::from(cluster) - 2) * self.sectors_per_cluster;
            for lba in first..first + self.sectors_per_cluster {
                let Some(chunk) = chunks.next() else { break };
                sector(read, lba, &mut buf)?;
                chunk.copy_from_slice(&buf[..chunk.len()]);
            }
        }
        Ok(dst)
    }
}

/// Lista os nomes curtos dos arquivos regulares do diretório raiz.
pub fn list(read: &mut Reader<'_>, mut visit: impl FnMut(Entry)) -> Check<Volume> {
    let mut buf = [0u8; 512];
    let volume = Volume::open(read, &mut buf)?;
    for lba in volume.root..volume.data {
        sector(read, lba, &mut buf)?;
        for entry in buf.as_chunks::<32>().0 {
            if entry[0] == 0 {
                return Ok(volume);
            }
            if entry[0] == 0xe5 || entry[11] & 0xde != 0 || short(entry, 20) != 0 {
                continue;
            }
            let name: &[u8; 11] = entry[..11].try_into().map_err(|_| BAD_VOLUME)?;
            if name[0] != b' '
                && name
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || b"_ -~+".contains(b))
            {
                visit(Entry {
                    name: *name,
                    first: short(entry, 26),
                    size: long(entry, 28) as usize,
                })
            }
        }
    }
    Ok(volume)
}

#[cfg(test)]
fn read_file(read: &mut Reader<'_>, name: &[u8; 11], dst: &mut [u8]) -> Check<usize> {
    let mut chosen = None;
    let mut vol = list(read, |entry| {
        if &entry.name == name {
            chosen = Some(entry);
        }
    })?;
    let file = chosen.ok_or("Arquivo nao encontrado")?;
    vol.read_file(read, file, |_| Ok(dst)).map(<[u8]>::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NAME: &[u8; 11] = b"TESTE   EXE";
    const ROOT: u32 = 1 + 2 * 32;
    const DATA: u32 = ROOT + 32;
    const TOTAL: u32 = 32768;

    // Disco esparso de 16 MiB, 4 setores/cluster. Cadeia fragmentada 2 -> 5.
    fn disk(lba: u32, b: &mut Sector) -> bool {
        b.fill(0);
        match lba {
            0 => {
                b[0] = 0xeb;
                b[11..13].copy_from_slice(&512u16.to_le_bytes());
                b[13] = 4;
                b[14] = 1;
                b[16] = 2;
                b[17..19].copy_from_slice(&512u16.to_le_bytes());
                b[19..21].copy_from_slice(&(TOTAL as u16).to_le_bytes());
                b[21] = 0xf8;
                b[22] = 32;
                b[510..].copy_from_slice(&[0x55, 0xaa]);
            }
            1 | 33 => {
                b[..6].copy_from_slice(&[0xf8, 255, 255, 255, 5, 0]);
                b[10..12].copy_from_slice(&[255, 255]);
            }
            ROOT => {
                b[0] = 0xe5;
                b[32..43].copy_from_slice(NAME);
                b[43] = 0x20;
                b[58] = 2;
                b[60..64].copy_from_slice(&2049u32.to_le_bytes());
            }
            n if n >= TOTAL => return false,
            n if n >= DATA => b.fill((n - DATA) as u8),
            _ => {}
        }
        true
    }

    #[test]
    fn fragmentado_e_sem_sobrescrever_a_cauda() {
        let mut dst = [0xcc; 2050];
        assert_eq!(read_file(&mut disk, NAME, &mut dst), Ok(2049));
        assert_eq!([dst[0], dst[2047], dst[2048], dst[2049]], [0, 3, 12, 0xcc]);
        assert!(read_file(&mut disk, NAME, &mut dst[..2048]).is_err());
        assert!(read_file(&mut disk, b"OUTRO   ELF", &mut dst).is_err());
    }

    #[test]
    fn primeira_particao() {
        let mut reader = |lba: u32, b: &mut Sector| {
            if lba == 0 {
                b.fill(0);
                b[450] = 6;
                b[454..458].copy_from_slice(&2048u32.to_le_bytes());
                b[458..462].copy_from_slice(&TOTAL.to_le_bytes());
                b[510..].copy_from_slice(&[0x55, 0xaa]);
                true
            } else {
                disk(lba - 2048, b)
            }
        };
        assert_eq!(read_file(&mut reader, NAME, &mut [0; 2049]), Ok(2049));
    }

    #[test]
    fn rejeita_volume_ou_diretorio_invalido() {
        for (lba, pos, val) in [
            (0, 13, 3),
            (0, 14, 0),
            (0, 16, 0),
            (0, 22, 1),
            (0, 510, 0),
            (1, 0, 0),
            (33, 4, 6),
            (ROOT, 43, 0x10),
            (ROOT, 43, 15),
            (ROOT, 58, 1),
            (ROOT, 63, 1),
        ] {
            let mut reader = |n, b: &mut Sector| {
                if !disk(n, b) {
                    return false;
                }
                if n == lba {
                    b[pos] = val;
                }
                true
            };
            assert!(read_file(&mut reader, NAME, &mut [0; 2049]).is_err());
        }
    }

    #[test]
    fn rejeita_cadeias_invalidas_e_leituras_incompletas() {
        for (pos, val) in [
            (4, 2u16),
            (4, 0),
            (4, 0xfff7),
            (4, 0xfff8),
            (4, 9000),
            (10, 6),
            (10, 0xfff0),
        ] {
            let mut reader = |n, b: &mut Sector| {
                if !disk(n, b) {
                    return false;
                }
                if n == 1 || n == 33 {
                    b[pos..pos + 2].copy_from_slice(&val.to_le_bytes());
                }
                true
            };
            assert_eq!(read_file(&mut reader, NAME, &mut [0; 2049]), Err(BAD_CHAIN));
        }
        for missing in [0, 1, 33, ROOT, DATA, DATA + 12, TOTAL - 1] {
            let mut reader = |n, b: &mut Sector| n != missing && disk(n, b);
            assert!(read_file(&mut reader, NAME, &mut [0; 2049]).is_err());
        }
    }

    const FAT_SIZE: u32 = 128;
    const BIG_ROOT: u32 = 1 + 2 * FAT_SIZE;
    const BIG_DATA: u32 = BIG_ROOT + 32;

    // Um setor por cluster. O maior ELF usa 6.144 clusters e percorre
    // 25 setores em cada cópia da FAT. Dados gerados sem imagem real.
    fn large(lba: u32, b: &mut Sector, size: usize) -> bool {
        if !disk(lba, b) {
            return false;
        }
        match lba {
            0 => {
                b[13] = 1;
                b[22] = FAT_SIZE as u8;
            }
            1..BIG_ROOT => {
                let page = (lba - 1) % FAT_SIZE;
                let last = size.div_ceil(512) as u32 + 1;
                for (i, pair) in b.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let id = page * 256 + i as u32;
                    let value = match id {
                        0 => 0xfff8,
                        1 => 0xffff,
                        n if n < last => n as u16 + 1,
                        n if n == last => 0xffff,
                        _ => 0,
                    };
                    pair.copy_from_slice(&value.to_le_bytes());
                }
            }
            BIG_ROOT => {
                b.fill(0);
                b[..11].copy_from_slice(b"BUSYBOX ELF");
                b[11] = 0x20;
                b[26] = 2;
                b[28..32].copy_from_slice(&(size as u32).to_le_bytes());
            }
            n if n >= BIG_DATA => b.fill((n - BIG_DATA) as u8),
            _ => b.fill(0),
        }
        true
    }

    #[test]
    fn elf_de_tres_mib_uma_leitura_por_setor_da_fat() {
        let mut visits = [0u8; (FAT_SIZE * 2) as usize];
        let mut payload = 0;
        let mut read = |lba: u32, b: &mut Sector| {
            if (1..BIG_ROOT).contains(&lba) {
                visits[(lba - 1) as usize] += 1;
            }
            if (BIG_DATA..TOTAL - 1).contains(&lba) {
                payload += 1;
            }
            large(lba, b, ELF_LIMIT)
        };
        let mut out = vec![0xcc; ELF_LIMIT + 1];
        assert_eq!(
            read_file(&mut read, b"BUSYBOX ELF", &mut out),
            Ok(ELF_LIMIT)
        );
        assert_eq!(payload, 6144);
        assert_eq!(visits.iter().filter(|&&n| n == 1).count(), 50);
        assert!(visits.iter().all(|&n| n <= 1));
        for (i, sector) in out[..ELF_LIMIT].as_chunks::<512>().0.iter().enumerate() {
            assert!(sector.iter().all(|&b| b == i as u8));
        }
        assert_eq!(out[ELF_LIMIT], 0xcc);
    }

    #[test]
    fn limites_por_formato_e_de_paginas_do_catalogo() {
        for (name, max) in [
            (*b"BUSYBOX ELF", ELF_LIMIT),
            (*b"DATE       ", ELF_LIMIT),
            (*b"PROVA   EXE", SMALL_LIMIT),
            (*b"PROVA   APK", SMALL_LIMIT),
        ] {
            let mut entry = Entry {
                name,
                size: max,
                first: 2,
            };
            assert_eq!(entry.reservation(), Ok(max));
            entry.size += 1;
            assert_eq!(entry.reservation(), Err(TOO_LARGE));
            entry.size = 0;
            assert!(entry.reservation().is_err());
        }
        // Duas leituras da mesma cadeia consomem duas reservas físicas.
        let mut size = ELF_LIMIT;
        let mut vol = list(&mut |n, b| large(n, b, size), |_| {}).unwrap();
        let mut out = vec![0u8; size];
        let file = Entry {
            name: *b"BUSYBOX ELF",
            size,
            first: 2,
        };
        for _ in 0..2 {
            let data = vol
                .read_file(&mut |n, b| large(n, b, size), file, |n| Ok(&mut out[..n]))
                .unwrap();
            assert_eq!(data.len(), size);
        }
        assert_eq!(vol.remaining, CATALOG_LIMIT - 2 * size);
        assert_eq!(
            vol.read_file(&mut |_, _| panic!(), file, |_| panic!()),
            Err(FULL)
        );
        // Reutiliza o trecho final da mesma cadeia, com último setor parcial.
        let start = 2 + ((size - vol.remaining) / 512) as u16;
        size = vol.remaining - 1;
        let tail = Entry {
            first: start,
            size,
            ..file
        };
        let data = vol
            .read_file(&mut |n, b| large(n, b, ELF_LIMIT), tail, |n| {
                Ok(&mut out[..n])
            })
            .unwrap();
        assert_eq!(data.len(), size);
        assert_eq!(vol.remaining, 0);
        assert_eq!(
            vol.read_file(
                &mut |_, _| panic!(),
                Entry { size: 1, ..file },
                |_| panic!()
            ),
            Err(FULL)
        );
    }

    #[test]
    fn cadeia_longa_invalida_nao_aloca_carga() {
        for cycle in [true, false] {
            let mut read = |lba: u32, b: &mut Sector| {
                assert!(lba < BIG_DATA || lba == TOTAL - 1);
                if !large(lba, b, ELF_LIMIT) {
                    return false;
                }
                if lba == 1 + 24 + FAT_SIZE || (cycle && lba == 1 + 24) {
                    // Último cluster aponta de volta ao primeiro.
                    b[2..4].copy_from_slice(&2u16.to_le_bytes());
                }
                true
            };
            let mut vol = list(&mut read, |_| {}).unwrap();
            let file = Entry {
                name: *b"BUSYBOX ELF",
                size: ELF_LIMIT,
                first: 2,
            };
            let error = if cycle {
                BAD_CHAIN
            } else {
                "Copias da FAT divergentes"
            };
            assert_eq!(vol.read_file(&mut read, file, |_| panic!()), Err(error));
            assert_eq!(vol.remaining, CATALOG_LIMIT);
        }
    }

    #[test]
    fn erros_de_memoria_e_disco_nao_expoem_carga_parcial() {
        let mut file = Entry::default();
        let mut vol = list(&mut disk, |f| file = f).unwrap();
        assert_eq!(
            vol.read_file(&mut disk, file, |_| Err(NO_MEMORY)),
            Err(NO_MEMORY)
        );
        assert_eq!(vol.remaining, CATALOG_LIMIT);
        let mut out = [0u8; 2049];
        let mut bad = |n, b: &mut Sector| n != DATA + 12 && disk(n, b);
        assert_eq!(
            vol.read_file(&mut bad, file, |_| Ok(&mut out)),
            Err("Falha ao ler o disco")
        );
        // A alocação foi efetuada antes da falha de E/S e não é reciclável.
        assert_eq!(vol.remaining, CATALOG_LIMIT - PAGE);
        assert_eq!(
            vol.read_file(&mut disk, file, |_| Ok(&mut out)).unwrap()[2048],
            12
        );
        assert_eq!(vol.remaining, CATALOG_LIMIT - PAGE * 2);
    }
}
