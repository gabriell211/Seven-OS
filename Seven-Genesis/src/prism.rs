//! Abertura do instalador. Seis peças do próprio SVG convergem para o cubo.
//! O quadro final é estático, sem halo ou placa de fundo. O anel à parte
//! representa o avanço medido pelo instalador, nunca o tempo da animação.
#![forbid(unsafe_code)]
use crate::canvas::{mix, Canvas};

#[cfg(test)]
const ATLAS: &[u8] = include_bytes!("../assets/prisma.bin");
#[cfg(test)]
fn logo() -> &'static [u8] {
    ATLAS
}
#[cfg(not(test))]
use crate::atlas::logo;

const COLORS: [u32; 6] = [0x30f5ff, 0x447bff, 0xae45ff, 0xff47ad, 0xffac35, 0x37ffb6];
const AXES: [(i32, i32); 6] = [
    (0, -1024),
    (887, -512),
    (887, 512),
    (0, 1024),
    (-887, 512),
    (-887, -512),
];

// Canais pré-multiplicados para evitar bordas escuras no redimensionamento.
fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let pair = |x: u32, y: u32| {
        const MASK: u32 = 0x00ff00ff;
        (((x & MASK) * (256 - t) + (y & MASK) * t + 0x00800080) >> 8) & MASK
    };
    pair(a, b) | (pair(a >> 8, b >> 8) << 8)
}

struct Piece {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pixels: &'static [[u8; 4]],
}
impl Piece {
    fn read(i: usize) -> Self {
        let d = &logo()[i * 12..][..12];
        let word = |n: usize| i16::from_le_bytes([d[n], d[n + 1]]) as i32;
        let (x, y, w, h) = (word(0), word(2), word(4), word(6));
        let base = u32::from_le_bytes([d[8], d[9], d[10], d[11]]) as usize;
        let pixels = logo()[base..base + (4 * w * h) as usize].as_chunks::<4>().0;
        Self { x, y, w, h, pixels }
    }
    fn paint(
        &self,
        c: &mut Canvas,
        center: (i32, i32),
        size: i32,
        source: i32,
        alpha: u32,
        shine: i32,
    ) {
        // Mapeia centros de pixels em ponto fixo. Há uma borda de amostras
        // transparentes em cada ladrilho, incluindo o núcleo da animação.
        let step = ((source << 14) + size / 2) / size;
        let start = |n: i32| (n * size / source).max(0);
        let end = |n: i32| ((n * size + source - 1) / source).min(size);
        let (left, right) = (start(self.x), end(self.x + self.w));
        let (top, bottom) = (start(self.y), end(self.y + self.h));
        let pos = |out: i32, origin: i32| ((out * step + step / 2) >> 6) - 128 - origin * 256;
        let pixel = |i: usize| u32::from_le_bytes(self.pixels[i]);
        for y in top..bottom {
            let v = pos(y, self.y);
            if !(0..256 * (self.h - 1)).contains(&v) {
                continue;
            }
            let ty = (v & 255) as u32;
            let row = ((v >> 8) * self.w) as usize;
            for x in left..right {
                let u = pos(x, self.x);
                if !(0..256 * (self.w - 1)).contains(&u) {
                    continue;
                }
                let i = row + (u >> 8) as usize;
                let px = if size == source {
                    pixel(i)
                } else {
                    let j = i + self.w as usize;
                    let (a, b, d, e) = (pixel(i), pixel(i + 1), pixel(j), pixel(j + 1));
                    if a | b | d | e == 0 {
                        continue;
                    }
                    let tx = (u & 255) as u32;
                    lerp(lerp(a, b, tx), lerp(d, e, tx), ty)
                };
                let a = px >> 24;
                if a == 0 {
                    continue;
                }
                let mut color = if a == 255 {
                    px & 0xffffff
                } else {
                    let restore = |shift: u32| (((px >> shift) & 255) * 255 + a / 2) / a;
                    (restore(16) << 16) | (restore(8) << 8) | restore(0)
                };
                if shine >= 0 {
                    let delta = (shine - (x * 2 + y)).abs();
                    if delta < size / 4 {
                        color = mix(color, 0xffffff, (120 - delta * 480 / size) as u32);
                    }
                }
                c.dot(
                    center.0 + x - size / 2,
                    center.1 + y - size / 2,
                    color,
                    ((a + (a >> 7)) * alpha) >> 8,
                );
            }
        }
    }
}

// Interpolação cúbica com velocidade nula nas duas extremidades.
fn ease(frame: i32, duration: i32) -> i32 {
    let t = frame.clamp(0, duration) * 1024 / duration;
    (t * t * (3072 - 2 * t)) >> 20
}

