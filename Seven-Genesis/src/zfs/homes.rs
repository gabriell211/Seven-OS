//! A autorização é vinculada à raiz do modelo exportado pelo OpenZFS.
//! Um pool importado e alterado externamente exige outra validação.
use super::{dmu, label, le64, zap, Disk, Result, BAD};
const FIRST: u64 = 371 * 2048;
const LEN: u64 = 128 * 2048;
struct Partition<'a, D>(&'a mut D);
impl<D: Disk> Disk for Partition<'_, D> {
    fn sectors(&self) -> u64 {
        LEN
    }
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
        self.check_run(lba, 1)?;
        self.0.read(FIRST + lba, dst)
    }
    fn read_run(&mut self, lba: u64, dst: &mut [[u8; 512]]) -> Result<()> {
        self.check_run(lba, dst.len())?;
        self.0.read_run(FIRST + lba, dst)
    }
}
pub(crate) fn personal_files(disk: &mut impl Disk) -> Result<Option<[u64; 2]>> {
    if disk.sectors() != 500 * 2048 {
        return Err(BAD);
    }
    let mut disk = Partition(disk);
    let mut marker = [0; 512];
    disk.read(32, &mut marker)?;
    if marker == [0; 512] {
        for lba in [512 + 32, LEN - 1024 + 32, LEN - 512 + 32] {
            disk.read(lba, &mut marker)?;
            if marker != [0; 512] {
                return Err(BAD);
            }
        }
        return Ok(None);
    }
    let head = label::select(&mut disk)?;
    if head.labels != 4 || &head.bp != include_bytes!("../../assets/dados/pessoas.bp") {
        return Err("Modelo de dados não reconhecido");
    }
    let (meta, root) = dmu::root(&mut disk, &head.bp)?;
    let top = meta.child(&mut disk, root)?;
    let id = zap(&mut disk, &top, "Contas")? & 0xffff_ffff_ffff;
    let folder = meta.child(&mut disk, id)?;
    if !folder.is_dir()? {
        return Err(BAD);
    }
    let mut files = [0; 2];
    for (i, name) in ["A.s7", "B.s7"].into_iter().enumerate() {
        let id = zap(&mut disk, &folder, name)? & 0xffff_ffff_ffff;
        let node = meta.child(&mut disk, id)?;
        let bp = node.home_pointer()?;
        // Um único bloco de dados de 32 KiB, sem cópias, gang, compressão
        // ou soma interna. O registro cobre cabeçalho e conteúdo com SHA-256.
        if le64(bp, 0)? != 64
            || bp[16..48] != [0; 32]
            || bp[48..56] != [63, 0, 63, 0, 2, 2, 19, 128]
            || bp[96..] != [0; 32]
        {
            return Err(BAD);
        }
        let relative = le64(bp, 8)?;
        if relative > LEN - 8192 - 1024 - 64 {
            return Err(BAD);
        }
        files[i] = FIRST + 8192 + relative;
    }
    if files[0].abs_diff(files[1]) < 64 {
        return Err(BAD);
    }
    Ok(Some(files))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arquivos_identificados_pelo_openzfs() {
        let raw = std::process::Command::new("zstd")
            .args(["-dc", "assets/dados/pessoas.raw.zst"])
            .output()
            .unwrap();
        assert!(raw.status.success());
        struct Image(alloc::vec::Vec<u8>);
        impl Disk for Image {
            fn sectors(&self) -> u64 {
                500 * 2048
            }
            fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
                let off = (lba - FIRST) as usize * 512;
                dst.copy_from_slice(&self.0[off..off + 512]);
                Ok(())
            }
        }
        let mut disk = Image(raw.stdout);
        let files = personal_files(&mut disk).unwrap().unwrap();
        for (i, lba) in files.into_iter().enumerate() {
            let start = (lba - FIRST) as usize * 512;
            assert!(disk.0[start..start + 32768]
                .iter()
                .all(|&v| v == b'A' + i as u8));
        }
    }
}
