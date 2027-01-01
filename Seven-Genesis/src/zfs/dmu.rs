//! Leitura dos objetos ZFS a partir da raiz escolhida pelo uberblock.
//! O perfil admite apenas dnodes de 512 bytes, com até três ponteiros
//! internos. Cada bloco, inclusive indireto, passa pelo leitor verificado.
#![forbid(unsafe_code)]
use super::{block, le64, zap, Disk, Result};
use alloc::vec::Vec;

const SLOT: usize = 512;
const PTR: usize = 128;
const LEVELS: usize = 12;
const DNODE: u8 = 10;
const OBJSET: u8 = 11;
const DSL_DIR: u8 = 12;
const DSL_DATASET: u8 = 16;
const ZNODE: u8 = 17;
const FILE: u8 = 19;
const DIRECTORY: u8 = 20;
const SA: u8 = 44;
const BAD_NODE: &str = "Objeto ZFS inválido ou incompatível";
const BAD_BLOCK: &str = "Bloco ZFS incompatível com o objeto";
const BAD_TREE: &str = "Estrutura do conjunto ZFS inválida";
const BAD_ATTR: &str = "Atributos ZFS ausentes ou incompatíveis";

pub(super) struct Node {
    pub(super) kind: u8,
    pub(super) bonus_type: u8,
    pub(super) bonus: Vec<u8>,
    pub(super) max_block: u64,
    pub(super) block_size: usize,
    indirect: usize,
    levels: usize,
    count: usize,
    pointers: [[u8; PTR]; 3],
    // Durante a enumeração, objetos vizinhos compartilham o bloco de
    // dnodes. Só o metadnode retém a última folha validada, até 16 KiB.
    leaf: core::cell::RefCell<Option<(u64, Vec<u8>)>>,
}

fn pointer(data: &[u8], kind: u8, level: usize) -> Result<()> {
    // blk_prop em ordem little-endian. Tipo nos bits 48..55 e nível em 56..60.
    if data.len() != PTR || data[54] != kind || data[55] as usize & 31 != level {
        return Err(BAD_BLOCK);
    }
    Ok(())
}

impl Node {
    pub(super) fn home_pointer(&self) -> Result<&[u8; 128]> {
        if self.kind != FILE
            || self.file_size()? != 32768
            || self.block_size != 32768
            || self.max_block != 0
            || self.levels != 1
            || self.count != 1
        {
            return Err(BAD_NODE);
        }
        Ok(&self.pointers[0])
    }
}

