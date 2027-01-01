//! Leitura de SLK1 em memória fornecida pelo chamador, sem alocação.
//! A soma FNV-1a detecta danos acidentais, sem autenticar a origem.
#![forbid(unsafe_code)]

struct Bits<'a> {
    bytes: &'a [u8],
    bits: u32,
    count: u32,
}

// Sete bits identificam integralmente as diferenças de -7 a +7,
// incluindo as mais frequentes (0, -1 e +1). As demais usam o mesmo
// cálculo em tempo de execução, com todos os bits de antecipação.
const fn symbol(bits: u32) -> (u8, u8) {
    let k = (bits as u8).trailing_ones();
    if k == 8 {
        return (128, 8);
    }
    if k == 0 {
        return (0, 1);
    }
    let high = 1 << (k - 1);
    let payload = bits >> (k + 1);
    let magnitude = (high | ((payload >> 1) & (high - 1))) as u8;
    let value = if payload & 1 == 0 {
        magnitude
    } else {
        magnitude.wrapping_neg()
    };
    (value, (2 * k + 1) as u8)
}

const SHORT: [(u8, u8); 128] = {
    let mut table = [(0, 0); 128];
    let mut i = 0;
    while i < 128 {
        table[i] = symbol(i as u32);
        i += 1;
    }
    table
};

impl Bits<'_> {
    #[inline]
    fn next(&mut self) -> Option<u8> {
        // Um código ocupa de 1 a 15 bits. Mesmo com antecipação de dois
        // bytes inteiros, o acumulador nunca contém mais de 30 bits.
        if self.count < 15 {
            if let Some((pair, rest)) = self.bytes.split_first_chunk::<2>() {
                self.bits |= u32::from(u16::from_le_bytes(*pair)) << self.count;
                self.bytes = rest;
                self.count += 16;
            } else if let Some((&byte, rest)) = self.bytes.split_first() {
                self.bits |= u32::from(byte) << self.count;
                self.bytes = rest;
                self.count += 8;
            }
        }
        let (value, len) = if self.bits & 15 == 15 {
            symbol(self.bits)
        } else {
            SHORT[(self.bits & 127) as usize]
        };
        let len = u32::from(len);
        if len > self.count {
            return None;
        }
        self.bits >>= len;
        self.count -= len;
        Some(value)
    }
}

fn decode(src: &[u8], out: &mut [u8]) -> Option<()> {
    let (header, bytes) = src.split_first_chunk::<12>()?;
    let len = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
    if &header[..4] != b"SLK1" || len != out.len() || bytes.len() < len.div_ceil(8) {
        return None;
    }
    let mut input = Bits {
        bytes,
        bits: 0,
        count: 0,
    };
    let mut previous = [0u8; 3];
    let (pixels, tail) = out.as_chunks_mut::<3>();
    for pixel in pixels {
        let green = input.next()?;
        let red = green.wrapping_add(input.next()?);
        let blue = green.wrapping_add(input.next()?);
        previous[0] = previous[0].wrapping_add(red);
        previous[1] = previous[1].wrapping_add(green);
        previous[2] = previous[2].wrapping_add(blue);
        pixel.copy_from_slice(&previous);
    }
    for byte in tail {
        *byte = input.next()?;
    }
    // O último byte só admite bits de preenchimento nulos.
    if !input.bytes.is_empty() || input.count >= 8 || input.bits != 0 {
        return None;
    }
    let checksum = out.iter().fold(0x811c_9dc5u32, |acc, &byte| {
        (acc ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    (checksum.to_le_bytes() == header[8..12]).then_some(())
}

/// Restaura os bytes RGB originais. O destino deve ter o tamanho exato.
/// Em caso de erro, descarte o conteúdo parcial de `out`.
pub fn unpack(src: &[u8], out: &mut [u8]) -> bool {
    decode(src, out).is_some()
}

#[cfg(test)]
#[path = "../tools/lake_pack.rs"]
mod lake_pack;

#[cfg(test)]
mod tests {
    use super::{lake_pack::pack, unpack};

    #[test]
    fn imagem_original_byte_a_byte() {
        let original: &[u8] = include_bytes!("../assets/lake.rgb");
        let packed = pack(original);
        assert!(packed.len() + 2_621_440 <= original.len());
        let mut restored = vec![0xcc; original.len()];
        assert!(unpack(&packed, &mut restored));
        assert!(original == restored);
    }

    #[test]
    fn todos_os_residuos_e_caudas() {
        // Varia um canal de cada vez, voltando ao preto a cada pixel.
        let mut original = Vec::new();
        for v in 0..=255 {
            original.extend_from_slice(&[v, 0, 0, 0, 0, 0, 0, v, 0, 0, 0, 0, 0, 0, v, 0, 0, 0]);
        }
        original.extend_from_slice(&[1, 128]);
        for n in (0..=128).chain(original.len() - 128..=original.len()) {
            let packed = pack(&original[..n]);
            let mut restored = vec![0x5a; n];
            assert!(unpack(&packed, &mut restored));
            assert_eq!(restored, &original[..n]);
        }
    }

    #[test]
    fn recusa_truncamento_cabecalho_dados_e_tamanho_incorretos() {
        let original = [7, 42, 255, 0, 127, 0, 128, 0, 3, 0, 0, 255, 1, 254];
        let mut packed = pack(&original);
        let mut out = [0; 14];
        for n in 0..packed.len() {
            assert!(!unpack(&packed[..n], &mut out));
        }
        for i in 0..packed.len() {
            packed[i] ^= 1;
            assert!(!unpack(&packed, &mut out));
            packed[i] ^= 1;
        }
        assert!(!unpack(&packed, &mut [0; 13]));
        assert!(!unpack(&packed, &mut [0; 15]));
        packed.push(0);
        assert!(!unpack(&packed, &mut out));
    }

    #[test]
    fn recusa_preenchimento_nao_nulo() {
        let mut packed = pack(&[0; 3]);
        assert!(unpack(&packed, &mut [0; 3]));
        *packed.last_mut().unwrap() |= 0x80;
        assert!(!unpack(&packed, &mut [0; 3]));
    }
}
