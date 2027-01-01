//! FatZAP com tabela interna e folha única. O MOS pode usar esse formato
//! mesmo num volume muito pequeno. Os atributos binários alheios são ignorados.
#![forbid(unsafe_code)]
use super::{le64, Disk, Node, Result};
use alloc::vec;
const BAD: &str = "Mapa de atributos ZFS inválido";

fn word(data: &[u8], i: usize) -> usize {
    u16::from_le_bytes([data[i], data[i + 1]]) as usize
}

fn bytes(chunks: &[[u8; 24]], mut index: usize, dst: &mut [u8]) -> Result<()> {
    for part in dst.chunks_mut(21) {
        let c = chunks.get(index).ok_or(BAD)?;
        if c[0] != 251 {
            return Err(BAD);
        }
        part.copy_from_slice(&c[1..1 + part.len()]);
        index = word(c, 22);
    }
    if index != 65535 {
        return Err(BAD);
    }
    Ok(())
}

pub(super) fn find(disk: &mut impl Disk, node: &Node, key: &str) -> Result<u64> {
    let header = node.block(disk, 0)?;
    let n = header.len();
    if node.max_block != 1
        || !n.is_power_of_two()
        || n < 512
        || le64(&header, 0)? != 0x8000_0000_0000_0001
        || le64(&header, 8)? != 0x0002_f52a_b2ab
        || le64(&header, 16)? != 0
        || le64(&header, 24)? != 0
        || le64(&header, 32)? != u64::from(n.ilog2() - 4)
        || le64(&header, 40)? != 0
        || le64(&header, 48)? != 0
        || le64(&header, 64)? != 1
        || le64(&header, 96)? != 0
        || header[n / 2..]
            .as_chunks::<8>()
            .0
            .iter()
            .any(|p| *p != 1u64.to_le_bytes())
    {
        return Err("Perfil de mapa ZFS não suportado");
    }
    let expected_count = le64(&header, 72)?;
    drop(header);
    let data = node.block(disk, 1)?;
    if data.len() != n
        || le64(&data, 0)? != 0x8000_0000_0000_0000
        || data[24..28] != 0x02ab_1eafu32.to_le_bytes()
        || word(&data, 32) != 0
        || word(&data, 30) as u64 != expected_count
    {
        return Err(BAD);
    }
    let end = 48 + n / 16;
    let chunks = data[end..].as_chunks::<24>().0;
    let mut used = vec![0u8; chunks.len().div_ceil(8)];
    let mut count = 0;
    let mut found = None;
    for head in data[48..end].as_chunks::<2>().0 {
        let mut i = word(head, 0);
        while i != 65535 {
            let c = chunks.get(i).ok_or(BAD)?;
            let mask = 1 << (i % 8);
            if c[0] != 252 || used[i / 8] & mask != 0 {
                return Err(BAD);
            }
            used[i / 8] |= mask;
            count += 1;
            if word(c, 6) == 1 + key.len() && key.len() < 256 {
                let mut name = [0u8; 256];
                bytes(chunks, word(c, 4), &mut name[..key.len() + 1])?;
                if &name[..key.len()] == key.as_bytes() && name[key.len()] == 0 {
                    if c[1] != 8 || word(c, 10) != 1 || found.is_some() {
                        return Err(BAD);
                    }
                    let mut value = [0; 8];
                    bytes(chunks, word(c, 8), &mut value)?;
                    found = Some(u64::from_be_bytes(value));
                }
            }
            i = word(c, 2);
        }
    }
    if count != word(&data, 30) {
        return Err(BAD);
    }
    found.ok_or("Atributo ZFS ausente")
}