impl Node {
    fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != SLOT || data[0] == 0 || data[12] != 0 || data[7] & !0x0f != 0 {
            return Err(BAD_NODE);
        }
        let levels = data[2] as usize;
        let count = data[3] as usize;
        let sectors = u16::from_le_bytes([data[8], data[9]]) as usize;
        let extra = u16::from_le_bytes([data[10], data[11]]) as usize;
        if !(1..=LEVELS).contains(&levels)
            || !(1..=3).contains(&count)
            || !(12..=17).contains(&data[1])
            || !(1..=256).contains(&sectors)
            || (levels > 1 && !sectors.is_power_of_two())
        {
            return Err(BAD_NODE);
        }
        let indirect = 1usize << data[1];
        let max_block = le64(data, 16)?;
        let mut limit = count as u64;
        for _ in 1..levels {
            limit = limit.saturating_mul((indirect / PTR) as u64);
        }
        if max_block >= limit || max_block > u64::MAX / (sectors * SLOT) as u64 {
            return Err(BAD_NODE);
        }
        let start = 64 + count * PTR;
        // O ponteiro para spill ocupa o fim do dnode. Nunca o interpretar
        // como conteúdo de bônus, mesmo com comprimentos inconsistentes.
        let end = if data[7] & 4 != 0 { SLOT - PTR } else { SLOT };
        if start + extra > end {
            return Err(BAD_NODE);
        }
        let mut pointers = [[0u8; PTR]; 3];
        pointers[..count].copy_from_slice(data[64..start].as_chunks::<PTR>().0);
        let mut bonus = Vec::new();
        bonus
            .try_reserve_exact(extra)
            .map_err(|_| "Sem memória para o objeto ZFS")?;
        bonus.extend_from_slice(&data[start..start + extra]);
        Ok(Self {
            kind: data[0],
            bonus_type: data[4],
            bonus,
            max_block,
            block_size: sectors * SLOT,
            indirect,
            levels,
            count,
            pointers,
            leaf: core::cell::RefCell::new(None),
        })
    }

    // Converte o índice em um caminho de dígitos na base do número de
    // ponteiros por bloco. Não há recursão nem deslocamentos por 64 ou mais.
    fn path(&self, mut index: u64) -> Result<[usize; LEVELS]> {
        if index > self.max_block {
            return Err(BAD_BLOCK);
        }
        let mut path = [0; LEVELS];
        let fanout = (self.indirect / PTR) as u64;
        for slot in &mut path[..self.levels - 1] {
            *slot = (index % fanout) as usize;
            index /= fanout;
        }
        if index >= self.count as u64 {
            return Err(BAD_BLOCK);
        }
        path[self.levels - 1] = index as usize;
        Ok(path)
    }

    fn descend(
        &self,
        disk: &mut impl Disk,
        path: &[usize; LEVELS],
        stop: usize,
    ) -> Result<[u8; PTR]> {
        let mut bp = self.pointers[path[self.levels - 1]];
        for level in (stop + 1..self.levels).rev() {
            pointer(&bp, self.kind, level)?;
            bp = block::indirect(disk, &bp, self.indirect, path[level - 1])?;
        }
        pointer(&bp, self.kind, stop)?;
        Ok(bp)
    }

    // Extrair apenas os ponteiros que serão consumidos nesta abertura.
    // A janela (4 KiB na pilha) não ocupa espaço no índice residente.
    pub(super) fn copy_file(&self, disk: &mut impl Disk, dst: &mut [u8]) -> Result<()> {
        if dst.len() != self.file_size()? {
            return Err(BAD_BLOCK);
        }
        let blocks = dst.len().div_ceil(self.block_size);
        let mut ptrs = [[0; PTR]; 32];
        let mut at = 0;
        while at < blocks {
            let path = self.path(at as u64)?;
            let first = path[0];
            let batch = (blocks - at).min(ptrs.len());
            let n = if self.levels == 1 {
                let n = batch.min(self.count - first);
                ptrs[..n].copy_from_slice(&self.pointers[first..first + n]);
                n
            } else {
                let parent = self.descend(disk, &path, 1)?;
                let n = batch.min(self.indirect / PTR - first);
                block::indirect_into(disk, &parent, self.indirect, first, &mut ptrs[..n])?;
                n
            };
            for bp in &ptrs[..n] {
                pointer(bp, self.kind, 0)?;
                let start = at * self.block_size;
                let len = (dst.len() - start).min(self.block_size);
                block::read_into(disk, bp, self.block_size, &mut dst[start..start + len])?;
                at += 1;
            }
        }
        Ok(())
    }

    pub(super) fn block(&self, disk: &mut impl Disk, index: u64) -> Result<Vec<u8>> {
        let bp = self.descend(disk, &self.path(index)?, 0)?;
        let data = block::read(disk, &bp)?;
        if data.len() != self.block_size {
            return Err(BAD_BLOCK);
        }
        Ok(data)
    }

    pub(super) fn child(&self, disk: &mut impl Disk, id: u64) -> Result<Node> {
        if self.kind != DNODE || !(1..1u64 << 48).contains(&id) {
            return Err(BAD_NODE);
        }
        let per_block = (self.block_size / SLOT) as u64;
        let index = id / per_block;
        let mut cached = self.leaf.borrow_mut();
        let mut fresh = None;
        if cached.as_ref().is_none_or(|(n, _)| *n != index) {
            *cached = None;
            let block = self.block(disk, index)?;
            if block.len() <= 16 * 1024 {
                *cached = Some((index, block));
            } else {
                fresh = Some(block);
            }
        }
        let data = fresh
            .as_ref()
            .or_else(|| cached.as_ref().map(|(_, v)| v))
            .ok_or(BAD_NODE)?;
        let start = (id % per_block) as usize * SLOT;
        // Em pools com dnodes grandes um índice pode cair dentro de um
        // objeto anterior. Recusar esse formato antes de ler a posição.
        if data[..start]
            .as_chunks::<SLOT>()
            .0
            .iter()
            .any(|slot| slot[12] != 0)
        {
            return Err(BAD_NODE);
        }
        Self::parse(&data[start..start + SLOT])
    }

    // O ZPL fixa modo e tamanho como dois inteiros consecutivos. No formato
    // SA o deslocamento segue o cabeçalho variável, em múltiplos de 8 bytes.
    fn attributes(&self) -> Result<(u64, u64)> {
        let start = match self.bonus_type {
            ZNODE => 72,
            SA if self.bonus.len() >= 8 && self.bonus[..4] == 0x002f505au32.to_le_bytes() => {
                let layout = u16::from_le_bytes([self.bonus[4], self.bonus[5]]);
                let size = ((layout >> 10) as usize) * 8;
                if size == 0 || layout & 1023 < 2 {
                    return Err(BAD_ATTR);
                }
                size
            }
            _ => return Err(BAD_ATTR),
        };
        let fields = self.bonus.get(start..start + 16).ok_or(BAD_ATTR)?;
        Ok((le64(fields, 0)?, le64(fields, 8)?))
    }

    pub(super) fn is_dir(&self) -> Result<bool> {
        match (self.kind, self.attributes()?.0 & 0o170000) {
            (DIRECTORY, 0o040000) => Ok(true),
            (FILE, 0o100000) => Ok(false),
            _ => Err(BAD_ATTR),
        }
    }

    pub(super) fn file_size(&self) -> Result<usize> {
        let (mode, size) = self.attributes()?;
        if self.kind != FILE
            || mode & 0o170000 != 0o100000
            || (size > 0 && (size - 1) / self.block_size as u64 > self.max_block)
        {
            return Err(BAD_ATTR);
        }
        usize::try_from(size).map_err(|_| BAD_ATTR)
    }
}

