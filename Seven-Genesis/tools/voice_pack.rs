#[path = "../src/voice_features.rs"]
mod features;
use std::io::{Read, Write};
fn main() {
    let mut stream = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut id = [0u8; 1];
    let mut samples = [0u8; 40000];
    while stream.read_exact(&mut id).is_ok() {
        stream.read_exact(&mut samples).unwrap();
        let raw: Vec<_> = samples
            .chunks_exact(2)
            .map(|x| i16::from_le_bytes([x[0], x[1]]))
            .collect();
        let frames = features::extract(&raw).expect("sem fala");
        assert_eq!(features::distance(&frames, &frames), 0);
        out.write_all(&[id[0], frames.len() as u8]).unwrap();
        out.write_all(frames.as_flattened()).unwrap();
    }
}
