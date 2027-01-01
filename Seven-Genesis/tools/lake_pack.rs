//! Compactador do papel de parede, usado apenas na compilação.
//! SLK1: assinatura, tamanho original e FNV-1a de 32 bits em little-endian,
//! seguidos de códigos de comprimento variável, bit menos significativo primeiro.
#![forbid(unsafe_code)]

pub fn pack(rgb: &[u8]) -> Vec<u8> {
    let size = u32::try_from(rgb.len()).expect("imagem com mais de 4 GiB");
    let checksum = rgb.iter().fold(0x811c_9dc5u32, |acc, &byte| {
        (acc ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let mut packed = Vec::with_capacity(12 + rgb.len() / 2);
    packed.extend_from_slice(b"SLK1");
    packed.extend_from_slice(&size.to_le_bytes());
    packed.extend_from_slice(&checksum.to_le_bytes());

    let (mut bits, mut count) = (0u32, 0u32);
    let mut put = |delta: u8| {
        let (code, len) = encode(delta);
        bits |= code << count;
        count += len;
        while count >= 8 {
            packed.push(bits as u8);
            bits >>= 8;
            count -= 8;
        }
    };

    // O verde costuma variar junto com os demais canais. Codificar a
    // diferença do verde e apenas o resíduo dessa previsão para R e B.
    let mut previous = [0u8; 3];
    let (pixels, tail) = rgb.as_chunks::<3>();
    for pixel in pixels {
        let green = pixel[1].wrapping_sub(previous[1]);
        put(green);
        put(pixel[0].wrapping_sub(previous[0]).wrapping_sub(green));
        put(pixel[2].wrapping_sub(previous[2]).wrapping_sub(green));
        previous.copy_from_slice(pixel);
    }
    // O formato também permite uma cauda de um ou dois bytes sem previsão.
    for &byte in tail {
        put(byte);
    }
    if count != 0 {
        packed.push(bits as u8);
    }
    packed
}

// k bits 1, um bit 0 e k bits de dados (sinal, módulo sem o bit alto).
// Zero ocupa um só bit. O único módulo de oito bits, -128, usa oito uns.
fn encode(delta: u8) -> (u32, u32) {
    let magnitude = (delta as i8).unsigned_abs();
    if magnitude == 128 {
        return (255, 8);
    }
    let k = u8::BITS - magnitude.leading_zeros();
    let prefix = (1u32 << k) - 1;
    let sign = u32::from(delta >> 7);
    let low = u32::from(magnitude) & (prefix >> 1);
    (prefix | (((low << 1) | sign) << (k + 1)), 2 * k + 1)
}
