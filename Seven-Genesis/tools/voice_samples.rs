//! Exercita o mesmo extrator com outras velocidades e alturas de fala.
extern crate alloc;
#[path = "../src/orbit_voice.rs"]
mod orbit_voice;
#[path = "../src/voice_features.rs"]
mod voice_features;
use std::io::Read;
fn main() {
    let mut buf = [0; 40000];
    let mut input = std::io::stdin().lock();
    let mut vocab = orbit_voice::Vocabulary::default();
    let mut count = 0;
    while input.read_exact(&mut buf).is_ok() {
        let samples: Vec<_> = buf
            .chunks_exact(2)
            .map(|p| i16::from_le_bytes([p[0], p[1]]))
            .collect();
        println!("{count} {:?}", vocab.recognize(&samples));
        if count == 0 {
            vocab.teach("Exemplo".into(), &samples).unwrap();
            vocab.clear();
        }
        count += 1;
    }
    assert!(count > 0);
}
