//! Disco em perspectiva. Cada coluna intercepta três lâminas de cantos
//! arredondados, com faces, reflexos e contornos calculados em ponto fixo.
#![forbid(unsafe_code)]
use crate::canvas::{mix, Canvas};

fn blend(a: u32, b: u32, k: i32) -> u32 {
    mix(a, b, k.clamp(0, 256) as u32)
}

// Altura em projeção 2:1 de um losango dilatado por um disco de raio r.
fn profile(x: i32, extent: i32, r: i32) -> i32 {
    let shoulder = extent - r;
    let t = r * 181 / 256;
    if x < t {
        (shoulder + (r * r - x * x).isqrt()) / 2
    } else if x > shoulder + t {
        let d = x - shoulder;
        (r * r - d * d).max(0).isqrt() / 2
    } else {
        (shoulder + t * 2 - x) / 2
    }
}

#[inline(never)]
fn lid(x: i32, y: i32) -> u32 {
    let u = x + 2 * y;
    let v = x - 2 * y;
    let a = u.abs().max(v.abs());
    let mut rgb = blend(0x2387d6, 0x202586, 128 + x / 5 + y / 4);
    // Pistas sob a cobertura de safira e contatos do controlador.
    let lateral = u.abs().min(v.abs());
    if lateral < 244 && a < 760 {
        let lane = (lateral + 28) % 56;
        if lane < 8 {
            rgb = blend(rgb, 0x51edff, 90);
        }
        if a > 285 && a < 395 && lane < 27 {
            rgb = blend(0x15a6e8, 0xbbfaff, (a - 285) * 2);
        }
    }
    if a <= 290 {
        rgb = blend(0x17386c, 0x221255, 128 + x / 2);
        if a > 270 {
            rgb = 0x65cfff;
        } else if a < 225 {
            rgb = blend(0x3effff, 0x2958ea, 138 + x / 2 + y);
            if a > 205 {
                rgb = 0x98faff
            }
        }
    }
    if (797..810).contains(&a) && lateral < 588 {
        rgb = blend(rgb, 0x86ffff, 119);
    }
    let light = x + y / 2;
    rgb = blend(rgb, 0x98eaff, 154 - (light + 445).abs() / 2);
    if light < -242 {
        rgb = blend(rgb, 0xd6faff, 72 + (light + 242) / 6);
    }
    blend(rgb, 0xb2caff, 72 - (light - 505).abs() / 2)
}

fn side(x: i32, d: i32, layer: usize) -> u32 {
    let a = x.abs();
    let (left, right) = [
        (0x374b7c, 0x111d48),
        (0x209ffc, 0x563ace),
        (0x45affd, 0x5b56e7),
    ][layer];
    let mut color = blend(left, right, 128 + x * 2);
    color = blend(color, 0x060e36, d / 2);
    color = blend(color, 0xafccff, 105 - ((x + 57).abs() * 2));
    color = blend(color, 0x93ccff, 66 - (a - 815).abs() / 3);
    if layer == 0 {
        if d > 167 {
            color = blend(color, 0x080e2c, 165)
        }
        if (296..625).contains(&a) && (69..142).contains(&d) {
            let opacity = ((d - 69).min(142 - d) * 17).min(256);
            if x > 0 {
                if (a - 296) % 56 < 29 {
                    color = blend(color, 0x070e29, opacity);
                }
            } else {
                color = blend(color, blend(0x090f2d, 0xa2bdfc, (d - 115) * 15), opacity);
            }
        }
        let glow = (x + 187).abs() + (d - 100).abs() * 2;
        color = blend(color, 0x15f8ff, 168 - glow);
        if glow < 33 {
            color = 0xcdffff;
        }
    } else {
        let light = if x < 0 { 0x64feff } else { 0xc98aff };
        color = blend(color, light, 153 - (d - 59).abs() * 4);
    }
    color
}

