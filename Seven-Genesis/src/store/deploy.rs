//! Instalação exclusiva na imagem de VM preparada com duas marcas.
//! O volume ZFS é uma base pronta. Nenhum metadado do pool é reescrito.
#![forbid(unsafe_code)]

use super::{
    seal, Media, Result, Sector, BATCH, CONFLICT, GPT_SECTORS, IMAGE_ERROR, IO_ERROR, PROFILE,
};
use crate::{
    install_media::Gpt,
    installer::Progress,
    zfs::{self, Disk, Volume},
};

const ZERO: Sector = [0; 512];

pub(super) fn marker(lba: u64) -> Sector {
    let mut s = ZERO;
    s[..16].copy_from_slice(if lba == 0 {
        b"GENESIS-GPT-D001"
    } else {
        b"GENESIS-GPT-P001"
    });
    for (field, n) in
        s[16..32]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip([1u32, 512, GPT_SECTORS as u32, lba as u32])
    {
        field.copy_from_slice(&n.to_le_bytes());
    }
    s[32..48].copy_from_slice(b"ALLOW-VM-INSTALL");
    seal(s)
}

pub(super) fn marked(media: &mut impl Media) -> Result<bool> {
    Ok(media.read(0)? == marker(0) && media.read(PROFILE)? == marker(PROFILE))
}

struct Base<'a> {
    source: Gpt<'a>,
    start: u64,
    len: u64,
}

impl Disk for Base<'_> {
    fn sectors(&self) -> u64 {
        self.len
    }
    fn read(&mut self, lba: u64, dst: &mut Sector) -> Result<()> {
        if lba >= self.len {
            return Err(IMAGE_ERROR);
        }
        self.source
            .read(self.start.checked_add(lba).ok_or(IMAGE_ERROR)?, dst)
    }
}

pub(super) fn install(
    media: &mut impl Media,
    mut image: Gpt<'_>,
    paint: &mut dyn FnMut(Progress),
) -> Result<()> {
    if Disk::sectors(&image) != GPT_SECTORS {
        return Err(IMAGE_ERROR);
    }
    let (start, len, degraded, _) = zfs::system(&mut image)?;
    if degraded {
        return Err(IMAGE_ERROR);
    }
    let mut base = Base {
        source: image,
        start,
        len,
    };
    let volume = Volume::open(&mut base)?;
    if volume.labels != 4 {
        return Err(IMAGE_ERROR);
    }
    // Verificar inclusive o último bloco de cada arquivo. Descartar o conteúdo
    // antes de abrir o próximo para não manter o catálogo inteiro no heap.
    let mut formats = 0u8;
    for entry in volume.index(&mut base)? {
        entry.load(&mut base)?;
        formats |= 1 << entry.idx;
    }
    if formats != 7 {
        return Err(IMAGE_ERROR);
    }
    #[cfg(not(test))]
    crate::log!(
        "INSTALADOR GPT base integra txg={} rotulos={}",
        volume.txg,
        volume.labels
    );
    transfer(media, image.sectors(), GPT_SECTORS, paint)
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Inspect,
    Copy,
    Verify,
}

