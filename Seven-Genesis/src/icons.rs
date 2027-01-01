//! Ícones em tamanhos nativos. O kernel não inclui um interpretador SVG.
#![forbid(unsafe_code)]
use crate::canvas::Canvas;

// A ordem dos discriminantes corresponde à tabela de tools/icons.c.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Files,
    Terminal,
    Notes,
    Calc,
    Settings,
    Elf,
    Exe,
    Apk,
    Cursor,
    Brand,
    Light,
    Contrast,
    Keyboard,
    Clock,
    Disk,
    Launcher,
    Desktop,
    Development,
    Racing,
    Home,
    System,
    Network,
    Devices,
    Style,
    Spaces,
    Apps,
    Access,
    Security,
    Updates,
    Bluetooth,
    GearWhite,
    Transparency,
    DockPosition,
    Browser,
    Trash,
    TrashFull,
}

#[cfg(test)]
static ATLAS: &[u8; 710_904] = include_bytes!("../assets/icones.bin");
#[cfg(test)]
fn icons() -> &'static [u8] {
    ATLAS
}
#[cfg(not(test))]
use crate::atlas::icons;

const ENTRIES: usize = 85;
const INDEX_END: usize = 8 + 8 * ENTRIES;

fn tile(icon: Icon, width: i32) -> Option<&'static [u8]> {
    let entry = icons()[8..INDEX_END]
        .as_chunks::<8>()
        .0
        .iter()
        .find(|e| e[0] == icon as u8 && i32::from(e[1]) == width && width > 0)?;
    let offset = u32::from_le_bytes(entry[4..8].try_into().ok()?) as usize;
    let count = 4 * entry[1] as usize * entry[2] as usize;
    icons().get(offset..)?.get(..count)
}

/// Coordenadas relativas em uma capa de espaço de 252 por 112.
pub fn cover(icon: Icon) -> &'static [u8] {
    tile(icon, 252).unwrap_or(&[])
}

/// Miniatura para a prévia de Aparência. A média usa o peso de cada pixel
/// opaco para evitar halos escuros em ícones translúcidos.
pub fn preview(c: &mut Canvas<'_>, icon: Icon, x: i32, y: i32, size: i32) {
    let Some(data) = tile(icon, 38) else { return };
    if !(1..=38).contains(&size) {
        return;
    }
    for j in 0..size {
        let (y0, y1) = (38 * j / size, 38 * (j + 1) / size);
        for i in 0..size {
            let (x0, x1) = (38 * i / size, 38 * (i + 1) / size);
            let mut sum = [0u32; 3];
            let mut alpha = 0;
            for v in y0..y1 {
                for u in x0..x1 {
                    let start = ((38 * v + u) * 4) as usize;
                    let a = u32::from(data[start + 3]);
                    alpha += a;
                    for k in 0..3 {
                        sum[k] += a * u32::from(data[start + k]);
                    }
                }
            }
            if alpha != 0 {
                let [r, g, b] = sum.map(|s| (s + alpha / 2) / alpha);
                let n = ((x1 - x0) * (y1 - y0)) as u32;
                let opacity = (alpha + n / 2) / n;
                c.dot(
                    x + i,
                    y + j,
                    (r << 16) | (g << 8) | b,
                    opacity + (opacity >> 7),
                );
            }
        }
    }
}

/// Amplia a forma e a área de contraste junto ao ponto de clique.
pub fn large_pointer(c: &mut Canvas, x: i32, y: i32) {
    if let Some(data) = tile(Icon::Cursor, 18) {
        for (i, p) in data.as_chunks::<4>().0.iter().enumerate() {
            let a = u32::from(p[3]);
            let rgba = u32::from_be_bytes([0, p[0], p[1], p[2]]);
            c.glass(
                crate::canvas::rect(x + (i % 18) as i32 * 2, y + (i / 18) as i32 * 2, 2, 2),
                0,
                rgba,
                a + (a >> 7),
            );
        }
    }
}