/// Largura total limitada a 224 px. O exterior fica transparente.
pub fn drive(c: &mut Canvas, cx: i32, cy: i32, size: i32) {
    if size < 1 {
        return;
    }
    let size = size.min(224);
    let half = size / 2;
    let px = 2048 / size;
    let limit = size * 43 / 100;
    for col in -half..half {
        let x = (col * 2 + 1) * 1024 / size;
        let a = x.abs();
        if a >= 946 + px / 2 {
            continue;
        }
        for (layer, (top, thick)) in [(155, 208), (-100, 86), (-362, 90)].into_iter().enumerate() {
            let extent = profile(a, 946, 174);
            let start = ((top - extent) * size / 2048 - 1).max(-limit);
            let end = ((top + extent + thick) * size / 2048 + 1).min(limit);
            for row in start..end {
                let y = (row * 2 + 1) * 1024 / size - top;
                let d = y - extent;
                let edge = (y + extent).min(thick - d).min(946 - a);
                let aa = (128 + edge * 256 / px).clamp(0, 256);
                let tint = blend(0x1addff, 0x9758ff, 128 + x / 5);
                let mut color = if d > 0 {
                    side(x, d, layer)
                } else if layer == 2 {
                    // Quatro amostras escalonadas evitam o serrilhado nas pistas.
                    let mut pair = [0; 4];
                    for (sample, (i, j)) in
                        pair.iter_mut().zip([(-3, -1), (1, -3), (-1, 3), (3, 1)])
                    {
                        *sample = lid(x + i * px / 8, y + j * px / 8);
                    }
                    let [a, b, c, d] = pair;
                    mix(mix(a, b, 128), mix(c, d, 128), 128)
                } else {
                    let dist = extent - y;
                    let dark = if layer == 0 { 0x111a42 } else { 0x1834a4 };
                    blend(dark, tint, 180 - dist / 2)
                };
                let rim = (extent - y.abs()).abs().min(946 - a);
                if layer == 2 {
                    color = blend(color, 0xb6eaff, 116 - rim * 2);
                }
                let reflection = blend(0x90feff, 0xc6aaff, 128 + x / 5);
                let line = blend(reflection, 0xffffff, 195 - (x + 240).abs() / 3);
                color = blend(color, line, 128 + (9 - rim) * 256 / px);
                color = blend(color, reflection, 128 + (6 - (thick - d)) * 256 / px);
                c.dot(
                    cx.saturating_add(col),
                    cy.saturating_add(row),
                    color,
                    aa as u32,
                );
            }
        }
    }
}

/// Unidade VirtIO para os cartões de destino. As quatro amostras são
/// ponderadas pelo alfa antes de recuperar o RGB das bordas translúcidas.
pub fn device(c: &mut Canvas, cx: i32, cy: i32, width: i32) {
    const PIXELS: &[u8; 192 * 96 * 4] = include_bytes!("../assets/drive.bin");
    let w = width.clamp(60, 192);
    let h = (w + 1) / 2;
    let axis = |i: i32, length: i32, source: i32| {
        let pos = (i * 2 + 1) * 128 * source / length - 128;
        let lo = pos >> 8;
        (
            lo as usize,
            (lo + 1).min(source - 1) as usize,
            (pos & 255) as u32,
        )
    };
    for y in 0..h {
        let (top, bottom, ty) = axis(y, h, 96);
        for x in 0..w {
            let (left, right, tx) = axis(x, w, 192);
            let mut alpha = 0;
            let mut rgb = [0u32; 3];
            for (row, col, weight) in [
                (top, left, (256 - tx) * (256 - ty)),
                (top, right, tx * (256 - ty)),
                (bottom, left, (256 - tx) * ty),
                (bottom, right, tx * ty),
            ] {
                let start = (row * 192 + col) * 4;
                let a = u32::from(PIXELS[start + 3]) * weight;
                alpha += a;
                for k in 0..3 {
                    rgb[k] += a * u32::from(PIXELS[start + k]);
                }
            }
            if alpha == 0 {
                continue;
            }
            let [r, g, b] = rgb.map(|v| (v + alpha / 2) / alpha);
            let a = (alpha + 32_768) >> 16;
            c.dot(
                cx.saturating_add(x - w / 2),
                cy.saturating_add(y - h / 2),
                (r << 16) | (g << 8) | b,
                a + (a >> 7),
            );
        }
    }
}
