//! Ensaio isolado, executado por tools/zfs_bench.py no hospedeiro.
//! O contador externo ao kernel mede o tamanho solicitado, sem arredondamento.
#![allow(dead_code, unused_imports)]
extern crate alloc;
mod zfs;
use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use zfs::{Disk, Volume};

// Dependências fora do leitor. A entrada começa no vdev, antes de qualquer
// teste de GPT. Se o caminho mudar e consultar a GPT, interromper o ensaio.
mod apps {
    include!("limites.rs");
}
mod boot {
    #[derive(Debug, PartialEq, Eq)]
    pub enum Installed {
        Gpt([u8; 16], [u8; 16]),
    }
}
mod store {
    pub fn crc32(_: &[u8]) -> u32 {
        unreachable!("GPT fora do escopo do ensaio")
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static SUM: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static LARGEST: AtomicUsize = AtomicUsize::new(0);

struct Meter;
#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn acquired(size: usize) {
    PEAK.fetch_max(HELD.fetch_add(size, Relaxed) + size, Relaxed);
    LARGEST.fetch_max(size, Relaxed);
    CALLS.fetch_add(1, Relaxed);
    SUM.fetch_add(size, Relaxed);
}

// Um processo, uma thread e um único trecho medido de cada vez. Os métodos
// delegam os mesmos ponteiros e layouts ao System. Nenhum contador aloca.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() && ACTIVE.load(Relaxed) {
            acquired(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if ACTIVE.load(Relaxed) {
            HELD.fetch_sub(l.size(), Relaxed);
        }
        unsafe { System.dealloc(p, l) };
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(p, l, n) };
        if !ptr.is_null() && ACTIVE.load(Relaxed) {
            HELD.fetch_sub(l.size(), Relaxed);
            acquired(n);
        }
        ptr
    }
}

struct Raw {
    file: File,
    count: u64,
    visited: Vec<u64>,
    reads: usize,
    repeated: usize,
}

impl Disk for Raw {
    fn sectors(&self) -> u64 {
        self.count
    }
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> zfs::Result<()> {
        if lba >= self.count {
            return Err("LBA fora dos limites");
        }
        self.file
            .read_exact_at(dst, lba * 512)
            .map_err(|_| "Leitura incompleta")?;
        let word = &mut self.visited[lba as usize / 64];
        let mask = 1 << (lba % 64);
        self.repeated += usize::from(*word & mask != 0);
        *word |= mask;
        self.reads += 1;
        Ok(())
    }
}

fn measure<T>(label: &str, disk: &mut Raw, f: impl FnOnce(&mut Raw) -> T) -> T {
    let start = HELD.load(Relaxed);
    let reads = disk.reads;
    let repeated = disk.repeated;
    PEAK.store(start, Relaxed);
    for c in [&CALLS, &SUM, &LARGEST] {
        c.store(0, Relaxed);
    }
    ACTIVE.store(true, Relaxed);
    let result = f(disk);
    ACTIVE.store(false, Relaxed);
    println!(
        "{label}\t{start}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        PEAK.load(Relaxed),
        HELD.load(Relaxed),
        SUM.load(Relaxed),
        CALLS.load(Relaxed),
        LARGEST.load(Relaxed),
        disk.reads - reads,
        disk.repeated - repeated
    );
    result
}

const EXPECTED: [(&str, &[u8]); 3] = [
    ("teste.elf", include_bytes!("../tests/linux/saida.elf")),
    ("teste.exe", include_bytes!("../tests/windows/saida.exe")),
    ("teste.apk", include_bytes!("../tests/android/saida.apk")),
];

fn main() {
    let file = File::open(std::env::args_os().nth(1).unwrap()).unwrap();
    let count = file.metadata().unwrap().len() / 512;
    let mut disk = Raw {
        file,
        count,
        visited: vec![0; count.div_ceil(64) as usize],
        reads: 0,
        repeated: 0,
    };
    let mut seen = [false; 3];
    let mut verify = |i: usize, name: &str, data: &[u8]| {
        assert!(
            !seen[i] && (name, data) == EXPECTED[i],
            "Aplicativo ausente, repetido ou divergente"
        );
        seen[i] = true;
    };
    let volume = measure("abertura", &mut disk, |d| Volume::open(d).unwrap());
    assert_eq!(volume.labels, 4);
    assert!(volume.txg > 0);
    if std::env::args().nth(2).unwrap() == "integral" {
        // No kernel estes destinos são páginas DMA, fora do heap do leitor.
        // Reservá-los à parte evita atribuir os bytes dos apps ao leitor.
        let mut storage = EXPECTED.map(|(_, b)| Some(vec![0; b.len()].leak()));
        let count = measure("catalogo", &mut disk, |d| {
            volume
                .catalog(
                    d,
                    |n| {
                        storage
                            .iter_mut()
                            .find(|x| x.as_ref().is_some_and(|s| s.len() == n))
                            .and_then(Option::take)
                            .ok_or("Tamanho divergente")
                    },
                    &mut verify,
                )
                .unwrap()
        });
        assert_eq!(count, 3);
        assert!(storage.iter().all(Option::is_none));
        measure("liberar_volume", &mut disk, |_| drop(volume));
    } else {
        #[cfg(por_demanda)]
        {
            let entries = measure("indice", &mut disk, |d| volume.index(d).unwrap());
            assert_eq!(entries.len(), 3);
            // O sistema mantém apenas o índice entre a sondagem e o clique.
            measure("liberar_volume", &mut disk, |_| drop(volume));
            for (i, (name, expected)) in EXPECTED.iter().enumerate() {
                let entry = entries.iter().find(|e| e.idx == i).unwrap();
                assert_eq!(entry.size, expected.len());
                measure(name, &mut disk, |d| {
                    let data = entry.load(d).unwrap();
                    verify(i, &entry.name, &data);
                });
            }
            measure("liberar_indice", &mut disk, |_| drop(entries));
        }
        #[cfg(not(por_demanda))]
        panic!("Esta versão não possui índice sob demanda")
    }
    assert_eq!(seen, [true; 3]);
    assert_eq!(HELD.load(Relaxed), 0, "Bytes retidos pelo leitor");
}
