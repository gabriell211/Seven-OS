//! Leitor ZFS do Genesis. Não importa pools no hospedeiro nem emite gravações.
//! Os LBAs do vdev são relativos à partição, com limite no transporte.
#![forbid(unsafe_code)]
use alloc::vec::Vec;
use core::str;
use dmu::Node;

mod block;
mod dmu;
mod gpt;
mod homes;
pub(crate) use homes::personal_files;
mod label;
pub(crate) use gpt::system;
mod zap;

pub(crate) type Result<T> = core::result::Result<T, &'static str>;
const BAD: &str = "Estrutura ZFS inválida";

pub(crate) trait Disk {
    fn sectors(&self) -> u64;
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()>;

    // Cada pedido cabe em um bloco do perfil suportado. A validação inclui
    // o último setor antes do primeiro acesso, mesmo sem suporte a lotes.
    fn check_run(&self, lba: u64, count: usize) -> Result<()> {
        if !(1..=256).contains(&count)
            || lba
                .checked_add(count as u64)
                .is_none_or(|end| end > self.sectors())
        {
            return Err("Intervalo de leitura fora do volume");
        }
        Ok(())
    }
    fn read_run(&mut self, lba: u64, dst: &mut [[u8; 512]]) -> Result<()> {
        self.check_run(lba, dst.len())?;
        for (i, sector) in dst.iter_mut().enumerate() {
            self.read(lba + i as u64, sector)?;
        }
        Ok(())
    }
}

fn sha256(data: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, data)
        .as_ref()
        .try_into()
        .unwrap()
}

fn le64(data: &[u8], offset: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        data.get(offset..)
            .and_then(|s| s.first_chunk())
            .copied()
            .ok_or(BAD)?,
    ))
}

// MicroZAP grava valores inteiros em entradas de 64 bytes, nome no byte 14.
fn entries(data: &[u8], mut visit: impl FnMut(&str, u64) -> Result<()>) -> Result<()> {
    if data.len() < 64 || !data.len().is_multiple_of(64) || le64(data, 0)? != 0x8000_0000_0000_0003
    {
        return Err("Formato de diretório ZFS não suportado");
    }
    for record in data[64..].as_chunks::<64>().0 {
        let s = &record[14..];
        if s[0] == 0 {
            continue;
        }
        let end = s.iter().position(|&b| b == 0).ok_or(BAD)?;
        let key = str::from_utf8(&s[..end]).map_err(|_| BAD)?;
        visit(key, le64(record, 0)?)?;
    }
    Ok(())
}
fn map(disk: &mut impl Disk, node: &Node) -> Result<Vec<u8>> {
    if node.max_block != 0 {
        return Err("Mapa ZFS extenso não suportado");
    }
    node.block(disk, 0)
}
fn zap(disk: &mut impl Disk, node: &Node, name: &str) -> Result<u64> {
    if node.max_block > 0 {
        return zap::find(disk, node, name);
    }
    let mut found = None;
    entries(&map(disk, node)?, |key, value| {
        if key == name && found.replace(value).is_some() {
            return Err("Entrada ZFS duplicada");
        }
        Ok(())
    })?;
    found.ok_or("Entrada ZFS ausente")
}

/// Descritor ancorado em blocos verificados do índice. Os dados do programa
/// não são retidos entre aberturas. O Vec é liberado depois que o carregador
/// copia os segmentos ou o interpretador devolve o resultado.
pub(crate) struct Entry {
    pub idx: usize,
    pub name: alloc::string::String,
    pub size: usize,
    node: Node,
}

impl Entry {
    pub fn load(&self, disk: &mut impl Disk) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        data.try_reserve_exact(self.size)
            .map_err(|_| "Memória insuficiente para abrir o aplicativo")?;
        data.resize(self.size, 0);
        self.node.copy_file(disk, &mut data)?;
        Ok(data)
    }
}

