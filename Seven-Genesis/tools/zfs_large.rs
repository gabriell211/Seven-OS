// Incluído após o alocador, Raw e measure de tools/zfs_bench.rs pelo ensaio
// de carga. A mesma instrumentação serve às duas versões do leitor.

const FILES: &str = include_str!("../tests/zfs/carga/files.sha256");

fn main() {
    let file = File::open(std::env::args_os().nth(1).unwrap()).unwrap();
    let count = file.metadata().unwrap().len() / 512;
    assert_eq!(count, 128 * 2048);
    let mut disk = Raw {
        file,
        count,
        visited: vec![0; count.div_ceil(64) as usize],
        reads: 0,
        repeated: 0,
    };
    let volume = measure("abertura", &mut disk, |d| Volume::open(d).unwrap());
    assert_eq!(volume.labels, 4);
    assert!(volume.txg > 0);
    let entries = measure("indice", &mut disk, |d| volume.index(d).unwrap());
    assert_eq!(entries.len(), 24);
    measure("liberar_volume", &mut disk, |_| drop(volume));

    let resident = HELD.load(Relaxed);
    for line in FILES.lines() {
        let Some((expected, name)) = line.split_once("  Seven/Aplicativos/") else {
            continue;
        };
        let entry = entries.iter().find(|item| item.name == name).unwrap();
        assert_eq!(
            name.rsplit_once('.').unwrap().1,
            ["elf", "exe", "apk"][entry.idx]
        );
        let data = measure(name, &mut disk, |d| entry.load(d).unwrap());
        assert_eq!(data.len(), entry.size);
        if entry.idx == 0 {
            assert_eq!(data.len(), 3 * 1024 * 1024);
        }
        // Verificação e formatação fora dos trechos medidos. O vetor continua
        // registrado enquanto se comparam todos os bytes com o manifesto.
        let hash = ring::digest::digest(&ring::digest::SHA256, &data);
        let actual = hash
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        assert_eq!(actual, expected, "SHA-256 divergente em {name}");
        measure(&format!("liberar_{name}"), &mut disk, |_| drop(data));
        assert_eq!(HELD.load(Relaxed), resident, "Memória retida após {name}");
    }
    measure("liberar_indice", &mut disk, |_| drop(entries));
    assert_eq!(HELD.load(Relaxed), 0);
}
