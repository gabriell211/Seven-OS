//! Etiquetas de vdev, nvlist XDR e seleção de uberblock. Leitura somente
//! de pool exportado, de uma folha, sem recursos de formato posteriores a v28.
#![forbid(unsafe_code)]
use super::{le64, Disk, Result};
use alloc::vec::Vec;
use ring::digest::{Context, SHA256};

const BAD: &str = "Etiqueta ZFS inválida";
const ECK: u64 = 0x0210_da7a_b10c_7a11;
const MAGIC: u64 = 0x00ba_b10c;
const LABEL: u64 = 512; // setores
const RING: usize = 128 * 1024;
const PHYSICAL: usize = 112 * 1024;

type Sector = [u8; 512];

// Reter somente os setores usados pela nvlist. Um registro pode cruzar
// setores ou ocupar quase a etiqueta inteira. O cursor só decide quantos
// bytes guardar. Nv::get valida o XDR depois de conferir o checksum.
struct Prefix {
    bytes: Vec<u8>,
    next: usize,
}

impl Prefix {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            next: 12,
        }
    }

    fn append(&mut self, sector: &Sector) -> Result<()> {
        if self.next == 0 {
            return Ok(());
        }
        let end = self.bytes.len() + 512;
        if end > PHYSICAL {
            return Err(BAD);
        }
        if end > self.bytes.capacity() {
            let size = (self.next + 8)
                .next_multiple_of(512)
                .max(1024)
                .max(end)
                .min(PHYSICAL);
            self.bytes
                .try_reserve_exact(size - self.bytes.len())
                .map_err(|_| "Sem memória para a etiqueta ZFS")?;
        }
        self.bytes.extend_from_slice(sector);
        while self.next + 8 <= end {
            let size = be32(&self.bytes, self.next)?;
            if size < 20 || !size.is_multiple_of(4) || size > PHYSICAL - self.next {
                // Sentinela de fim ou tamanho inválido. O decodificador
                // fará a distinção. O restante ainda entra no SHA-256.
                self.next = 0;
                break;
            }
            self.next += size;
        }
        Ok(())
    }
}

/// O chamador já leu o primeiro setor, usado para filtrar o anel. Somente
/// a parte necessária para o decodificador XDR é mantida após a leitura.
fn verified(
    disk: &mut impl Disk,
    first: u64,
    len: usize,
    head: &Sector,
    mut prefix: Option<&mut Prefix>,
) -> Result<bool> {
    debug_assert!(len >= 1024 && len.is_multiple_of(512));
    let mut ctx = Context::new(&SHA256);
    if let Some(p) = prefix.as_deref_mut() {
        p.append(head)?;
    }
    ctx.update(head);
    let mut sector = [0; 512];
    for i in 1..len / 512 {
        if disk.read(first + i as u64, &mut sector).is_err() {
            return Ok(false);
        }
        if let Some(p) = prefix.as_deref_mut() {
            p.append(&sector)?;
        }
        if i == len / 512 - 1 {
            if le64(&sector, 472) != Ok(ECK) {
                return Ok(false);
            }
            // O verificador no lugar do checksum é o endereço em bytes
            // dentro do vdev. A multiplicação não pode aceitar wraparound.
            let Some(offset) = first.checked_mul(512) else {
                return Ok(false);
            };
            ctx.update(&sector[..480]);
            ctx.update(&offset.to_le_bytes());
            ctx.update(&[0; 24]);
            let digest = ctx.finish();
            return Ok(digest
                .as_ref()
                .as_chunks::<8>()
                .0
                .iter()
                .zip(sector[480..].as_chunks::<8>().0)
                .all(|(computed, stored)| {
                    u64::from_be_bytes(*computed) == u64::from_le_bytes(*stored)
                }));
        }
        ctx.update(&sector);
    }
    Ok(false)
}

fn be32(s: &[u8], offset: usize) -> Result<usize> {
    Ok(u32::from_be_bytes(s.get(offset..offset + 4).ok_or(BAD)?.try_into().unwrap()) as usize)
}

fn string(s: &[u8]) -> Result<&str> {
    let n = be32(s, 0)?;
    core::str::from_utf8(s.get(4..4 + n).ok_or(BAD)?).map_err(|_| BAD)
}