pub(crate) struct Volume {
    meta: Node,
    root: u64,
    pub txg: u64,
    pub labels: u8,
}
impl Volume {
    pub fn open(disk: &mut impl Disk) -> Result<Self> {
        let head = label::select(disk)?;
        let (meta, root) = dmu::root(disk, &head.bp)?;
        Ok(Self {
            meta,
            root,
            txg: head.txg,
            labels: head.labels,
        })
    }
    pub fn directory(&self, disk: &mut impl Disk, path: &str) -> Result<Vec<u8>> {
        let mut dir = self.meta.child(disk, self.root)?;
        for name in path.split('/') {
            if name.is_empty() || matches!(name, "." | "..") || !dir.is_dir()? {
                return Err("Caminho Seven inválido");
            }
            let id = zap(disk, &dir, name)? & 0xffff_ffff_ffff;
            dir = self.meta.child(disk, id)?;
        }
        if !dir.is_dir()? {
            return Err("Pasta Seven ausente");
        }
        map(disk, &dir)
    }
    fn file(&self, disk: &mut impl Disk, entry: u64) -> Result<Node> {
        let node = self.meta.child(disk, entry & 0xffff_ffff_ffff)?;
        if node.is_dir()? {
            return Err("Arquivo esperado");
        }
        Ok(node)
    }
    pub fn index(&self, disk: &mut impl Disk) -> Result<Vec<Entry>> {
        let list = self.directory(disk, "Seven/Aplicativos")?;
        let mut counts = [0usize; 3];
        let mut pending = Vec::<Entry>::new();
        entries(&list, |name, entry| {
            let Some((stem, ext)) = name.rsplit_once('.') else {
                return Ok(());
            };
            let Some(i) = ["elf", "exe", "apk"]
                .iter()
                .position(|s| ext.eq_ignore_ascii_case(s))
            else {
                return Ok(());
            };
            if stem.is_empty()
                || name.len() > 32
                || name.contains(['/', '\\', ':', '"'])
                || name.chars().any(char::is_control)
                || counts[i] >= crate::apps::PAGES
            {
                return Ok(());
            }
            if pending
                .iter()
                .any(|file| name.eq_ignore_ascii_case(&file.name))
            {
                return Err("Nome de aplicativo ambíguo");
            }
            let file = self.file(disk, entry)?;
            let size = file.file_size()?;
            let limit = if i == 0 { 3 * 1024 * 1024 } else { 128 * 1024 };
            if size == 0 || size > limit {
                return Err("Aplicativo ZFS fora do limite");
            }
            pending
                .try_reserve(1)
                .map_err(|_| "Memória insuficiente para o catálogo")?;
            let mut owned = alloc::string::String::new();
            owned.try_reserve_exact(name.len()).map_err(|_| BAD)?;
            owned.push_str(name);
            pending.push(Entry {
                idx: i,
                name: owned,
                size,
                node: file,
            });
            counts[i] += 1;
            Ok(())
        })?;
        Ok(pending)
    }

