//! Preferências locais da máquina de ensaio. Dois registros de 3 setores
//! precedem a primeira partição. O CRC detecta corrupção acidental, sem
//! autenticar a origem. Nunca guardar aqui senhas ou documentos.
#![forbid(unsafe_code)]

use super::{
    deploy, protective_mbr, Access, Media, Record, Result, Store, CONFLICT, FLUSH, IO_ERROR, MAX,
    OUTSIDE, PROFILE, READ, RO, SLOTS, SYNC, WRITE,
};

const MAGIC: &[u8; 16] = b"GENESIS-SETUP-V1";
const DAMAGED: &str = "Diário de ajustes da máquina inválido";

pub(super) fn eligible(access: Access, selected: u32) -> bool {
    access == Access::GptReadOnly && selected & (RO | FLUSH) == FLUSH
}

// A permissão dura uma publicação. Mesmo durante a gravação o transporte
// só admite o próximo setor individual do slot e os dois FLUSH na ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Permit {
    start: u64,
    step: u8,
}

impl Permit {
    fn new(generation: u64) -> Self {
        Self {
            start: PROFILE + SLOTS[((generation - 1) % 2) as usize],
            step: 0,
        }
    }

    fn next(self) -> Option<(u32, u64)> {
        match self.step {
            0 => Some((WRITE, self.start + 1)),
            1 => Some((WRITE, self.start + 2)),
            2 | 4 => Some((SYNC, 0)),
            3 => Some((WRITE, self.start)),
            _ => None,
        }
    }

    pub(super) fn allows(self, kind: u32, lba: u64) -> bool {
        (kind == READ && (lba == 0 || (PROFILE..=PROFILE + 6).contains(&lba)))
            || self.next() == Some((kind, lba))
    }

    pub(super) fn completed(&mut self, kind: u32, lba: u64) {
        if self.next() == Some((kind, lba)) {
            self.step += 1;
        }
    }
}

fn marked(media: &mut impl Media) -> Result<bool> {
    Ok(protective_mbr(&media.read(0)?) && media.read(PROFILE)? == deploy::marker(PROFILE))
}

fn slot(raw: &[super::Sector; 3], index: usize) -> Result<Option<Record>> {
    if *raw == [[0; 512]; 3] {
        return Ok(None);
    }
    let header = &raw[0];
    if &header[..16] != MAGIC {
        return Err(CONFLICT);
    }
    let generation = u64::from_le_bytes(header[16..24].try_into().unwrap());
    let size = u32::from_le_bytes(header[24..28].try_into().unwrap()) as usize;
    let record = Record {
        generation,
        size,
        data: raw[1..].as_flattened().try_into().unwrap(),
    };
    if generation == 0
        || generation % 2 == index as u64
        || !(1..=MAX).contains(&size)
        || record.data[size..].iter().any(|&b| b != 0)
        || *header != record.header_for(MAGIC)
    {
        return Err(DAMAGED);
    }
    Ok(Some(record))
}

// Um registro íntegro continua legível depois de uma publicação interrompida.
// O segundo campo bloqueia a gravação se faltou a redundância esperada.
fn inspect(media: &mut impl Media) -> Result<(Option<Record>, bool)> {
    if !marked(media)? {
        return Err(OUTSIDE);
    }
    inspect_slots(|lba, raw| media.read_many(lba, raw))
}

fn inspect_slots(
    mut load: impl FnMut(u64, &mut [super::Sector]) -> Result<()>,
) -> Result<(Option<Record>, bool)> {
    // Erros do transporte interrompem o acesso à fila. Só aceitar recuperação
    // quando todos os setores foram lidos e uma única cópia passou no CRC.
    let mut read = |index| {
        let mut raw = [[0; 512]; 3];
        load(PROFILE + SLOTS[index], &mut raw)?;
        match slot(&raw, index) {
            Ok(record) => Ok((record, false)),
            Err(DAMAGED | CONFLICT) => Ok((None, true)),
            Err(reason) => Err(reason),
        }
    };
    match (read(0)?, read(1)?) {
        ((None, false), (None, false)) => Ok((None, false)),
        ((Some(a), _), (None, false)) if a.generation == 1 => Ok((Some(a), false)),
        ((Some(a), _), (Some(b), _)) if a.generation.abs_diff(b.generation) == 1 => {
            Ok((Some(if a.generation > b.generation { a } else { b }), false))
        }
        ((Some(valid), _), (None, _)) | ((None, _), (Some(valid), _)) => Ok((Some(valid), true)),
        // Sem cópia íntegra ou com duas gerações incompatíveis, não adivinhar.
        _ => Err(DAMAGED),
    }
}