#[derive(Clone, Copy)]
struct Nv<'a>(&'a [u8]);
impl<'a> Nv<'a> {
    fn get(&self, key: &str, kind: usize) -> Result<&'a [u8]> {
        let mut data = self.0;
        if be32(data, 0)? != 0 {
            return Err(BAD);
        }
        data = data.get(8..).ok_or(BAD)?;
        let mut found = None;
        for _ in 0..256 {
            let size = be32(data, 0)?;
            if size == 0 && be32(data, 4)? == 0 {
                return found.ok_or(BAD);
            }
            if size < 20 || !size.is_multiple_of(4) || be32(data, 4)? == 0 {
                return Err(BAD);
            }
            let (p, rest) = data.split_at_checked(size).ok_or(BAD)?;
            data = rest;
            let name = string(&p[8..])?;
            if name == key {
                let off = 12 + name.len().next_multiple_of(4);
                if found.is_some() || be32(p, off)? != kind || be32(p, off + 4)? != 1 {
                    return Err(BAD);
                }
                found = Some(p.get(off + 8..).ok_or(BAD)?);
            }
        }
        Err(BAD)
    }
    fn number(&self, key: &str) -> Result<u64> {
        Ok(u64::from_be_bytes(
            self.get(key, 8)?.try_into().map_err(|_| BAD)?,
        ))
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
struct Pool {
    guid: u64,
    leaf: u64,
    shift: u32,
}

fn parse(data: &[u8]) -> Result<(Pool, u64)> {
    if data.get(..4) != Some(&[1, 1, 0, 0]) {
        return Err(BAD);
    }
    let nv = Nv(&data[4..]);
    let vdev = Nv(nv.get("vdev_tree", 19)?);
    let guid = nv.number("pool_guid")?;
    let leaf = nv.number("guid")?;
    let shift = vdev.number("ashift")?;
    let txg = nv.number("txg")?;
    if nv.number("version")? != 28
        || nv.number("state")? != 1
        || txg == 0
        || nv.number("vdev_children")? != 1
        || !matches!(string(vdev.get("type", 9)?)?, "file" | "disk")
        || vdev.number("id")? != 0
        || guid == 0
        || leaf == 0
        || leaf != vdev.number("guid")?
        || leaf != nv.number("top_guid")?
        || !(9..=13).contains(&shift)
    {
        return Err("Requer pool ZFS v28 exportado de um dispositivo");
    }
    Ok((
        Pool {
            guid,
            leaf,
            shift: shift as u32,
        },
        txg,
    ))
}

fn physical(disk: &mut impl Disk, first: u64) -> Result<Option<(Pool, u64)>> {
    let mut head = [0; 512];
    let mut prefix = Prefix::new();
    if disk.read(first, &mut head).is_err()
        || !verified(disk, first, PHYSICAL, &head, Some(&mut prefix))?
    {
        return Ok(None);
    }
    prefix.bytes.truncate(PHYSICAL - 40);
    parse(&prefix.bytes).map(Some)
}

pub(super) struct Root {
    pub txg: u64,
    pub bp: [u8; 128],
    pub labels: u8,
}

// O txg da etiqueta dá um piso, não garante que o slot txg % N contenha
// a raiz mais recente. Examinar cada cabeçalho mantém a detecção de raízes
// conflitantes sem ler os setores finais de slots vazios ou obsoletos.
fn scan(disk: &mut impl Disk, base: u64, pool: Pool, exported: u64, root: &mut Root) -> Result<()> {
    let size = 1usize << pool.shift.max(10);
    let mut head = [0; 512];
    for index in 0..RING / size {
        let first = base + (index * size / 512) as u64;
        if disk.read(first, &mut head).is_err()
            || le64(&head, 0)? != MAGIC
            || le64(&head, 8)? != 28
            || le64(&head, 24)? != pool.guid.wrapping_add(pool.leaf)
        {
            continue;
        }
        let txg = le64(&head, 16)?;
        if txg < exported || txg < root.txg || !verified(disk, first, size, &head, None)? {
            continue;
        }
        let bp = &head[40..168];
        if txg == root.txg && bp != root.bp {
            return Err("Raízes ZFS divergentes na mesma transação");
        }
        root.txg = txg;
        root.bp.copy_from_slice(bp);
    }
    Ok(())
}

pub(super) fn select(disk: &mut impl Disk) -> Result<Root> {
    let count = disk.sectors() / LABEL * LABEL;
    if count < 64 * 2048 {
        return Err("Volume ZFS muito pequeno");
    }
    let mut pool = None;
    let mut exported = 0;
    let mut root = Root {
        txg: 0,
        bp: [0; 128],
        labels: 0,
    };
    for first in [0, LABEL, count - 2 * LABEL, count - LABEL] {
        let Some((current, txg)) = physical(disk, first + 32)? else {
            continue;
        };
        exported = exported.max(txg);
        if pool.is_some_and(|p| p != current) {
            return Err("Etiquetas ZFS de volumes diferentes");
        }
        pool = Some(current);
        root.labels += 1;
        scan(disk, first + 256, current, exported, &mut root)?;
    }
    if root.txg == 0 {
        return Err("Nenhuma raiz ZFS íntegra");
    }
    if root.txg < exported {
        return Err("Raiz ZFS anterior à exportação");
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake {
        sectors: Vec<Sector>,
        reads: usize,
    }
    impl Disk for Fake {
        fn sectors(&self) -> u64 {
            self.sectors.len() as u64
        }
        fn read(&mut self, lba: u64, dst: &mut Sector) -> Result<()> {
            self.reads += 1;
            *dst = *self.sectors.get(lba as usize).ok_or("Fora do disco")?;
            Ok(())
        }
    }

    fn seal(data: &mut [u8], offset: u64) {
        let len = data.len();
        data[len - 40..len - 32].copy_from_slice(&ECK.to_le_bytes());
        data[len - 32..].fill(0);
        data[len - 32..len - 24].copy_from_slice(&offset.to_le_bytes());
        let mut hash = super::super::sha256(data);
        for word in hash.as_chunks_mut::<8>().0 {
            word.reverse();
        }
        data[len - 32..].copy_from_slice(&hash);
    }

    #[test]
    fn fluxo_confere_preenchimento_e_endereco() {
        let mut disk = Fake {
            sectors: vec![[31; 512]; PHYSICAL / 512 + 1],
            reads: 0,
        };
        seal(disk.sectors[1..].as_flattened_mut(), 512);
        let head = disk.sectors[1];
        assert!(verified(&mut disk, 1, PHYSICAL, &head, None).unwrap());
        assert_eq!(disk.reads, PHYSICAL / 512 - 1);
        disk.sectors[100][123] ^= 1;
        assert!(!verified(&mut disk, 1, PHYSICAL, &head, None).unwrap());
        disk.sectors[100][123] ^= 1;
        disk.sectors.remove(0);
        assert!(!verified(&mut disk, 0, PHYSICAL, &head, None).unwrap());
        disk.sectors.pop();
        assert!(!verified(&mut disk, 0, PHYSICAL, &head, None).unwrap());
    }

    #[test]
    fn prefixo_termina_no_setor_do_xdr_e_preserva_registros_longos() {
        // Primeiro tamanho, último tamanho e sentinela iniciando a quatro
        // bytes do fim do setor para conferir a fronteira.
        for n in [508, 992, 4096, 8704, PHYSICAL - 48] {
            let mut bytes = vec![0; PHYSICAL];
            bytes[12..16].copy_from_slice(&((n - 12) as u32).to_be_bytes());
            bytes[16..20].copy_from_slice(&32u32.to_be_bytes());
            let mut p = Prefix::new();
            for sector in bytes.as_chunks::<512>().0 {
                p.append(sector).unwrap();
            }
            assert_eq!(p.next, 0);
            assert_eq!(p.bytes, bytes[..(n + 8).next_multiple_of(512)]);
            assert!(p.bytes.capacity() <= PHYSICAL);
        }
    }

    #[test]
    fn anel_examina_cabecalhos_e_so_completa_candidatos() {
        for shift in 9..=13 {
            let pool = Pool {
                guid: 1,
                leaf: 2,
                shift,
            };
            let mut root = Root {
                txg: 0,
                bp: [0; 128],
                labels: 0,
            };
            let mut disk = Fake {
                sectors: vec![[0; 512]; RING / 512],
                reads: 0,
            };
            let size = 1usize << shift.max(10);
            let item = |d: &mut Fake, i: usize, txg: u64, tag: u8| {
                let offset = i * size;
                let data = &mut d.sectors.as_flattened_mut()[offset..offset + size];
                for (n, v) in [MAGIC, 28, txg, 3].into_iter().enumerate() {
                    data[n * 8..n * 8 + 8].copy_from_slice(&v.to_le_bytes());
                }
                data[40] = tag;
                seal(data, offset as u64);
            };
            item(&mut disk, 0, 9, 10);
            item(&mut disk, 2, 10, 20);
            item(&mut disk, 3, 11, 30);
            scan(&mut disk, 0, pool, 10, &mut root).unwrap();
            assert_eq!(root.txg, 11);
            assert_eq!(root.bp[0], 30);
            assert_eq!(disk.reads, RING / size + 2 * (size / 512 - 1));
            item(&mut disk, 5, 11, 40);
            assert!(scan(&mut disk, 0, pool, 10, &mut root).is_err());
        }
    }
    #[test]
    fn truncated_xdr_is_rejected() {
        let mut meta = [0u8; 80];
        meta[..4].copy_from_slice(&[1, 1, 0, 0]);
        meta[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
        for n in 0..=meta.len() {
            assert!(parse(&meta[..n]).is_err());
        }
    }
}