// Curva de aproximação parametrizada pela distância restante.
fn travel(arm: usize, t: i32, size: i32) -> (i32, i32) {
    let (ax, ay) = AXES[arm];
    let bend = t * (1024 - t) / 1024;
    let dx = ax * t / 1024;
    let dy = ay * t / 1024;
    let trunk = if ax == 0 { 260 } else { 700 };
    let curl = if arm.is_multiple_of(2) { 1 } else { -1 };
    let x = dx * trunk / 1024 - curl * ay * bend / 3250;
    let y = dy * 260 / 1024 + curl * ax * bend / 3150;
    (x * size / 1024, y * size / 1024)
}

// Uma linha ou coluna por passo. Interpolar a seção do feixe em
// subpixels evita lacunas na curva e cintilação durante o movimento.
fn trail(c: &mut Canvas, origin: (i32, i32), arm: usize, size: i32, alpha: u32) {
    let (ax, ay) = AXES[arm];
    let color = COLORS[arm];
    let length = if ax == 0 { size / 3 } else { size * 3 / 5 };
    let twist = if arm.is_multiple_of(2) { 1 } else { -1 };
    let (cx, cy) = origin;
    for k in 0..length {
        let t = k * 256 / length;
        let level = (256 - t) * alpha as i32 / 256;
        let bow = t * (256 - t) * length / 8192;
        let axis = if ax == 0 {
            twist * bow * 2 / 3
        } else {
            ay.signum() * (k * 4 + twist * bow * (128 - t) / 72)
        };
        let center = axis + bow / 7;
        let width = (size * (256 + t) / 400).max(24);
        let core = (center - width) / 16;
        for j in core - 1..=core + width / 8 + 2 {
            let d = (j * 16 - center).abs();
            let thread = (j * 16 - axis + bow / 4).abs();
            let envelope = (256 - d * 256 / width).max(0);
            let glow = envelope * envelope * level / 131072;
            let line = ((45 - d).max(0) * level / 46).max((24 - thread).max(0) * level / 48);
            let a = (glow + line).min(256);
            if a > 0 {
                let (x, y) = if ax == 0 {
                    (cx + j, cy + ay.signum() * k)
                } else {
                    (cx + ax.signum() * k, cy + j)
                };
                c.dot(x, y, mix(color, 0xffffff, (line / 2) as u32), a as u32);
            }
        }
    }
}

pub(super) fn brand(c: &mut Canvas, cx: i32, cy: i32, size: i32, frame: u32) {
    if !(16..=1024).contains(&size) {
        return;
    }
    let frame = frame.min(1000) as i32;
    if size <= 80 && frame >= 900 {
        Piece::read(7).paint(c, (cx, cy), size, 64, 256, -1);
        return;
    }
    let shine = if (680..900).contains(&frame) {
        (frame - 680) * 3 * size / 220
    } else {
        -1
    };
    let seed = ease(frame, 155);
    if frame < 230 {
        let light = (1024 - ease(frame, 230)) as u32;
        let h = size / 3;
        for i in 0..h {
            let a = light * (h - i) as u32 / h as u32;
            c.dot(cx, cy - i, 0xe5faff, a / 5);
            c.dot(cx + 1, cy - i, 0x72cfff, a / 12);
            c.dot(cx - 1, cy - i, 0x72cfff, a / 12);
        }
    }
    Piece::read(6).paint(
        c,
        (cx, cy),
        size * (870 + seed * 154 / 1024) / 1024,
        336,
        256,
        shine,
    );
    for (arm, &(ax, ay)) in AXES.iter().enumerate() {
        let age = frame - 98 - [0, 26, 52, 13, 39, 65][arm];
        if age <= 0 {
            continue;
        }
        let alpha = (ease(age, 156) / 4) as u32;
        let t = 1024 - ease(age, 516);
        let scale = size * (1024 - t / 6) / 1024;
        let (x, y) = travel(arm, t, size);
        if t > 0 {
            let origin = (
                cx + x + ax * scale * 455 / 1_048_576,
                cy + y + ay * scale * 455 / 1_048_576,
            );
            trail(c, origin, arm, size, alpha * (ease(t, 335) as u32) / 1024);
        }
        Piece::read(arm).paint(c, (cx + x, cy + y), scale, 336, alpha, shine);
    }
}