/// Após identificar o sistema na GPT, ler o diário mesmo sem acesso de
/// escrita ou com uma das tabelas indisponível. Nenhuma operação de escrita
/// é exposta por Disk. Só a referência sem marca e sem registros retorna None.
pub(crate) fn read_session(
    disk: &mut impl crate::zfs::Disk,
    buf: &mut [u8; crate::personal::PREFS_SIZE],
) -> Result<Option<usize>> {
    if disk.sectors() != super::GPT_SECTORS {
        return Err(OUTSIDE);
    }
    let mut sector = [0; 512];
    disk.read(0, &mut sector)?;
    if !protective_mbr(&sector) {
        return Err(OUTSIDE);
    }
    disk.read(PROFILE, &mut sector)?;
    let installed = sector == deploy::marker(PROFILE);
    if !installed && sector != [0; 512] {
        return Err(DAMAGED);
    }
    let (record, _) = inspect_slots(|lba, raw| disk.read_run(lba, raw))?;
    let Some(record) = record else {
        // Um disco marcado ainda sem preferências requer primeiro acesso.
        return Ok(installed.then_some(0));
    };
    if !installed {
        return Err(DAMAGED);
    }
    buf.get_mut(..record.size)
        .ok_or(DAMAGED)?
        .copy_from_slice(&record.data[..record.size]);
    Ok(Some(record.size))
}

fn scan(media: &mut impl Media) -> Result<Option<Record>> {
    match inspect(media)? {
        (record, false) => Ok(record),
        (_, true) => Err(DAMAGED),
    }
}

fn restore(media: &mut impl Media, dst: &mut [u8], writable: bool) -> Result<(usize, bool)> {
    let (record, degraded) = inspect(media)?;
    let Some(record) = record else {
        return Ok((0, !writable));
    };
    dst.get_mut(..record.size)
        .ok_or("Destino pequeno demais")?
        .copy_from_slice(&record.data[..record.size]);
    Ok((
        record.size,
        degraded || !writable || record.generation == u64::MAX,
    ))
}

fn prepare(media: &mut impl Media, data: &[u8]) -> Result<Option<Record>> {
    if !(1..=MAX).contains(&data.len()) {
        return Err("Tamanho de ajustes inválido");
    }
    let generation = match scan(media)? {
        Some(old) if old.data[..old.size] == *data => return Ok(None),
        Some(old) => old.generation.checked_add(1).ok_or(DAMAGED)?,
        None => 1,
    };
    let mut record = Record {
        generation,
        size: data.len(),
        data: [0; MAX],
    };
    record.data[..data.len()].copy_from_slice(data);
    Ok(Some(record))
}

fn publish(media: &mut impl Media, record: &Record) -> Result<()> {
    let start = Permit::new(record.generation).start;
    let data = record.data.as_chunks::<512>().0;
    media.write(start + 1, data[0])?;
    media.write(start + 2, data[1])?;
    media.flush()?;
    // Nenhuma publicação se a placa perdeu uma gravação ou a marca mudou.
    if !marked(media)? || media.read(start + 1)? != data[0] || media.read(start + 2)? != data[1] {
        return Err(IO_ERROR);
    }
    media.write(start, record.header_for(MAGIC))?;
    media.flush()?;
    let saved = scan(media)?.ok_or(IO_ERROR)?;
    if saved.generation != record.generation
        || saved.size != record.size
        || saved.data != record.data
    {
        return Err(IO_ERROR);
    }
    Ok(())
}

impl Store {
    fn setup_ready(&self) -> bool {
        self.gpt() && self.queue.layout.is_none() && !self.queue.installing && self.queue.healthy()
    }

    pub fn setup_available(&mut self) -> bool {
        self.setup_ready() && marked(&mut self.queue).unwrap_or(false)
    }

    /// Tamanho restaurado e indicação de somente leitura, inclusive em mídia
    /// sem FLUSH, sem permissão de escrita ou com apenas uma cópia recuperável.
    pub fn setup_read(&mut self, dst: &mut [u8]) -> Result<(usize, bool)> {
        if !self.setup_ready() {
            return Err(OUTSIDE);
        }
        let writable = self.queue.setup_capable;
        let result = restore(&mut self.queue, dst, writable);
        if !matches!(result, Ok((_, false))) {
            self.queue.setup_capable = false;
        }
        result
    }

