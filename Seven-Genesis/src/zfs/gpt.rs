//! GPT do Genesis, setores lógicos de 512 bytes, sem escrita ou reparo.
//! Uma cópia perdida por falha de leitura ou de CRC admite recuperação.
//! Duas cópias de conteúdo divergente não elegem uma raiz por preferência.
#![forbid(unsafe_code)]
use super::{le64, Disk, Result};
use crate::store::crc32;
use alloc::vec::Vec;

const MIB: u64 = 2048;
const INVALID: &str = "GPT incompatível com a arquitetura Seven";
const BOTH_BAD: &str = "Nenhuma cópia íntegra da GPT";
const CONFLICT: &str = "Cópias divergentes da GPT";
const ZFS: [u8; 16] = *b"\xc3\x8c\x89\x6a\xd2\x1d\xb2\x11\x99\xa6\x08\x00\x20\x73\x66\x31";
const LAYOUT: [(&str, [u8; 16]); 6] = [
    ("Seven Legado", *b"Hah!IdontNeedEFI"),
    (
        "Seven Inicio",
        *b"\x28\x73\x2a\xc1\x1f\xf8\xd2\x11\xba\x4b\x00\xa0\xc9\x3e\xc9\x3b",
    ),
    (
        "Seven Resgate",
        *b"\x7e\xd7\xf5\x50\x2d\x6a\xfe\x46\x8e\x28\x9f\xa9\x14\x29\xb7\x17",
    ),
    ("Seven A", ZFS),
    ("Seven B", ZFS),
    ("Seven Dados", ZFS),
];

fn sizes(count: u64) -> Result<[u64; 6]> {
    if !count.is_multiple_of(MIB) {
        return Err(INVALID);
    }
    let total = count / MIB;
    if total == 500 {
        return Ok([2, 96, 16, 128, 128, 128]);
    }
    if total < 64 * 1024 {
        return Err(INVALID);
    }
    let system = (total * 12 / 100).clamp(12 * 1024, 32 * 1024);
    Ok([
        2,
        512,
        1024,
        system,
        system,
        total - 2 - 2 - 512 - 1024 - 2 * system,
    ])
}

fn mbr(count: u64) -> [u8; 512] {
    let mut m = [0; 512];
    m[446..458].copy_from_slice(&[0, 0, 2, 0, 0xee, 255, 255, 255, 1, 0, 0, 0]);
    m[458..462].copy_from_slice(&u32::try_from(count - 1).unwrap_or(u32::MAX).to_le_bytes());
    m[510..].copy_from_slice(&[0x55, 0xaa]);
    m
}

#[derive(PartialEq, Eq)]
struct Table {
    guid: [u8; 16],
    entries: Vec<[u8; 512]>,
}

fn copy(disk: &mut impl Disk, count: u64, backup: bool) -> Result<Option<Table>> {
    // A geometria vem do tamanho do dispositivo. Nunca ler de um LBA
    // informado por um cabeçalho não confiável.
    let (here, other, start) = if backup {
        (count - 1, 1, count - 33)
    } else {
        (1, count - 1, 2)
    };
    let mut h = [0; 512];
    if disk.read(here, &mut h).is_err() || &h[..8] != b"EFI PART" {
        return Ok(None);
    }
    let saved = u32::from_le_bytes(h[16..20].try_into().unwrap());
    h[16..20].fill(0);
    if crc32(&h[..92]) != saved {
        return Ok(None);
    }
    if h[8..12] != 0x10000u32.to_le_bytes()
        || h[12..16] != 92u32.to_le_bytes()
        || h[20..24] != [0; 4]
        || le64(&h, 24)? != here
        || le64(&h, 32)? != other
        || le64(&h, 40)? != 34
        || le64(&h, 48)? != count - 34
        || le64(&h, 72)? != start
        || h[80..84] != 128u32.to_le_bytes()
        || h[84..88] != 128u32.to_le_bytes()
        || h[92..].iter().any(|&v| v != 0)
    {
        return Err(INVALID);
    }
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(32)
        .map_err(|_| "Sem memória para a GPT")?;
    entries.resize(32, [0; 512]);
    for (i, sector) in entries.iter_mut().enumerate() {
        if disk.read(start + i as u64, sector).is_err() {
            return Ok(None);
        }
    }
    if h[88..92] != crc32(entries.as_flattened()).to_le_bytes() {
        return Ok(None);
    }
    Ok(Some(Table {
        guid: h[56..72].try_into().unwrap(),
        entries,
    }))
}

