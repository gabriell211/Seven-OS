//! Dois arquivos pré-alocados em Seven Dados. Cada publicação altera apenas
//! o conteúdo do arquivo inativo. A geração entra em vigor após dois FLUSH.
#![forbid(unsafe_code)]
use super::{
    deploy, Access, Media, Result, Sector, Store, IO_ERROR, OUTSIDE, PROFILE, READ, SYNC, WRITE,
};
use alloc::{vec, vec::Vec};
use ring::digest;
const INVALID: &str = "Dados pessoais inválidos";
const MAGIC: &[u8; 8] = b"S7HOME01";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Permit {
    base: u64,
    step: u8,
}
impl Permit {
    pub(super) fn allows(self, kind: u32, sector: u64) -> bool {
        match kind {
            READ => (self.base..self.base + 64).contains(&sector),
            WRITE if self.step == 0 => (self.base + 1..self.base + 64).contains(&sector),
            WRITE if self.step == 2 => sector == self.base,
            SYNC => sector == 0 && matches!(self.step, 1 | 3),
            _ => false,
        }
    }
    pub(super) fn completed(&mut self, kind: u32, sector: u64) {
        if kind != READ && self.allows(kind, sector) {
            self.step += 1;
        }
    }
}
pub(crate) struct Snapshot {
    pub generation: u64,
    pub data: Vec<u8>,
    pub degraded: bool,
}
fn sum(bytes: &[u8]) -> [u8; 32] {
    let mut hash = digest::Context::new(&digest::SHA256);
    hash.update(&bytes[..32]);
    hash.update(&bytes[64..]);
    hash.finish().as_ref().try_into().unwrap()
}
fn record(generation: u64, data: &[u8]) -> Result<Vec<Sector>> {
    if generation == 0 || data.is_empty() || data.len() > 63 * 512 {
        return Err(INVALID);
    }
    let mut out = vec![[0; 512]; 64];
    let buf = out.as_flattened_mut();
    buf[..8].copy_from_slice(MAGIC);
    buf[8..16].copy_from_slice(&generation.to_le_bytes());
    buf[16..20].copy_from_slice(&(data.len() as u32).to_le_bytes());
    buf[512..512 + data.len()].copy_from_slice(data);
    let hash = sum(buf);
    buf[32..64].copy_from_slice(&hash);
    Ok(out)
}
fn parse(raw: &[Sector], slot: usize) -> Result<Option<Snapshot>> {
    let buf = raw.as_flattened();
    if buf.len() != 32768 {
        return Err(INVALID);
    }
    if buf.iter().all(|&v| v == b'A' + slot as u8) {
        return Ok(None);
    }
    let generation = u64::from_le_bytes(buf[8..16].try_into().unwrap());
    let len = u32::from_le_bytes(buf[16..20].try_into().unwrap()) as usize;
    if &buf[..8] != MAGIC
        || generation == 0
        || generation % 2 == slot as u64
        || !(1..=63 * 512).contains(&len)
        || buf[20..32] != [0; 12]
        || buf[64..512]
            .iter()
            .chain(&buf[512 + len..])
            .any(|&v| v != 0)
        || sum(buf) != buf[32..64]
    {
        return Err(INVALID);
    }
    Ok(Some(Snapshot {
        generation,
        data: buf[512..512 + len].to_vec(),
        degraded: false,
    }))
}
fn read(media: &mut impl Media, files: [u64; 2]) -> Result<Snapshot> {
    let mut raw = vec![[0; 512]; 64];
    media.read_many(files[0], &mut raw)?;
    let a = parse(&raw, 0);
    media.read_many(files[1], &mut raw)?;
    let b = parse(&raw, 1);
    match (a, b) {
        (Ok(None), Ok(None)) => Ok(Snapshot {
            generation: 0,
            data: Vec::new(),
            degraded: false,
        }),
        (Ok(Some(one)), Ok(None)) if one.generation == 1 => Ok(one),
        (Ok(Some(a)), Ok(Some(b))) if a.generation.abs_diff(b.generation) == 1 => {
            Ok(if a.generation > b.generation { a } else { b })
        }
        (Ok(Some(mut saved)), Err(_)) | (Err(_), Ok(Some(mut saved))) => {
            saved.degraded = true;
            Ok(saved)
        }
        _ => Err(INVALID),
    }
}
fn publish(media: &mut impl Media, base: u64, raw: &[Sector]) -> Result<()> {
    let mut verify = vec![[0; 512]; 64];
    media.write_many(base + 1, &raw[1..])?;
    media.flush()?;
    media.read_many(base + 1, &mut verify[1..])?;
    if verify[1..] != raw[1..] {
        return Err(IO_ERROR);
    }
    media.write(base, raw[0])?;
    media.flush()?;
    media.read_many(base, &mut verify)?;
    if verify != raw {
        return Err(IO_ERROR);
    }
    Ok(())
}
impl Store {
    pub(crate) fn homes_read(&mut self) -> Result<Option<Snapshot>> {
        if !self.gpt()
            || self.queue.layout.is_some()
            || self.queue.installing
            || !self.queue.healthy()
        {
            return Err(OUTSIDE);
        }
        let Some(files) = crate::zfs::personal_files(self)? else {
            return Ok(None);
        };
        read(&mut self.queue, files).map(Some)
    }
    pub(crate) fn homes_write(&mut self, last: u64, data: &[u8]) -> Result<u64> {
        if !self.gpt()
            || !self.queue.setup_capable
            || self.queue.layout.is_some()
            || self.queue.installing
            || !self.queue.healthy()
            || self.queue.read(PROFILE)? != deploy::marker(PROFILE)
            || crate::zfs::system(self)?.2
        {
            return Err(OUTSIDE);
        }
        let files = crate::zfs::personal_files(self)?.ok_or(OUTSIDE)?;
        let current = read(&mut self.queue, files)?;
        if current.degraded || current.generation != last {
            return Err(INVALID);
        }
        let generation = last.checked_add(1).ok_or(INVALID)?;
        let raw = record(generation, data)?;
        let base = files[(last % 2) as usize];
        self.queue.access = Access::Homes(Permit { base, step: 0 });
        let result = publish(&mut self.queue, base, &raw);
        self.queue.access = Access::GptReadOnly;
        result.map(|()| generation)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registros_exigem_integridade_e_paridade() {
        for (gen_id, slot) in [(1, 0), (4, 1)] {
            let mut blocks = record(gen_id, b"pastas").unwrap();
            assert_eq!(parse(&blocks, slot).unwrap().unwrap().data, b"pastas");
            assert!(parse(&blocks, 1 - slot).is_err());
            blocks[1][0] ^= 1;
            assert!(parse(&blocks, slot).is_err());
        }
    }
    #[test]
    fn limites_e_ordem_da_publicacao() {
        let mut p = Permit {
            base: 900000,
            step: 0,
        };
        assert!(!p.allows(WRITE, 900000));
        assert!(!p.allows(WRITE, 900064));
        assert!(!p.allows(WRITE, 1026));
        assert!(!p.allows(SYNC, 0));
        for (op, lba) in [(WRITE, 900001), (SYNC, 0), (WRITE, 900000), (SYNC, 0)] {
            assert!(p.allows(op, lba));
            p.completed(op, lba);
        }
        assert!(!p.allows(WRITE, 900001));
    }
    struct Drive {
        sectors: Vec<Sector>,
        left: usize,
    }

    impl Drive {
        fn step(&mut self) -> Result<()> {
            self.left = self.left.checked_sub(1).ok_or(IO_ERROR)?;
            Ok(())
        }
    }
    impl Media for Drive {
        fn read(&mut self, lba: u64) -> Result<Sector> {
            Ok(self.sectors[lba as usize])
        }
        fn write(&mut self, lba: u64, data: Sector) -> Result<()> {
            self.step()?;
            self.sectors[lba as usize] = data;
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            self.step()
        }
    }
    #[test]
    fn interrupcao_em_cada_setor_e_barreira() {
        let prior = record(1, b"antiga").unwrap();
        let stable = record(2, b"salva").unwrap();
        let next = record(3, b"nova").unwrap();
        for stop in 0..=66 {
            let mut disk = Drive {
                sectors: [prior.clone(), stable.clone()].concat(),
                left: stop,
            };
            assert_eq!(publish(&mut disk, 0, &next).is_ok(), stop == 66);
            assert_eq!(&disk.sectors[64..], stable);
            let state = read(&mut disk, [0, 64]).unwrap();
            if stop < 65 {
                assert_eq!(state.generation, 2);
                assert_eq!(state.data, b"salva");
                assert_eq!(state.degraded, stop > 0);
            } else {
                assert_eq!(state.generation, 3);
                assert_eq!(state.data, b"nova");
            }
        }
    }
    #[test]
    fn recusa_duas_copias_corrompidas_e_geracoes_distantes() {
        let mut disk = Drive {
            sectors: [record(1, b"um").unwrap(), record(6, b"seis").unwrap()].concat(),
            left: 0,
        };
        assert!(read(&mut disk, [0, 64]).is_err());
        disk.sectors[1][500] = 9;
        disk.sectors[65][400] = 9;
        assert!(read(&mut disk, [0, 64]).is_err());
    }
}