    pub fn setup_write(&mut self, data: &[u8]) -> Result<()> {
        // Exigir novamente as duas tabelas concordantes antes de autorizar
        // a gravação. A geometria Seven fixa o início da partição em LBA 2048.
        if !self.setup_ready() || !self.queue.setup_capable || crate::zfs::system(self)?.2 {
            return Err(OUTSIDE);
        }
        let Some(record) = prepare(&mut self.queue, data)? else {
            return Ok(());
        };
        self.queue.access = Access::Settings(Permit::new(record.generation));
        let result = publish(&mut self.queue, &record);
        self.queue.access = Access::GptReadOnly;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{tests::gpt_mbr, Layout, Sector, Stage, Transfer, GPT_SECTORS};

    #[derive(Clone)]
    struct Machine {
        mbr: Sector,
        slots: [Sector; 7],
        access: Access,
        operations: Vec<(u32, u64)>,
        read_failure: Option<u64>,
        stop: Option<usize>,
        lost: Option<u64>,
    }

    impl Machine {
        fn new() -> Self {
            let mut slots = [[0; 512]; 7];
            slots[0] = deploy::marker(PROFILE);
            Self {
                mbr: gpt_mbr(),
                slots,
                access: Access::GptReadOnly,
                operations: Vec::new(),
                read_failure: None,
                stop: None,
                lost: None,
            }
        }

        fn commit(&mut self, data: &[u8]) -> Result<()> {
            let Some(record) = prepare(self, data)? else {
                return Ok(());
            };
            self.access = Access::Settings(Permit::new(record.generation));
            let result = publish(self, &record);
            self.access = Access::GptReadOnly;
            result
        }

        fn step(&mut self, kind: u32, lba: u64) -> Result<()> {
            assert!(self.access.allows(kind, lba, None, false));
            if self.stop == Some(self.operations.len()) {
                return Err(IO_ERROR);
            }
            self.operations.push((kind, lba));
            self.access.completed(kind, lba);
            Ok(())
        }
    }

    impl Media for Machine {
        fn read(&mut self, lba: u64) -> Result<Sector> {
            assert!(self.access.allows(READ, lba, None, false));
            if self.read_failure == Some(lba) {
                return Err(IO_ERROR);
            }
            if lba == 0 {
                return Ok(self.mbr);
            }
            Ok(self.slots[(lba - PROFILE) as usize])
        }
        fn write(&mut self, lba: u64, data: Sector) -> Result<()> {
            self.step(WRITE, lba)?;
            if self.lost != Some(lba) {
                self.slots[(lba - PROFILE) as usize] = data;
            }
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            self.step(SYNC, 0)
        }
    }

    impl crate::zfs::Disk for Machine {
        fn sectors(&self) -> u64 {
            GPT_SECTORS
        }
        fn read(&mut self, lba: u64, dst: &mut Sector) -> Result<()> {
            *dst = Media::read(self, lba)?;
            Ok(())
        }
    }

    #[test]
    fn sessao_distingue_referencia_vazia_primeiro_acesso_e_marca_danificada() {
        let mut disk = Machine::new();
        let mut buf = [7; crate::personal::PREFS_SIZE];
        assert_eq!(read_session(&mut disk, &mut buf), Ok(Some(0)));
        disk.slots[0].fill(0);
        assert_eq!(read_session(&mut disk, &mut buf), Ok(None));
        for i in 0..7 {
            disk.slots[i][511] = 1;
            assert_eq!(read_session(&mut disk, &mut buf), Err(DAMAGED));
            disk.slots[i][511] = 0;
            disk.read_failure = Some(PROFILE + i as u64);
            assert_eq!(read_session(&mut disk, &mut buf), Err(IO_ERROR));
            disk.read_failure = None;
        }
        disk.mbr[510] = 0;
        assert_eq!(read_session(&mut disk, &mut buf), Err(OUTSIDE));
        assert_eq!(buf, [7; crate::personal::PREFS_SIZE]);
        assert!(disk.operations.is_empty());
    }

    #[test]
    fn sessao_le_geracao_integra_sem_escrever_e_rejeita_registros_orfaos() {
        let mut disk = Machine::new();
        disk.commit(b"anterior").unwrap();
        disk.commit(b"atual").unwrap();
        disk.operations.clear();
        let mut buf = [0; crate::personal::PREFS_SIZE];
        assert_eq!(read_session(&mut disk, &mut buf), Ok(Some(5)));
        assert_eq!(&buf[..5], b"atual");
        disk.slots[0].fill(0);
        assert_eq!(read_session(&mut disk, &mut buf), Err(DAMAGED));
        disk.slots[0] = deploy::marker(PROFILE);
        disk.slots[5][0] ^= 1;
        assert_eq!(read_session(&mut disk, &mut buf), Ok(Some(8)));
        assert_eq!(&buf[..8], b"anterior");
        disk.slots[1][0] ^= 1;
        assert_eq!(read_session(&mut disk, &mut buf), Err(DAMAGED));
        assert!(disk.operations.is_empty());
    }

    #[test]
    fn ajustes_alternam_slots_sem_alterar_marcador_ou_regravar_estado_igual() {
        let mut disk = Machine::new();
        let mut dst = [7; MAX];
        assert_eq!(restore(&mut disk, &mut dst, true), Ok((0, false)));
        assert_eq!(restore(&mut disk, &mut dst, false), Ok((0, true)));
        assert_eq!(dst, [7; MAX]);
        assert!(disk.commit(&[]).is_err());
        assert!(disk.commit(&[1; MAX + 1]).is_err());
        assert!(disk.operations.is_empty());
        for (n, value) in [&b"pc"[..], &[3; MAX], &[4; 513], &[0; 1]]
            .into_iter()
            .enumerate()
        {
            disk.operations.clear();
            disk.commit(value).unwrap();
            disk.commit(value).unwrap();
            let first = PROFILE + SLOTS[n % 2];
            assert_eq!(
                disk.operations,
                [
                    (WRITE, first + 1),
                    (WRITE, first + 2),
                    (SYNC, 0),
                    (WRITE, first),
                    (SYNC, 0)
                ]
            );
            assert_eq!(disk.slots[0], deploy::marker(PROFILE));
            assert_eq!(disk.access, Access::GptReadOnly);
            assert_eq!(restore(&mut disk, &mut dst, true), Ok((value.len(), false)));
            assert_eq!(restore(&mut disk, &mut dst, false), Ok((value.len(), true)));
            assert_eq!(&dst[..value.len()], value);
            assert!(restore(&mut disk, &mut dst[..value.len() - 1], true).is_err());
        }
    }

    fn blocked(mut disk: Machine, expected: Option<&[u8]>) {
        let original = disk.slots;
        disk.operations.clear();
        for writable in [true, false] {
            let mut dst = [7; MAX];
            let result = restore(&mut disk, &mut dst, writable);
            if let Some(bytes) = expected {
                assert_eq!(result, Ok((bytes.len(), true)));
                assert_eq!(&dst[..bytes.len()], bytes);
                assert!(dst[bytes.len()..].iter().all(|&b| b == 7));
            } else {
                assert!(result.is_err());
                assert_eq!(dst, [7; MAX]);
            }
        }
        assert!(scan(&mut disk).is_err());
        assert!(disk.commit(b"novo").is_err());
        assert!(disk.operations.is_empty());
        assert_eq!(disk.slots, original);
    }

    #[test]
    fn rejeita_dados_estranhos_e_corrupcao_ate_na_copia_inativa() {
        let mut empty = Machine::new();
        empty.slots[6][511] = 9;
        blocked(empty, None);
        let mut disk = Machine::new();
        disk.commit(b"um").unwrap();
        disk.commit(b"dois").unwrap();
        for i in 0..7 {
            for offset in [0, 16, 24, 27, 28, 45, 511] {
                let mut changed = disk.clone();
                changed.slots[i][offset] ^= 1;
                let intact: Option<&[u8]> = match i {
                    0 => None,
                    1..=3 => Some(b"dois"),
                    _ => Some(b"um"),
                };
                blocked(changed, intact);
            }
            let mut unreadable = disk.clone();
            unreadable.read_failure = Some(PROFILE + i as u64);
            blocked(unreadable, None);
        }
        let mut other = disk.clone();
        other.mbr = deploy::marker(0);
        blocked(other, None);
        let mut missing = disk.clone();
        missing.slots[1..4].fill([0; 512]);
        blocked(missing, Some(b"dois"));
        let mut damaged = disk.clone();
        damaged.slots[1][0] ^= 1;
        damaged.slots[4][0] ^= 1;
        blocked(damaged, None);
        let mut stale = scan(&mut disk).unwrap().unwrap();
        stale.generation = 6;
        disk.slots[4] = stale.header_for(MAGIC);
        blocked(disk, None);
    }

    #[test]
    fn nao_reutiliza_cabecalho_alheio_nem_aceita_geracao_fora_do_slot() {
        let mut disk = Machine::new();
        disk.commit(b"um").unwrap();
        for i in 4..=6 {
            let mut alien = disk.clone();
            alien.slots[i][0] = 3;
            blocked(alien, Some(b"um"));
        }
        disk.commit(b"dois").unwrap();
        let mut record = scan(&mut disk).unwrap().unwrap();
        for generation in [0, 1, 3] {
            let mut wrong = disk.clone();
            record.generation = generation;
            wrong.slots[4] = record.header_for(MAGIC);
            blocked(wrong, Some(b"um"));
        }
        // Uma sequência válida mas sem geração seguinte não admite escrita.
        for (slot, generation) in [(0, u64::MAX), (1, u64::MAX - 1)] {
            let raw = disk.slots[1 + 3 * slot..].first_chunk().unwrap();
            let mut value = super::slot(raw, slot).unwrap().unwrap();
            value.generation = generation;
            disk.slots[1 + 3 * slot] = value.header_for(MAGIC);
        }
        let mut dst = [0; MAX];
        assert_eq!(restore(&mut disk, &mut dst, true), Ok((2, true)));
        assert_eq!(&dst[..2], b"um");
        disk.operations.clear();
        assert!(disk.commit(b"novo").is_err());
        assert!(disk.operations.is_empty());
    }

    #[test]
    fn interrupcao_ou_gravacao_perdida_preserva_slot_anterior() {
        let mut base = Machine::new();
        base.commit(b"inicial").unwrap();
        base.operations.clear();
        for step in 0..5 {
            let mut disk = base.clone();
            disk.stop = Some(step);
            assert_eq!(disk.commit(&[1; MAX]), Err(IO_ERROR));
            assert_eq!(disk.slots[..4], base.slots[..4]);
            assert_eq!(disk.access, Access::GptReadOnly);
            if (1..4).contains(&step) {
                disk.stop = None;
                blocked(disk, Some(b"inicial"));
            }
        }
        for sector in [1028, 1029, 1030] {
            let mut disk = base.clone();
            disk.lost = Some(sector);
            assert!(disk.commit(&[1; MAX]).is_err());
            assert_eq!(disk.slots[..4], base.slots[..4]);
            assert_eq!(disk.slots[4], [0; 512]);
            if sector != 1028 {
                assert!(!disk.operations.contains(&(WRITE, 1028)));
            }
            blocked(disk, Some(b"inicial"));
        }
        // Outra interrupção, agora com um cabeçalho antigo no destino.
        base.commit(b"segunda").unwrap();
        for step in 1..4 {
            let mut disk = base.clone();
            disk.operations.clear();
            disk.stop = Some(step);
            assert_eq!(disk.commit(&[2; MAX]), Err(IO_ERROR));
            disk.stop = None;
            blocked(disk, Some(b"segunda"));
        }
    }

    #[test]
    fn cada_autorizacao_restringe_o_transporte_a_um_unico_setor_por_vez() {
        assert!(eligible(Access::GptReadOnly, FLUSH));
        for flags in [0, RO, RO | FLUSH] {
            assert!(!eligible(Access::GptReadOnly, flags));
        }
        assert!(!eligible(Access::Personal, FLUSH));
        assert!(!eligible(Access::GptDestination(Stage::Copy), FLUSH));
        for (generation, first) in [(1, 1025), (2, 1028), (3, 1025)] {
            let mut access = Access::Settings(Permit::new(generation));
            for (kind, lba) in [
                (WRITE, first + 1),
                (WRITE, first + 2),
                (SYNC, 0),
                (WRITE, first),
                (SYNC, 0),
            ] {
                assert!(access.allows(kind, lba, None, false));
                assert!(!access.allows(kind, lba, None, true));
                assert!(!access.allows(kind, lba, Some(Layout::Destination), false));
                assert!(Transfer::Write(&[[0; 512]; 2])
                    .check(lba, access, None, false)
                    .is_err());
                for sector in [
                    0,
                    1,
                    34,
                    1023,
                    1024,
                    1025,
                    1026,
                    1027,
                    1028,
                    1029,
                    1030,
                    1031,
                    2048,
                    GPT_SECTORS - 1,
                    u64::MAX,
                ] {
                    for op in [WRITE, SYNC, 11] {
                        assert_eq!(
                            access.allows(op, sector, None, false),
                            (op, sector) == (kind, lba)
                        );
                    }
                }
                access.completed(READ, PROFILE);
                access.completed(kind, lba);
            }
            for lba in 0..=1031 {
                assert!(!access.allows(WRITE, lba, None, false));
                assert!(!access.allows(SYNC, lba, None, false));
            }
        }
    }
}