fn uuid4(guid: &[u8; 16]) -> bool {
    // UUID gerado pelo instalador, versão 4 em ordem EFI_GUID.
    guid[7] >> 4 == 4 && guid[8] >> 6 == 2
}

/// Início e tamanho do slot A em setores. O terceiro campo indica perda
/// de redundância da GPT, sem promover o outro ambiente automaticamente.
pub(crate) fn system(disk: &mut impl Disk) -> Result<(u64, u64, bool, crate::boot::Installed)> {
    let count = disk.sectors();
    let lengths = sizes(count)?;
    let mut sector = [0; 512];
    disk.read(0, &mut sector)?;
    let protective = mbr(count);
    let mut bios = protective;
    // Só o estágio inicial conhecido e realocado para Seven Legado.
    bios[..440].copy_from_slice(&include_bytes!("../../boot/limine-mbr.bin")[..440]);
    bios[0x1a8..0x1b0].copy_from_slice(&1048576u64.to_le_bytes());
    bios[0x1b0..0x1b8].copy_from_slice(&1059328u64.to_le_bytes());
    if sector != protective && sector != bios {
        return Err(INVALID);
    }
    let (table, degraded) = match (copy(disk, count, false)?, copy(disk, count, true)?) {
        (None, None) => return Err(BOTH_BAD),
        (Some(t), None) | (None, Some(t)) => (t, true),
        (Some(a), Some(b)) if a == b => (a, false),
        _ => return Err(CONFLICT),
    };
    let mut ids = [table.guid; 7];
    if !uuid4(&table.guid) {
        return Err(INVALID);
    }
    let bytes = table.entries.as_flattened();
    if bytes[LAYOUT.len() * 128..].iter().any(|&v| v != 0) {
        return Err(INVALID);
    }
    let mut first = MIB;
    let mut slot = 0;
    for (i, (name, kind)) in LAYOUT.iter().enumerate() {
        let entry = &bytes[i * 128..(i + 1) * 128];
        let guid: [u8; 16] = entry[16..32].try_into().unwrap();
        let mut label = [0; 72];
        for (chunk, c) in label
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(name.encode_utf16())
        {
            chunk.copy_from_slice(&c.to_le_bytes());
        }
        // Os comprimentos são derivados do disco. A igualdade exata de
        // início e fim exclui sobreposição, desalinhamento e intervalos vazios.
        let end = first + lengths[i] * MIB;
        if entry[..16] != *kind
            || !uuid4(&guid)
            || ids[..=i].contains(&guid)
            || le64(entry, 32)? != first
            || le64(entry, 40)? != end - 1
            || le64(entry, 48)? != 0
            || entry[56..] != label
        {
            return Err(INVALID);
        }
        ids[i + 1] = guid;
        if i == 3 {
            slot = first;
        }
        first = end;
    }
    if first != count - MIB {
        return Err(INVALID);
    }
    Ok((
        slot,
        lengths[3] * MIB,
        degraded,
        crate::boot::Installed::Gpt(ids[0], ids[2]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Somente os 34 primeiros e os 33 últimos setores existem no ensaio.
    const N: u64 = 500 * MIB;
    struct Sample(Vec<[u8; 512]>);

    impl Disk for Sample {
        fn sectors(&self) -> u64 {
            N
        }
        fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
            assert!(lba < 34 || (N - 33..N).contains(&lba));
            let idx = if lba < 34 { lba } else { lba - (N - 67) };
            *dst = self.0[idx as usize];
            Ok(())
        }
    }

    fn reseal(d: &mut Sample) {
        for (idx, from) in [(1, 2), (66, 34)] {
            let checksum = crc32(d.0[from..from + 32].as_flattened());
            let h = &mut d.0[idx];
            h[88..92].copy_from_slice(&checksum.to_le_bytes());
            h[16..20].fill(0);
            let sum = crc32(&h[..92]);
            h[16..20].copy_from_slice(&sum.to_le_bytes());
        }
    }

    fn guid(index: u8) -> [u8; 16] {
        let mut value = [0; 16];
        value[0] = index;
        value[7] = 0x40;
        value[8] = 0x80;
        value
    }
    fn sample() -> Sample {
        let mut d = Sample(vec![[0; 512]; 67]);
        d.0[0] = mbr(N);
        for (i, here, other, start) in [(1, 1, N - 1, 2), (66, N - 1, 1, N - 33)] {
            let h = &mut d.0[i];
            h[..8].copy_from_slice(b"EFI PART");
            h[10] = 1;
            h[12] = 92;
            for (pos, value) in [(24, here), (32, other), (40, 34), (48, N - 34), (72, start)] {
                h[pos..pos + 8].copy_from_slice(&value.to_le_bytes());
            }
            h[56..72].copy_from_slice(&guid(100));
            h[80] = 128;
            h[84] = 128;
        }
        let offsets = [1, 3, 99, 115, 243, 371, 499];
        for (i, (name, kind)) in LAYOUT.iter().enumerate() {
            let entry = &mut d.0[2..34].as_flattened_mut()[i * 128..(i + 1) * 128];
            entry[..16].copy_from_slice(kind);
            entry[16..32].copy_from_slice(&guid(i as u8));
            entry[32..40].copy_from_slice(&(offsets[i] * MIB).to_le_bytes());
            entry[40..48].copy_from_slice(&(offsets[i + 1] * MIB - 1).to_le_bytes());
            for (j, b) in name.bytes().enumerate() {
                entry[56 + j * 2] = b;
            }
        }
        d.0.copy_within(2..34, 34);
        reseal(&mut d);
        d
    }

    #[test]
    fn exige_crc_e_tolera_perda_de_uma_copia() {
        let mut d = sample();
        assert_eq!(
            system(&mut d),
            Ok((
                235520,
                262144,
                false,
                crate::boot::Installed::Gpt(guid(100), guid(1))
            ))
        );
        for idx in [1, 2, 33, 34, 65, 66] {
            d.0[idx][0] ^= 1;
            assert_eq!(
                system(&mut d),
                Ok((
                    235520,
                    262144,
                    true,
                    crate::boot::Installed::Gpt(guid(100), guid(1))
                ))
            );
            d.0[idx][0] ^= 1;
        }
        d.0[1][16] ^= 1;
        d.0[34][8] ^= 1;
        assert_eq!(system(&mut d), Err(BOTH_BAD));
    }
    #[test]
    fn duas_tabelas_validas_mas_diferentes() {
        let mut d = sample();
        d.0[34][17] ^= 1;
        reseal(&mut d);
        assert_eq!(system(&mut d), Err(CONFLICT));
        let mut d = sample();
        d.0[66][56] ^= 1;
        reseal(&mut d);
        assert_eq!(system(&mut d), Err(CONFLICT));
    }

    #[test]
    fn rejeita_particoes_hibridas_nomes_limites_e_colisoes() {
        let mut d = sample();
        d.0[0][466] = 0xef;
        assert_eq!(system(&mut d), Err(INVALID));
        for (idx, offset) in [
            (3, 0),
            (3, 32),
            (4, 40),
            (5, 56),
            (0, 48),
            (6, 0),
            (0, 23),
            (1, 16),
        ] {
            let mut d = sample();
            d.0[2 + idx / 4][128 * (idx % 4) + offset] ^= if offset == 23 { 0x10 } else { 1 };
            d.0.copy_within(2..34, 34);
            reseal(&mut d);
            assert_eq!(system(&mut d), Err(INVALID));
        }
    }
    #[test]
    fn capacidade_e_tamanho_dos_ambientes() {
        assert!(sizes(0).is_err());
        assert!(sizes(N + 1).is_err());
        assert!(sizes(u64::MAX).is_err());
        assert!(sizes(63 * 1024 * MIB).is_err());
        assert_eq!(sizes(64 * 1024 * MIB).unwrap()[3], 12 * 1024);
        assert_eq!(sizes(1024 * 1024 * MIB).unwrap()[4], 32 * 1024);
    }
}
