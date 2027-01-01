//! Composição XRGB. Todas as operações recortam a saída contra a tela, inclusive
//! letras com deslocamento negativo, sombras e o último pixel de uma linha.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn hit(self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    pub fn inset(self, n: i32) -> Self {
        rect(self.x + n, self.y + n, self.w - 2 * n, self.h - 2 * n)
    }
    pub fn offset(self, x: i32, y: i32) -> Self {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
    pub fn cx(self) -> i32 {
        self.x + self.w / 2
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
}
#[derive(Clone, Copy)]
pub enum Font {
    Small,
    Bold,
    Body,
    Title,
    Big,
    Mono,
    Hour,
}
use Font::*;
#[cfg(test)]
const GLYPHS: &[u8] = include_bytes!("../assets/letras.bin");
#[cfg(test)]
fn letters() -> &'static [u8] {
    GLYPHS
}
#[cfg(not(test))]
use crate::atlas::letters;

#[cfg(test)]
const CLOCK: &[u8] = include_bytes!("../assets/hora.bin");
#[cfg(test)]
fn clock() -> &'static [u8] {
    CLOCK
}
#[cfg(not(test))]
use crate::atlas::clock;

const INDEX: usize = 224 * 6 * 9;

impl Font {
    fn glyph(self, ch: char) -> &'static [u8] {
        let n = ch as usize;
        if matches!(self, Hour) {
            let i = (n.clamp(48, 58) - 48) * 9;
            return &clock()[i..i + 9];
        }
        let i = if (32..256).contains(&n) { n } else { 63 };
        let k = (self as usize * 224 + i - 32) * 9;
        &letters()[k..k + 9]
    }
    pub fn width(self, s: &str) -> i32 {
        s.chars().map(|ch| self.glyph(ch)[8] as i32).sum()
    }
    fn height(self) -> i32 {
        match self {
            Small | Bold => 17,
            Body | Mono => 20,
            Title => 24,
            Big => 36,
            Hour => 82,
        }
    }
}

pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    pitch: usize,
    width: i32,
    height: i32,
}
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let inv = 256 - t;
    let pair = |mask| (((a & mask) * inv + (b & mask) * t) >> 8) & mask;
    pair(0xff00ff) | pair(0xff00)
}
impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], pitch: usize, w: usize, h: usize) -> Self {
        assert!(w <= pitch && pitch != 0 && h <= pixels.len() / pitch);
        Self {
            pixels,
            pitch,
            width: w as i32,
            height: h as i32,
        }
    }
    pub fn dot(&mut self, x: i32, y: i32, color: u32, alpha: u32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || alpha == 0 {
            return;
        }
        let pixel = &mut self.pixels[y as usize * self.pitch + x as usize];
        *pixel = mix(*pixel, color, alpha)
    }
    pub fn flat(&mut self, r: Rect, radius: i32, color: u32) {
        self.glass(r, radius, color, 256)
    }
    pub fn glass(&mut self, r: Rect, radius: i32, color: u32, alpha: u32) {
        self.gradient(r, radius, color, color, alpha)
    }
    pub fn gradient(&mut self, r: Rect, radius: i32, top: u32, bottom: u32, alpha: u32) {
        let radius = radius.min(r.w / 2).min(r.h / 2).max(0);
        for y in r.y.max(0)..r.bottom().min(self.height) {
            let row = y - r.y;
            let color = if top == bottom {
                top
            } else {
                mix(top, bottom, (row * 256 / r.h) as u32)
            };
            let edge = row.min(r.h - 1 - row);
            let mut inset = 0;
            if edge < radius {
                let dy = (radius - edge) * 16 - 8;
                let dx = (256 * radius * radius - dy * dy).isqrt();
                let gap = radius * 16 - dx;
                inset = gap / 16;
                let opacity = alpha * (16 - gap % 16) as u32 / 16;
                self.dot(r.x + inset, y, color, opacity);
                self.dot(r.right() - inset - 1, y, color, opacity);
                inset += 1;
            }
            let l = (r.x + inset).max(0);
            let h = (r.right() - inset).min(self.width);
            if h <= l {
                continue;
            }
            let offset = y as usize * self.pitch;
            let span = &mut self.pixels[offset + l as usize..offset + h as usize];
            if alpha == 256 {
                span.fill(color)
            } else {
                for pixel in span {
                    *pixel = mix(*pixel, color, alpha);
                }
            }
        }
    }
    pub fn shadow(&mut self, r: Rect, radius: i32) {
        // Distância ao retângulo arredondado. Pular o interior coberto pela
        // janela mantém o trabalho proporcional ao perímetro.
        let s = r.offset(0, 5);
        let radius = radius.min(s.w / 2).min(s.h / 2).max(0);
        let inner = s.inset(radius);
        let edge = s.inset(-18);
        for y in edge.y.max(0)..edge.bottom().min(self.height) {
            let dy = (inner.y - y).max(y - inner.bottom() + 1).max(0);
            let soft = |c: &mut Self, left: i32, right: i32| {
                for x in left.max(0)..right.min(c.width) {
                    let dx = (inner.x - x).max(x - inner.right() + 1).max(0);
                    let d = (dx * dx + dy * dy).isqrt() - radius;
                    let a = (18 - d).clamp(0, 23);
                    c.dot(x, y, 0x020820, (a * a * 37 / 160) as u32);
                }
            };
            if dy < (radius - 5).max(0) {
                soft(self, edge.x, inner.x);
                soft(self, inner.right(), edge.right());
            } else {
                soft(self, edge.x, edge.right());
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, font: Font, color: u32, s: &str) {
        let mut pos = x;
        let (glyphs, start) = if matches!(font, Hour) {
            (clock(), 11 * 9)
        } else {
            (letters(), INDEX)
        };
        for ch in s.chars() {
            let g = font.glyph(ch);
            let ax = pos + g[4] as i8 as i32;
            let ay = y + g[5] as i8 as i32;
            let mut i = start + u32::from_le_bytes(g[..4].try_into().unwrap()) as usize;
            for j in 0..g[7] as i32 {
                for k in 0..g[6] as i32 {
                    let a = u32::from(glyphs[i]);
                    self.dot(ax + k, ay + j, color, a + (a >> 7));
                    i += 1;
                }
            }
            pos += g[8] as i32;
            if pos >= self.width {
                break;
            }
        }
    }
    pub fn center(&mut self, r: Rect, f: Font, c: u32, s: &str) {
        self.text(
            r.cx() - f.width(s) / 2,
            r.y + (r.h - f.height()) / 2,
            f,
            c,
            s,
        )
    }
    // Traço de extremidades redondas. Coordenadas da interface em pixels.
    pub fn line(&mut self, (x, y): (i32, i32), (u, v): (i32, i32), weight: i32, color: u32) {
        let (dx, dy) = (u - x, v - y);
        let len = (dx * dx + dy * dy).max(1);
        let cap = weight / 2 + 1;
        for b in y.min(v) - cap..=y.max(v) + cap {
            for a in x.min(u) - cap..=x.max(u) + cap {
                let t = ((a - x) * dx + (b - y) * dy).clamp(0, len);
                let i = 16 * (a - x) - 16 * dx * t / len;
                let j = 16 * (b - y) - 16 * dy * t / len;
                let alpha = (8 * weight + 8 - (i * i + j * j).isqrt()).clamp(0, 16);
                self.dot(a, b, color, alpha as u32 * 16);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorte_e_todos_os_glifos() {
        let mut buf = [0x987654; 17 * 21];
        let mut c = Canvas::new(&mut buf, 17, 11, 20);
        for f in [Small, Bold, Body, Title, Big, Mono] {
            for ch in (32..=255).map(char::from) {
                c.text(-5, -2, f, 0xffffff, ch.encode_utf8(&mut [0; 4]))
            }
            assert!(f.width("çÃ") > 0);
        }
        c.gradient(rect(-20, -7, 44, 43), 11, 0xff00ff, 0xffffff, 159);
        c.shadow(rect(7, 9, 20, 6), 2);
        c.line((-12, 2), (13, 43), 3, 0x44ddcc);
        for row in buf.chunks(17) {
            assert!(row[11..].iter().all(|p| *p == 0x987654));
        }
        assert_eq!(buf[17 * 20..], [0x987654; 17]);
    }
}