// O espaço de trabalho é constante. A primeira passagem examina inclusive os
// setores vazios no fim do disco sem escrever. A segunda relê cada lote útil
// e só substitui setores em branco. A terceira exige igualdade após FLUSH.
fn pass<'a>(
    media: &mut impl Media,
    mut template: impl Iterator<Item = &'a Sector>,
    end: u64,
    step: Pass,
    paint: &mut dyn FnMut(Progress),
) -> Result<()> {
    if !marked(media)? {
        return Err(CONFLICT);
    }
    template.next().ok_or(IMAGE_ERROR)?;
    let mut actual = [ZERO; BATCH];
    let mut expected = [ZERO; BATCH];
    let mut start = 1;
    let stamp = marker(PROFILE);
    // Uma atualização a cada 4% de LBAs percorridos, sem temporizador fictício.
    let number = match step {
        Pass::Inspect => 1,
        Pass::Copy => 2,
        Pass::Verify => 3,
    };
    let mut reported = 0;
    paint(Progress {
        pass: number,
        percent: 0,
    });
    while start < end {
        let len = (end - start).min(BATCH as u64) as usize;
        let mut empty = true;
        for (i, dst) in expected[..len].iter_mut().enumerate() {
            let image = template.next().ok_or(IMAGE_ERROR)?;
            if start + i as u64 == PROFILE {
                if *image != ZERO {
                    return Err(IMAGE_ERROR);
                }
                *dst = stamp;
            } else {
                *dst = *image;
                empty &= *image == ZERO;
            }
        }
        if step != Pass::Copy || !empty {
            media.read_many(start, &mut actual[..len])?;
            let mut i = 0;
            while i < len {
                if actual[i] == expected[i] {
                    i += 1;
                    continue;
                }
                if step == Pass::Verify {
                    return Err(IO_ERROR);
                }
                let first = i;
                while i < len && actual[i] != expected[i] {
                    if actual[i] != ZERO || start + i as u64 == PROFILE {
                        return Err(CONFLICT);
                    }
                    i += 1;
                }
                if step == Pass::Copy {
                    media.write_many(start + first as u64, &expected[first..i])?;
                }
            }
        }
        start += len as u64;
        let percent = (100 * (start - 1) / (end - 1)) as u8;
        if percent >= reported + 4 && percent < 100 {
            paint(Progress {
                pass: number,
                percent,
            });
            reported = percent;
        }
    }
    if template.next().is_some() {
        return Err(IMAGE_ERROR);
    }
    Ok(())
}