/// Pinta em (x,y) na largura preparada pelo gerador, sem reamostrar as bordas.
pub fn paint(c: &mut Canvas<'_>, icon: Icon, x: i32, y: i32, width: i32) {
    let Some(data) = tile(icon, width) else {
        return;
    };
    for (row, line) in data.chunks_exact(4 * width as usize).enumerate() {
        let py = y.saturating_add(row as i32);
        for (col, p) in line.as_chunks::<4>().0.iter().enumerate() {
            let alpha = u32::from(p[3]);
            if alpha != 0 {
                let color = u32::from_be_bytes([0, p[0], p[1], p[2]]);
                // Conversão arredondada de 0..255 para 0..256.
                c.dot(
                    x.saturating_add(col as i32),
                    py,
                    color,
                    alpha + (alpha >> 7),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{paint, tile, Canvas, Icon::*, ATLAS, ENTRIES, INDEX_END};

    #[test]
    fn miniaturas_do_dock_com_alfa_e_recorte() {
        let mut screen = [0; 16 * 16];
        let mut c = Canvas::new(&mut screen, 16, 16, 16);
        for icon in [
            Launcher, Search, Files, Terminal, Notes, Calc, Settings, Desktop, Browser, Trash,
            TrashFull,
        ] {
            super::preview(&mut c, icon, -3, -2, 10);
            super::preview(&mut c, icon, 3, 3, 12);
        }
        super::preview(&mut c, Terminal, 0, 0, 0);
        super::preview(&mut c, Settings, 0, 0, 40);
        assert!(screen.as_chunks::<16>().0.iter().all(|row| row[15] == 0));
        assert!(screen.iter().filter(|&&v| v != 0).count() > 100);
    }
    #[test]
    fn confere_atlas_e_tamanhos_nativos() {
        assert_eq!(&ATLAS[..4], b"GSI1");
        assert_eq!(&ATLAS[4..8], &(ENTRIES as u32).to_le_bytes());
        let mut next = INDEX_END;
        for (icon, widths) in [
            (Search, &[20, 32, 38][..]),
            (Files, &[20, 32, 38]),
            (Terminal, &[20, 32, 38]),
            (Notes, &[20, 32, 38]),
            (Calc, &[20, 32, 38]),
            (Settings, &[20, 32, 38]),
            (Elf, &[24, 36, 72]),
            (Exe, &[24, 36, 72]),
            (Apk, &[24, 36, 72]),
            (Cursor, &[18]),
            (Brand, &[20, 24, 32, 96]),
            (Light, &[32]),
            (Contrast, &[32]),
            (Keyboard, &[32]),
            (Clock, &[32]),
            (Disk, &[32]),
            (Launcher, &[38]),
            (Desktop, &[38]),
            (Development, &[252]),
            (Racing, &[252]),
            (Home, &[28]),
            (System, &[28]),
            (Network, &[28]),
            (Devices, &[28]),
            (Style, &[28]),
            (Spaces, &[28]),
            (Apps, &[28]),
            (Access, &[28]),
            (Security, &[28]),
            (Updates, &[28]),
            (Bluetooth, &[28]),
            (GearWhite, &[28]),
            (Transparency, &[28]),
            (DockPosition, &[28]),
            (Browser, &[18, 20, 22, 24, 26, 28, 32, 38, 64, 80]),
            (Trash, &[18, 20, 22, 24, 26, 28, 32, 38, 64, 80]),
            (TrashFull, &[18, 20, 22, 24, 26, 28, 32, 38, 64, 80]),
        ] {
            for &width in widths {
                let h = if matches!(icon, Development | Racing) {
                    112
                } else if matches!(icon, Elf | Exe | Apk | Cursor) {
                    width * 7 / 6
                } else {
                    width
                };
                let data = tile(icon, width).unwrap();
                assert_eq!(data.len(), (width * h * 4) as usize);
                assert_eq!(data, &ATLAS[next..next + data.len()]);
                if !matches!(icon, Development | Racing) {
                    assert!(data.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
                    assert!(data.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
                    assert!(data
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| (1..255).contains(&p[3])));
                }
                assert!(data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[3] != 0 || p[..3] == [0; 3]));
                next += data.len();
            }
        }
        assert_eq!(next, ATLAS.len());
    }

    #[test]
    fn compoe_alpha_e_respeita_recorte_e_pitch() {
        const BASE: u32 = 0x123456;
        let mut screen = [BASE; 24 * 20];
        let mut c = Canvas::new(&mut screen, 24, 20, 20);
        paint(&mut c, Search, -1, 0, 20);
        paint(&mut c, Brand, i32::MAX, i32::MIN, 24);
        paint(&mut c, Files, 0, 0, 0);
        let source = tile(Search, 20).unwrap();
        for (row, line) in screen.as_chunks::<24>().0.iter().enumerate() {
            for (col, &pixel) in line.iter().enumerate() {
                if col >= 19 {
                    assert_eq!(pixel, BASE);
                    continue;
                }
                let start = 4 * (20 * row + col + 1);
                let p = &source[start..start + 4];
                let alpha = (u32::from(p[3]) * 256 + 127) / 255;
                let rgb = u32::from_be_bytes([0, p[0], p[1], p[2]]);
                assert_eq!(pixel, crate::canvas::mix(BASE, rgb, alpha));
            }
        }
    }
}