// Arco horário a partir do meio-dia. Um giro corresponde a 4096 unidades.
// Aproximação de atan no primeiro octante, sem FPU no modo núcleo.
fn angle(x: i32, y: i32) -> i32 {
    let (a, b) = (x.abs(), y.abs());
    let ratio = a.min(b) * 1024 / a.max(b).max(1);
    let octant = (ratio * (512 + ((178 * (1024 - ratio)) >> 10)) + 512) >> 10;
    let q = if a > b { 1024 - octant } else { octant };
    let right = if y > 0 { 2048 - q } else { q };
    if x < 0 {
        4096 - right
    } else {
        right
    }
}

fn spectrum(t: i32) -> u32 {
    const STOPS: [u32; 9] = [
        0x23ffec, 0x17baff, 0x4258ff, 0xb546ff, 0xff47d6, 0xff735e, 0xffbf33, 0x51ffc3, 0x23ffec,
    ];
    let i = (t / 512) as usize;
    mix(STOPS[i], STOPS[i + 1], ((t % 512) >> 1) as u32)
}

pub(super) fn progress(c: &mut Canvas, cx: i32, cy: i32, radius: i32, percent: u32) {
    if !(16..=1024).contains(&radius) {
        return;
    }
    let end = (percent.min(100) as i32 * 4096 + 50) / 100;
    let r = radius * 16;
    let half = (r / 74).clamp(17, 52);
    let band = (half * 7 + 15) / 16;
    let inner = (radius - band).max(0);
    let outer = radius + band;
    // Varre só a coroa do círculo. A contribuição luminosa termina antes
    // de alcançar as pontas da marca ou as legendas do instalador.
    for y in -outer..=outer {
        let x0 = (inner * inner - y * y).max(0).isqrt();
        let x1 = (outer * outer - y * y).isqrt();
        for x in (-x1..=-x0).chain(x0.max(1)..=x1) {
            let d = ((x * x + y * y) * 256).isqrt() - r;
            let a = d.abs();
            let t = angle(x, y);
            let tip = (t - end).abs() * radius / 41;
            if a < half {
                c.dot(cx + x, cy + y, 0x304f90, ((half - a) * 16).min(200) as u32);
            }
            let gap = tip.min((4096 - t) * radius / 41);
            if end == 0 || (t > end && gap >= half * 7) {
                continue;
            }
            let color = spectrum(t.min(4095));
            let dist = if t > end {
                (a * a + gap * gap).isqrt()
            } else {
                a
            };
            let glow = (256 - dist * 256 / (half * 7)).max(0);
            c.dot(cx + x, cy + y, color, (glow * glow * glow / 90_000) as u32);
            let edge = ((half + 8 - dist) * 16).clamp(0, 256);
            if edge > 0 {
                let core = (166 - dist * 190 / half).max(0) as u32;
                c.dot(cx + x, cy + y, mix(color, 0xffffff, core), edge as u32);
            }
            if end < 4096 && tip < half * 5 {
                let point = (a * a + tip * tip).isqrt();
                let flash = (320 - point * 120 / half).clamp(0, 256) as u32;
                c.dot(cx + x, cy + y, 0xffffff, flash);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tres_quartos_e_extremos() {
        let mut buf = [0; 81 * 81];
        for (percent, lit) in [(0, 0), (25, 1), (50, 2), (75, 3), (100, 4), (101, 4)] {
            buf.fill(0);
            let mut c = Canvas::new(&mut buf, 81, 81, 81);
            progress(&mut c, 40, 40, 32, percent);
            for (index, (x, y)) in [(63, 17), (63, 63), (17, 63), (17, 17)]
                .into_iter()
                .enumerate()
            {
                let px = buf[81 * y + x];
                assert_eq!(px.to_le_bytes().iter().any(|&n| n > 128), index < lit);
            }
            assert_eq!(buf[81 * 40 + 40], 0);
        }
    }
    #[test]
    fn sem_halo_e_sem_residuos_de_movimento() {
        for size in [64, 240, 316, 336] {
            let mut frame = alloc::vec![0x102434;400*400];
            let mut c = Canvas::new(&mut frame, 400, 400, 400);
            for age in [0, 48, 139, 237, 440, 562, 617, 671, 773, 842, 990] {
                brand(&mut c, 2, 4, size, age);
            }
            frame.fill(0x102434);
            let mut c = Canvas::new(&mut frame, 400, 400, 400);
            brand(&mut c, 200, 200, size, 1000);
            assert_ne!(frame[200 * 400 + 200], 0x102434);
            for (i, pixel) in frame.iter().enumerate() {
                let x = i as i32 % 400 - 200;
                let y = i as i32 / 400 - 200;
                if x * x + y * y > (size / 2).pow(2) {
                    assert_eq!(*pixel, 0x102434);
                }
            }
        }
    }
}