fn transfer<'a>(
    media: &mut impl Media,
    template: impl Iterator<Item = &'a Sector> + Clone,
    end: u64,
    paint: &mut dyn FnMut(Progress),
) -> Result<()> {
    let mbr = *template.clone().next().ok_or(IMAGE_ERROR)?;
    if end <= PROFILE || mbr[510..] != [0x55, 0xaa] {
        return Err(IMAGE_ERROR);
    }
    pass(media, template.clone(), end, Pass::Inspect, paint)?;
    #[cfg(not(test))]
    crate::log!("INSTALADOR GPT destino conferido");
    pass(media, template.clone(), end, Pass::Copy, paint)?;
    media.flush()?;
    pass(media, template, end, Pass::Verify, paint)?;
    if !marked(media)? {
        return Err(CONFLICT);
    }
    // O Genesis só reconhece a instalação após receber o MBR protetor.
    media.write(0, mbr)?;
    media.flush()?;
    if media.read(0)? != mbr || media.read(PROFILE)? != marker(PROFILE) {
        return Err(IO_ERROR);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    const END: usize = 1139;
    const STAMP: usize = PROFILE as usize;

    struct Target {
        data: Vec<Sector>,
        writes: Vec<u64>,
        syncs: usize,
        fail_at: Option<u64>,
        fail_flush: Option<usize>,
        corrupt: Option<usize>,
    }
    impl Media for Target {
        fn read(&mut self, sector: u64) -> Result<Sector> {
            self.data.get(sector as usize).copied().ok_or(IO_ERROR)
        }
        fn write(&mut self, sector: u64, data: Sector) -> Result<()> {
            assert!(!self.writes.contains(&0));
            assert_ne!(sector, PROFILE);
            if self.fail_at == Some(sector) {
                return Err(IO_ERROR);
            }
            assert_eq!(self.syncs, usize::from(sector == 0));
            assert_ne!(data, ZERO);
            if sector != 0 {
                assert_eq!(self.data[sector as usize], ZERO);
            }
            self.data[sector as usize] = data;
            self.writes.push(sector);
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            self.syncs += 1;
            if self.fail_flush == Some(self.syncs) {
                return Err(IO_ERROR);
            }
            if let Some(i) = self.corrupt.take() {
                self.data[i][507] ^= 1;
            }
            Ok(())
        }
    }

    fn pair() -> (Target, Vec<Sector>) {
        let mut data = vec![ZERO; END];
        data[0] = marker(0);
        data[STAMP] = marker(PROFILE);
        let mut src = vec![ZERO; END];
        src[0][510..].copy_from_slice(&[0x55, 0xaa]);
        for i in [1, 2, 64, 65, STAMP - 1, STAMP + 1, END - 1] {
            src[i][..8].copy_from_slice(&i.to_le_bytes());
        }
        (
            Target {
                data,
                writes: Vec::new(),
                syncs: 0,
                fail_at: None,
                fail_flush: None,
                corrupt: None,
            },
            src,
        )
    }

    fn run(t: &mut Target, src: &[Sector]) -> Result<()> {
        transfer(t, src.iter(), END as u64, &mut |_| {})
    }

    #[test]
    fn recusa_ate_o_ultimo_byte_antes_de_gravar() {
        for i in [0, 77, STAMP, END - 1] {
            let (mut t, src) = pair();
            t.data[i][511] ^= 1;
            assert_eq!(run(&mut t, &src), Err(CONFLICT));
            assert!(t.writes.is_empty());
        }
        let (mut t, mut src) = pair();
        assert!(marked(&mut t).unwrap());
        assert_eq!(run(&mut t, &src[0..END - 1]), Err(IMAGE_ERROR));
        src[STAMP][0] = 7;
        assert_eq!(run(&mut t, &src), Err(IMAGE_ERROR));
        src[STAMP] = ZERO;
        src.push(ZERO);
        assert_eq!(run(&mut t, &src), Err(IMAGE_ERROR));
        assert!(t.writes.is_empty());
    }

    #[test]
    fn retoma_sem_regravar_os_setores_ja_copiados() {
        let (mut t, mut src) = pair();
        t.fail_at = Some(65);
        assert_eq!(run(&mut t, &src), Err(IO_ERROR));
        assert_eq!(t.writes, [1, 2, 64]);
        assert!(marked(&mut t).unwrap());
        t.fail_at = None;
        run(&mut t, &src).unwrap();
        assert_eq!(t.writes, [1, 2, 64, 65, 1023, 1025, 1138, 0]);
        assert_eq!(t.syncs, 2);
        src[STAMP] = marker(PROFILE);
        assert_eq!(t.data, src);
        assert!(!marked(&mut t).unwrap());
        assert_eq!(run(&mut t, &src), Err(CONFLICT));
    }

    #[test]
    fn progresso_por_setores_e_por_etapa() {
        let (mut t, src) = pair();
        let mut progress = Vec::new();
        transfer(&mut t, src.iter(), END as u64, &mut |item| {
            progress.push(item)
        })
        .unwrap();
        for pass in 1..=3 {
            let mut iter = progress.iter().filter(|item| item.pass == pass);
            assert_eq!(iter.next().unwrap().percent, 0);
            assert!(iter.next_back().unwrap().percent >= 92);
        }
        assert!(progress
            .windows(2)
            .all(|pair| { (pair[0].pass, pair[0].percent) < (pair[1].pass, pair[1].percent) }));
    }

    #[test]
    fn sem_publicar_mbr_em_caso_de_falha_no_corpo() {
        for i in [0, 1, 77, STAMP, END - 1] {
            let (mut t, src) = pair();
            t.corrupt = Some(i);
            assert!(run(&mut t, &src).is_err());
            assert!(!t.writes.contains(&0));
        }
        for i in [1, 2] {
            let (mut t, src) = pair();
            t.fail_flush = Some(i);
            assert_eq!(run(&mut t, &src), Err(IO_ERROR));
            assert_eq!(t.writes.contains(&0), i == 2);
        }
    }
}