fn meta(disk: &mut impl Disk, bp: &[u8], kind: u64) -> Result<Node> {
    pointer(bp, OBJSET, 0)?;
    let data = block::read(disk, bp)?;
    // Os 512 bytes do metadnode são seguidos pelo cabeçalho de 192 bytes
    // do log de intenções. Não reproduzimos transações pendentes.
    if !matches!(data.len(), 1024 | 2048 | 4096)
        || le64(&data, 704)? != kind
        || le64(&data, 664)? & 1 != 0
        || data[0] != DNODE
    {
        return Err(BAD_TREE);
    }
    Node::parse(&data[..SLOT])
}

fn dsl(node: &Node, kind: u8) -> Result<&[u8]> {
    // Objetos DSL convertidos para mapas ZAP de metadados conservam o
    // mesmo tipo e layout do bônus. 0xc4 é DMU_OTN_ZAP_METADATA.
    if node.bonus_type != kind || (node.kind != kind && node.kind != 0xc4) {
        return Err(BAD_TREE);
    }
    Ok(&node.bonus)
}

pub(super) fn root(disk: &mut impl Disk, root_bp: &[u8]) -> Result<(Node, u64)> {
    let mos = meta(disk, root_bp, 1)?;
    let objects = mos.child(disk, 1)?;
    if objects.kind != 1 {
        return Err(BAD_TREE);
    }
    let dir_id = zap(disk, &objects, "root_dataset")?;
    let dir = mos.child(disk, dir_id)?;
    let props = dsl(&dir, DSL_DIR)?;
    if le64(props, 16)? != 0 {
        return Err(BAD_TREE);
    }
    let dataset = mos.child(disk, le64(props, 8)?)?;
    let props = dsl(&dataset, DSL_DATASET)?;
    // Só o conjunto atual do diretório indicado, não uma fotografia.
    if le64(props, 0)? != dir_id || le64(props, 24)? != 0 {
        return Err(BAD_TREE);
    }
    drop(mos);
    let zpl = meta(disk, props.get(128..256).ok_or(BAD_TREE)?, 2)?;
    let master = zpl.child(disk, 1)?;
    if master.kind != 21 {
        return Err(BAD_TREE);
    }
    let id = zap(disk, &master, "ROOT")?;
    if !zpl.child(disk, id)?.is_dir()? {
        return Err(BAD_TREE);
    }
    Ok((zpl, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(kind: u8, bonus_type: u8, bonus_len: u16) -> [u8; SLOT] {
        let mut h = [0; SLOT];
        h[..5].copy_from_slice(&[kind, 14, 1, 1, bonus_type]);
        h[8..10].copy_from_slice(&1u16.to_le_bytes());
        h[10..12].copy_from_slice(&bonus_len.to_le_bytes());
        h
    }

    #[test]
    fn rejeita_cabecalho_incompleto_e_bonus_fora_do_dnode() {
        let mut h = header(DSL_DATASET, DSL_DATASET, 320);
        for len in 0..SLOT {
            assert!(Node::parse(&h[..len]).is_err());
        }
        let n = Node::parse(&h).unwrap();
        assert_eq!(dsl(&n, DSL_DATASET).unwrap().len(), 320);
        assert!(dsl(&n, DSL_DIR).is_err());
        for (i, invalid) in [
            (0, 0),
            (1, 11),
            (1, 18),
            (2, 0),
            (2, 13),
            (3, 0),
            (3, 2),
            (3, 4),
            (7, 4),
            (7, 16),
            (8, 0),
            (9, 1),
            (10, 65),
            (12, 1),
            (16, 1),
        ] {
            let mut bad = h;
            bad[i] = invalid;
            assert!(Node::parse(&bad).is_err(), "campo {i} com {invalid}");
        }
        h[0] = 0xc4;
        assert_eq!(
            dsl(&Node::parse(&h).unwrap(), DSL_DATASET).unwrap().len(),
            320
        );
    }

    #[test]
    fn caminho_indireto_com_limite_de_niveis() {
        let mut h = header(DNODE, 0, 0);
        h[1..4].copy_from_slice(&[12, 3, 3]);
        h[16..24].copy_from_slice(&3071u64.to_le_bytes());
        let n = Node::parse(&h).unwrap();
        assert_eq!(&n.path(1024 + 65).unwrap()[..3], &[1, 2, 1]);
        assert_eq!(&n.path(3071).unwrap()[..3], &[31, 31, 2]);
        assert!(n.path(3072).is_err());
        assert!(n.path(u64::MAX).is_err());
        h[16..24].copy_from_slice(&3072u64.to_le_bytes());
        assert!(Node::parse(&h).is_err());
        h[1..4].copy_from_slice(&[17, 12, 1]);
        let last = u64::MAX / 512 - 1;
        h[16..24].copy_from_slice(&last.to_le_bytes());
        let deep = Node::parse(&h).unwrap();
        assert_eq!(deep.path(last).unwrap()[0], 1022);
    }

    #[test]
    fn arquivo_legado_e_sa_com_cabecalho_variavel() {
        let mut h = header(FILE, ZNODE, 264);
        h[264..272].copy_from_slice(&0o100644u64.to_le_bytes());
        h[272..280].copy_from_slice(&48u64.to_le_bytes());
        let old = Node::parse(&h).unwrap();
        assert_eq!(old.is_dir(), Ok(false));
        assert_eq!(old.file_size(), Ok(48));
        h[272..280].copy_from_slice(&513u64.to_le_bytes());
        assert!(Node::parse(&h).unwrap().file_size().is_err());
        for units in [1u16, 2, 3] {
            let mut h = header(DIRECTORY, SA, 128);
            let start = 192 + units as usize * 8;
            h[192..196].copy_from_slice(&0x002f505au32.to_le_bytes());
            h[196..198].copy_from_slice(&((units << 10) | 2).to_le_bytes());
            h[start..start + 8].copy_from_slice(&0o040755u64.to_le_bytes());
            let dir = Node::parse(&h).unwrap();
            assert_eq!(dir.is_dir(), Ok(true));
            assert!(dir.file_size().is_err());
            h[0] = FILE;
            assert!(Node::parse(&h).unwrap().is_dir().is_err());
            h[start..start + 8].copy_from_slice(&0o100644u64.to_le_bytes());
            h[start + 8..start + 16].copy_from_slice(&21u64.to_le_bytes());
            assert_eq!(Node::parse(&h).unwrap().file_size(), Ok(21));
            h[197] = 0xfc;
            assert!(Node::parse(&h).unwrap().file_size().is_err());
            h[197] = 0;
            assert!(Node::parse(&h).unwrap().file_size().is_err());
        }
    }

    #[test]
    fn janela_sequencial_respeita_a_troca_de_bloco_pai_e_a_cauda() {
        struct Fake {
            bytes: Vec<u8>,
            reads: usize,
        }
        impl Disk for Fake {
            fn sectors(&self) -> u64 {
                16384
            }
            fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
                let n = lba.checked_sub(8192).ok_or(BAD_BLOCK)? as usize;
                *dst = *self.bytes.as_chunks::<512>().0.get(n).ok_or(BAD_BLOCK)?;
                self.reads += 1;
                Ok(())
            }
        }
        // 33 blocos de dados sob dois indiretos de 32, mais a raiz.
        fn bp(data: &[u8], start: u64, level: u8) -> [u8; PTR] {
            let mut ptr = [0; PTR];
            let count = (data.len() / 512) as u8;
            ptr[0] = count;
            ptr[8..16].copy_from_slice(&start.to_le_bytes());
            ptr[48] = count - 1;
            ptr[50] = count - 1;
            ptr[52..56].copy_from_slice(&[2, 8, FILE, 128 + level]);
            ptr[80] = 3;
            for (src, dest) in crate::zfs::sha256(data)
                .as_chunks::<8>()
                .0
                .iter()
                .zip(ptr[96..].as_chunks_mut::<8>().0)
            {
                *dest = u64::from_be_bytes(*src).to_le_bytes();
            }
            ptr
        }
        let mut disk = Fake {
            bytes: Vec::new(),
            reads: 0,
        };
        let mut leaves = [[0u8; 4096]; 2];
        for i in 0..33 {
            let sector = [i as u8; 512];
            let offset = i % 32 * PTR;
            leaves[i / 32][offset..offset + PTR].copy_from_slice(&bp(&sector, i as u64, 0));
            disk.bytes.extend_from_slice(&sector);
        }
        let mut root = [0u8; 4096];
        for (dst, leaf) in root.as_chunks_mut::<PTR>().0.iter_mut().zip(leaves) {
            *dst = bp(&leaf, (disk.bytes.len() / 512) as u64, 1);
            disk.bytes.extend_from_slice(&leaf);
        }
        let mut h = header(FILE, ZNODE, 264);
        h[1..3].copy_from_slice(&[12, 3]);
        h[16..24].copy_from_slice(&32u64.to_le_bytes());
        h[64..192].copy_from_slice(&bp(&root, (disk.bytes.len() / 512) as u64, 2));
        let size = 32 * 512 + 11;
        h[264..272].copy_from_slice(&0o100644u64.to_le_bytes());
        h[272..280].copy_from_slice(&(size as u64).to_le_bytes());
        disk.bytes.extend_from_slice(&root);
        let file = Node::parse(&h).unwrap();
        let mut dst = alloc::vec![0;size];
        assert!(file.copy_file(&mut disk, &mut dst[1..]).is_err());
        assert_eq!(disk.reads, 0);
        file.copy_file(&mut disk, &mut dst).unwrap();
        assert_eq!(dst, disk.bytes[..size]);
        assert_eq!(disk.reads, 33 + 2 * 8 + 2 * 8);
        disk.bytes[size + 17] ^= 1;
        assert!(file.copy_file(&mut disk, &mut dst).is_err());
        disk.bytes[size + 17] ^= 1;
        disk.bytes[41 * 512 + 21] ^= 1;
        assert!(file.copy_file(&mut disk, &mut dst).is_err());
    }

    #[test]
    fn ponteiro_deve_corresponder_ao_tipo_e_nivel() {
        let mut bp = [0u8; PTR];
        bp[54] = DNODE;
        bp[55] = 0x82;
        assert_eq!(pointer(&bp, DNODE, 2), Ok(()));
        assert!(pointer(&bp, DNODE, 0).is_err());
        assert!(pointer(&bp, OBJSET, 2).is_err());
        assert!(pointer(&bp[..127], DNODE, 2).is_err());
    }
}
