//! Prévia eSCL. Apenas PNG em cinza de 8 bits, sem entrelaçamento.
#![forbid(unsafe_code)]
use alloc::{vec, vec::Vec};
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}
fn word(s: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(s.get(..4)?.try_into().ok()?))
}
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    [a, b, c]
        .into_iter()
        .min_by_key(|v| p.abs_diff(*v as i32))
        .unwrap_or(0)
}
pub fn decode(data: &[u8]) -> Option<Image> {
    let mut raw = data.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let mut idat = Vec::new();
    let (mut w, mut h) = (0, 0);
    loop {
        let n = word(raw)? as usize;
        let tag = raw.get(4..8)?;
        let payload = raw.get(8..8 + n)?;
        if crate::store::crc32(&raw[4..8 + n]) != word(&raw[8 + n..])? {
            return None;
        }
        raw = &raw[12 + n..];
        match tag {
            b"IHDR" if w == 0 && n == 13 && payload[8..] == [8, 0, 0, 0, 0] => {
                w = word(payload)? as usize;
                h = word(&payload[4..])? as usize;
                if !(1..=800).contains(&w) || !(1..=1100).contains(&h) {
                    return None;
                }
            }
            _ if w == 0 => return None,
            b"IDAT" => idat.extend_from_slice(payload),
            b"IEND" if n == 0 && raw.is_empty() => break,
            _ if tag[0].is_ascii_lowercase() => {}
            _ => return None,
        }
    }
    if idat.len() < 7
        || idat[0] & 15 != 8
        || idat[0] > 120
        || idat[1] & 32 != 0
        || u16::from_be_bytes([idat[0], idat[1]]) % 31 != 0
    {
        return None;
    }
    let mut pixels = vec![0; (w + 1) * h];
    let end = idat.len() - 4;
    crate::deflate::inflate(&idat[2..end], &mut pixels).ok()?;
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &pixels {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    if word(&idat[end..])? != (b << 16 | a) {
        return None;
    }
    for y in 0..h {
        let filter = pixels[y * (w + 1)];
        for x in 0..w {
            let i = y * w + x;
            let l = if x > 0 { pixels[i - 1] } else { 0 };
            let u = if y > 0 { pixels[i - w] } else { 0 };
            let d = if y > 0 && x > 0 { pixels[i - w - 1] } else { 0 };
            let diff = match filter {
                0 => 0,
                1 => l,
                2 => u,
                3 => ((l as u16 + u as u16) / 2) as u8,
                4 => paeth(l, u, d),
                _ => return None,
            };
            pixels[i] = pixels[i + y + 1].wrapping_add(diff);
        }
    }
    pixels.truncate(w * h);
    Some(Image { w, h, pixels })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valida_png() {
        let bytes: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2,
            8, 0, 0, 0, 0, 87, 221, 82, 248, 0, 0, 0, 14, 73, 68, 65, 84, 120, 156, 99, 100, 143,
            97, 56, 198, 0, 0, 3, 43, 1, 43, 81, 241, 36, 58, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
            96, 130,
        ];
        for end in 0..bytes.len() {
            assert!(decode(&bytes[..end]).is_none());
        }
        assert_eq!(decode(bytes).unwrap().pixels, [7, 99, 198, 0]);
        let mut corrupt = bytes.to_vec();
        corrupt[44] ^= 1;
        assert!(decode(&corrupt).is_none());
    }
}
