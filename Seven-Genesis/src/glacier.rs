//! Vocabulário gráfico comum à mídia e ao primeiro acesso. Coordenadas em pixels.
#![forbid(unsafe_code)]
use super::*;
#[cfg(test)]
const TYPE: &[u8] = include_bytes!("../assets/titulos.bin");
#[cfg(test)]
fn headings() -> &'static [u8] {
    TYPE
}
#[cfg(not(test))]
use crate::atlas::headings;

const INK: u32 = 0x061938;
const GLYPHS: usize = 224 * 2 * 9;

fn glyph(ch: char, bold: bool) -> &'static [u8] {
    let n = ch as usize;
    let index = if (32..256).contains(&n) { n - 32 } else { 31 };
    let i = (index + if bold { 0 } else { 224 }) * 9;
    &headings()[i..i + 9]
}
fn measure(s: &str, size: i32, bold: bool) -> i32 {
    let denom = if bold { 46 } else { 26 };
    let advance: i32 = s.chars().map(|ch| glyph(ch, bold)[8] as i32).sum();
    (advance * size + denom / 2) / denom
}
pub(super) fn width(s: &str, size: i32) -> i32 {
    measure(s, size, true)
}
fn alpha(i: usize) -> u32 {
    let x = u32::from(headings()[GLYPHS + i / 2]);
    (if i & 1 == 0 { x >> 4 } else { x & 15 }) * 17
}
fn draw(c: &mut Canvas, x: i32, y: i32, s: &str, size: i32, color: u32, bold: bool) {
    let denom = if bold { 46 } else { 26 };
    let mut advance = 0;
    let scale = |n: i32| (n * size + denom / 2) / denom;
    for ch in s.chars() {
        let d = glyph(ch, bold);
        let start = u32::from_le_bytes(d[..4].try_into().unwrap()) as usize;
        let (sx, sy) = (
            x + scale(advance + d[4] as i8 as i32),
            y + scale(d[5] as i8 as i32),
        );
        advance += d[8] as i32;
        let (w, h) = (d[6] as i32, d[7] as i32);
        if w == 0 || h == 0 {
            continue;
        }
        let (dw, dh) = (scale(w).max(1), scale(h).max(1));
        let axis = |pos: i32, len: i32, out: i32| {
            let v = (((2 * pos + 1) * len * 128) / out - 128).clamp(0, (len - 1) * 256);
            (
                (v >> 8) as usize,
                ((v >> 8) + 1).min(len - 1) as usize,
                (v & 255) as u32,
            )
        };
        for row in 0..dh {
            let (a, b, fy) = axis(row, h, dh);
            for col in 0..dw {
                let (u, v, fx) = axis(col, w, dw);
                let pair = |line: usize| {
                    let m = start + line * w as usize;
                    alpha(m + u) * (256 - fx) + alpha(m + v) * fx
                };
                let value = (pair(a) * (256 - fy) + pair(b) * fy + 32768) >> 16;
                let value = if size > denom {
                    (((value as i32 - 128) * size) / denom + 128).clamp(0, 255) as u32
                } else {
                    value
                };
                c.dot(sx + col, sy + row, color, value + (value >> 7));
            }
        }
    }
}
pub(super) fn heading(c: &mut Canvas, x: i32, y: i32, s: &str, size: i32, color: u32) {
    draw(c, x, y, s, size, color, true)
}
pub(super) fn text(c: &mut Canvas, x: i32, y: i32, s: &str, size: i32, color: u32) {
    draw(c, x, y, s, size, color, false)
}
pub(super) fn center(c: &mut Canvas, r: Rect, s: &str, size: i32, color: u32, bold: bool) {
    let mut px = size;
    while px > 12 && measure(s, px, bold) > r.w {
        px -= 1;
    }
    draw(
        c,
        r.cx() - measure(s, px, bold) / 2,
        r.y + (r.h - px * 11 / 10) / 2,
        s,
        px,
        color,
        bold,
    )
}
pub(super) fn panel(c: &mut Canvas, r: Rect) {
    c.gradient(r, 24, 0xa7d4ff, 0xa4bffb, 206);
    c.gradient(r.inset(1), 23, 0x091a3e, 0x0d204c, 256);
    // Os reflexos se dissipam gradualmente antes do centro do painel.
    let reach = r.w / 3;
    for j in 2..r.h - 2 {
        let dy = (24 - j).max(j - r.h + 25).max(0);
        let inset = 24 - (22 * 22 - dy * dy).isqrt();
        let y = j * 256 / r.h;
        for i in inset..reach {
            let t = (reach - i) * 256 / reach;
            let strength = (t * t * (y + 20) / 65536) as u32;
            c.dot(r.x + i, r.y + j, 0x14b6f4, strength / 6);
            c.dot(r.right() - 1 - i, r.y + j, 0xa47cff, strength / 6);
        }
    }
}
/// O reflexo do lago fica mais suave na faixa das instruções.
pub(super) fn legibility(c: &mut Canvas, w: i32, h: i32) {
    let top = h * 631 / 1000;
    for y in top..h {
        let t = ((y - top) * 256 / (h - top)).min(256);
        let a = (128 - (t - 124).abs()).max(0);
        for x in -w / 3..=w / 3 {
            let k = 256 - (x * 768 / w).pow(2) / 256;
            c.dot(w / 2 + x, y, 0x030f2e, (a * k / 256).max(0) as u32);
        }
    }
}
pub(super) fn arrow(c: &mut Canvas, x: i32, y: i32, s: i32, ink: u32) {
    c.line((x - s * 9, y), (x + s * 10, y), 2, ink);
    lines(c, x, y, &[(s * 2, -8), (s * 10, 0), (s * 2, 8)], 2, ink);
}
pub(super) fn next(c: &mut Canvas, r: Rect, label: &str, hover: bool, enabled: bool) {
    let ink = if enabled { INK } else { 0xa8b2cc };
    if enabled {
        for b in (1..=14).rev() {
            c.glass(
                r.inset(-b),
                r.h / 2 + b,
                0x04ccff,
                ((16 - b) * if hover { 2 } else { 1 }) as u32,
            );
        }
        c.gradient(
            r,
            r.h / 2,
            if hover { 0xffffff } else { 0xc5fbff },
            if hover { 0xbaefff } else { 0xaff2ff },
            256,
        );
    } else {
        c.gradient(r, r.h / 2, 0x444d6d, 0x353f60, 256);
    }
    let mut size = if r.h >= 54 { 25 } else { 19 };
    while size > 13 && width(label, size) > r.w - 84 {
        size -= 1;
    }
    let group = width(label, size) + 37;
    heading(
        c,
        r.cx() - group / 2,
        r.y + (r.h - size * 11 / 10) / 2,
        label,
        size,
        ink,
    );
    arrow(c, r.cx() + group / 2 - 10, r.y + r.h / 2, 1, ink);
}
pub(super) fn header(c: &mut Canvas, w: i32, h: i32) {
    let small = h < 680 || w < 840;
    let (x, y, n, t) = if small {
        (38, 28, 46, 21)
    } else {
        (58, 51, 64, 27)
    };
    prism::brand(c, x, y, n, 1000);
    heading(c, x + n / 2 + 7, y - t * 11 / 20, "Seven OS", t, WHITE);
}
pub(super) fn power(c: &mut Canvas, x: i32, y: i32) {
    lines(
        c,
        x,
        y,
        &[
            (-6, -8),
            (-9, -5),
            (-10, -1),
            (-9, 4),
            (-6, 8),
            (-2, 10),
            (2, 10),
            (6, 8),
            (9, 4),
            (10, -1),
            (9, -5),
            (6, -8),
        ],
        2,
        WHITE,
    );
    c.line((x, y - 12), (x, y), 2, WHITE);
}
pub(super) fn access(c: &mut Canvas, x: i32, y: i32) {
    c.flat(rect(x - 3, y - 12, 6, 6), 3, WHITE);
    lines(c, x, y, &[(-10, -5), (0, -3), (10, -5)], 2, WHITE);
    c.line((x, y - 3), (x, y + 2), 4, WHITE);
    lines(c, x, y, &[(-5, 11), (0, 1), (5, 11)], 3, WHITE);
}
pub(super) fn globe(c: &mut Canvas, x: i32, y: i32) {
    for u in [-1, 1] {
        for v in [-1, 1] {
            lines(
                c,
                x,
                y,
                &[
                    (0, v * 11),
                    (u * 5, v * 10),
                    (u * 9, v * 7),
                    (u * 11, v * 2),
                    (u * 11, 0),
                ],
                1,
                WHITE,
            );
            lines(
                c,
                x,
                y,
                &[(0, v * 11), (u * 3, v * 8), (u * 5, v * 3), (u * 5, 0)],
                1,
                WHITE,
            );
        }
        c.line((x - 10, y + u * 4), (x + 10, y + u * 4), 1, WHITE);
    }
}
