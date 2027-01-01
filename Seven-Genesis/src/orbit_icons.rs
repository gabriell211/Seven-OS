//! Ícones RGBA do Seven Orbit em tamanhos nativos, sem alocação no kernel.
#![forbid(unsafe_code)]
use crate::canvas::Canvas;

// Mesma ordem dos arquivos na tabela de tools/orbit_icons.c.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OrbitIcon {
    Orbit,
    Youtube,
    Github,
    Drive,
    Gmail,
    Figma,
    Docs,
    Music,
}

#[cfg(test)]
static ATLAS: &[u8] = include_bytes!("../assets/orbit.bin");
#[cfg(test)]
fn orbit() -> &'static [u8] {
    ATLAS
}
#[cfg(not(test))]
use crate::atlas::orbit;

pub(super) struct Tile {
    pub x: i32,
    pub y: i32,
    pub pitch: usize,
    pub rgba: &'static [u8],
}

// Cada registro guarda identificador, tamanho do quadrado, origem e dimensões
// do retângulo visível. Não há pixels nem alinhamento entre os registros.
pub(super) fn tile(icon: OrbitIcon, size: i32) -> Option<Tile> {
    let mut data = orbit().strip_prefix(b"SGO1")?;
    while let Some((&[id, side, x, y, w, h], rest)) = data.split_first_chunk::<6>() {
        let pitch = 4 * usize::from(w);
        let (rgba, tail) = rest.split_at_checked(pitch * usize::from(h))?;
        if id == icon as u8 && i32::from(side) == size && pitch > 0 {
            return Some(Tile {
                x: i32::from(x),
                y: i32::from(y),
                pitch,
                rgba,
            });
        }
        data = tail;
    }
    None
}

/// Canto superior esquerdo do quadrado em (x, y).
/// Todos os ícones têm 16, 20, 24, 32 e 48 px. Orbit também tem 96 e 140 px.
pub fn paint(c: &mut Canvas<'_>, icon: OrbitIcon, x: i32, y: i32, size: i32) {
    paint_faded(c, icon, x, y, size, 256);
}

pub(super) fn paint_faded(
    c: &mut Canvas<'_>,
    icon: OrbitIcon,
    x: i32,
    y: i32,
    size: i32,
    weight: u32,
) {
    let Some(t) = tile(icon, size) else { return };
    for (row, line) in t.rgba.chunks_exact(t.pitch).enumerate() {
        let py = y.saturating_add(t.y + row as i32);
        for (col, p) in line.as_chunks::<4>().0.iter().enumerate() {
            let alpha = u32::from(p[3]);
            if alpha != 0 {
                let rgb = u32::from_be_bytes([0, p[0], p[1], p[2]]);
                c.dot(
                    x.saturating_add(t.x + col as i32),
                    py,
                    rgb,
                    (alpha + (alpha >> 7)) * weight / 256,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{paint, tile, Canvas, OrbitIcon::*, ATLAS};

    #[test]
    fn confere_tamanhos_e_margens_do_orbit() {
        assert!(ATLAS.len() <= 220 * 1024);
        let mut bytes = 4;
        for icon in [Orbit, Youtube, Github, Drive, Gmail, Figma, Docs, Music] {
            for size in [16, 20, 24, 32, 48, 96, 140] {
                if size >= 96 && icon != Orbit {
                    assert!(tile(icon, size).is_none());
                    continue;
                }
                let t = tile(icon, size).unwrap();
                bytes += 6 + t.rgba.len();
                let w = (t.pitch / 4) as i32;
                let h = (t.rgba.len() / t.pitch) as i32;
                assert!(t.x + w <= size && t.y + h <= size);
                assert!(t.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
                if icon == Orbit {
                    let center =
                        (size / 2 - t.y) as usize * t.pitch + (size / 2 - t.x) as usize * 4;
                    assert_eq!(t.rgba[center + 3], 0);
                    assert!(w * 10 >= 9 * size && h * 10 >= 9 * size);
                    // Um reflexo rosa e uma dobra violeta em cada escala.
                    assert!(t
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] > 225 && p[2] > 125 && p[1] < 135));
                    assert!(t
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] < 145 && p[1] < 60 && p[2] > 185));
                }
            }
        }
        assert_eq!(bytes, ATLAS.len());
    }

    #[test]
    fn recorta_e_preserva_a_margem_transparente() {
        const BASE: u32 = 0x123456;
        let mut pixels = [BASE; 17 * 16];
        let mut c = Canvas::new(&mut pixels, 17, 16, 16);
        paint(&mut c, Orbit, i32::MAX, i32::MIN, 140);
        paint(&mut c, Orbit, 0, 0, 0);
        paint(&mut c, Orbit, -3, 0, 16);
        assert_eq!(pixels[0], BASE);
        assert_eq!(pixels[8 * 17 + 5], BASE);
        assert!(pixels
            .as_chunks::<17>()
            .0
            .iter()
            .all(|row| row[13..].iter().all(|&v| v == BASE)));
        assert!(pixels.iter().filter(|&&v| v != BASE).count() > 60);
    }
}