    // Ensaio de equivalência com a leitura integral anterior. No sistema
    // instalado usa-se apenas index() e, sob demanda, Entry::load().
    #[cfg(test)]
    pub fn catalog(
        &self,
        disk: &mut impl Disk,
        mut reserve: impl FnMut(usize) -> Result<&'static mut [u8]>,
        mut publish: impl FnMut(usize, &str, &'static [u8]),
    ) -> Result<usize> {
        let mut pending = Vec::new();
        for item in self.index(disk)? {
            let dst = reserve(item.size)?;
            item.node.copy_file(disk, dst)?;
            pending.push((item.idx, item.name, dst));
        }
        let count = pending.len();
        for (i, name, data) in pending {
            publish(i, &name, data);
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lote_nao_ultrapassa_o_volume_nem_por_um_setor() {
        let mut disk = TestDisk(alloc::vec![42; 3*512]);
        let mut buf = [[0; 512]; 2];
        for lba in [2, u64::MAX - 1, u64::MAX] {
            assert!(disk.read_run(lba, &mut buf).is_err());
            assert_eq!(buf, [[0; 512]; 2]);
        }
        assert!(disk.read_run(0, &mut []).is_err());
        disk.read_run(1, &mut buf).unwrap();
        assert_eq!(buf, [[42; 512]; 2]);
    }
    struct TestDisk(Vec<u8>);
    impl Disk for TestDisk {
        fn sectors(&self) -> u64 {
            self.0.len() as u64 / 512
        }
        fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
            let sector = self
                .0
                .as_chunks::<512>()
                .0
                .get(lba as usize)
                .ok_or("Leitura incompleta")?;
            *dst = *sector;
            Ok(())
        }
    }

    #[test]
    fn openzfs_exportado() {
        let bytes = match std::env::var_os("GENESIS_ZFS") {
            Some(path) => std::fs::read(path).unwrap(),
            None => {
                let out = std::process::Command::new("zstd")
                    .args(["-dqc", "tests/zfs/genesis.raw.zst"])
                    .output()
                    .expect("Instale zstd para o ensaio ZFS");
                assert!(out.status.success());
                out.stdout
            }
        };
        assert_eq!(bytes.len(), 128 * 1024 * 1024);
        let mut d = TestDisk(bytes);
        let volume = Volume::open(&mut d).unwrap();
        assert!(volume.txg > 0);
        assert_eq!(volume.labels, 4);
        let entries = volume
            .directory(&mut d, "Pessoas/Gabriel/Documentos")
            .unwrap();
        let mut note = None;
        super::entries(&entries, |key, v| {
            if key == "nota.txt" {
                note = Some(v);
            }
            Ok(())
        })
        .unwrap();
        let node = volume.file(&mut d, note.unwrap()).unwrap();
        let mut text = vec![0; node.file_size().unwrap()];
        node.copy_file(&mut d, &mut text).unwrap();
        assert_eq!(text, "Olá, Seven Genesis!\n".as_bytes());
        let expected: [&[u8]; 3] = [
            include_bytes!("../tests/linux/saida.elf"),
            include_bytes!("../tests/windows/saida.exe"),
            include_bytes!("../tests/android/saida.apk"),
        ];
        let index = volume.index(&mut d).unwrap();
        assert_eq!(index.len(), 3);
        for app in &index {
            assert_eq!(app.load(&mut d).unwrap(), expected[app.idx]);
        }
        // O disco pode ter mudado após a enumeração. Um índice válido não
        // permite executar bytes que falharam na leitura ou no checksum.
        struct Broken(u64);
        impl Disk for Broken {
            fn sectors(&self) -> u64 {
                self.0
            }
            fn read(&mut self, _: u64, dst: &mut [u8; 512]) -> Result<()> {
                dst.fill(0xa5);
                Ok(())
            }
        }
        for app in &index {
            assert!(app.load(&mut Broken(d.sectors())).is_err());
            assert_eq!(app.load(&mut d).unwrap(), expected[app.idx]);
        }
        let mut seen = [false; 3];
        let total = volume
            .catalog(
                &mut d,
                |n| Ok(vec![0; n].leak()),
                |i, name, data| {
                    assert_eq!(name, ["teste.elf", "teste.exe", "teste.apk"][i]);
                    assert_eq!(data, expected[i]);
                    seen[i] = true;
                },
            )
            .unwrap();
        assert_eq!(total, 3);
        assert_eq!(seen, [true; 3]);
        let mut allocations = 0;
        let rejected = volume.catalog(
            &mut d,
            |n| {
                allocations += 1;
                if allocations == 2 {
                    return Err("Falha simulada");
                }
                Ok(vec![0; n].leak())
            },
            |_, _, _| panic!("Catálogo incompleto publicado"),
        );
        assert_eq!(rejected, Err("Falha simulada"));
        // Retirar só os uberblocks da última transação. Os anteriores
        // ainda têm checksum válido, mas não podem ser escolhidos.
        let mut changed = vec![];
        for first in [0, 512, d.sectors() - 1024, d.sectors() - 512] {
            for block in 0..128 {
                let start = ((first + 256) * 512 + 1024 * block) as usize;
                if le64(&d.0, start) == Ok(0x00ba_b10c) && le64(&d.0, start + 16) == Ok(volume.txg)
                {
                    d.0[start] ^= 1;
                    changed.push(start);
                }
            }
        }
        assert!(!changed.is_empty());
        assert!(Volume::open(&mut d).is_err());
        for index in changed {
            d.0[index] ^= 1;
        }
        for lba in [0, 512, d.sectors() - 1024, d.sectors() - 512] {
            d.0[(lba as usize + 32) * 512] ^= 1;
            if lba == 0 {
                assert_eq!(Volume::open(&mut d).unwrap().labels, 3);
            }
        }
        assert!(Volume::open(&mut d).is_err());
        println!(
            "ZFS txg={} labels={} arquivos={}",
            volume.txg,
            volume.labels,
            total + 1
        );
    }

    #[test]
    fn microzap_invalidos() {
        let mut zap = [0; 128];
        assert!(entries(&zap, |_, _| Ok(())).is_err());
        zap[..8].copy_from_slice(&0x8000_0000_0000_0003u64.to_le_bytes());
        zap[78..].fill(65);
        assert!(entries(&zap, |_, _| Ok(())).is_err());
        zap[127] = 0;
        assert!(entries(&zap, |k, _| {
            assert_eq!(k.len(), 49);
            Ok(())
        })
        .is_ok());
    }
}
