//! Paisagens da mesa e suas miniaturas. Coordenadas em 4096 × 3072 unidades.
//! As cristas e os pontos de luz são calculados uma única vez por coluna.
#![forbid(unsafe_code)]

#[inline]
fn mix(a: u32, b: u32, t: i32) -> u32 {
    let f = t.clamp(0, 256) as u32;
    let channel = |mask| (((a & mask) * (256 - f) + (b & mask) * f) >> 8) & mask;
    channel(0xff00ff) | channel(0xff00)
}

#[inline]
fn seed(mut i: u32) -> u32 {
    i ^= i >> 16;
    i = i.wrapping_mul(0x7feb352d);
    i ^= i >> 15;
    i = i.wrapping_mul(0x846ca68b);
    i ^ (i >> 16)
}

// Ruído contínuo com 8 bits de parte fracionária.
fn noise(t: i32) -> i32 {
    let p = (t >> 8) as u32;
    let value = |k| (seed(k) >> 24) as i32 - 128;
    let a = value(p);
    a + (((value(p.wrapping_add(1)) - a) * (t & 255)) >> 8)
}

// Interpolação cúbica de Catmull-Rom pelo perfil de uma superfície.
fn curve(x: i32, p: [i32; 9]) -> i32 {
    let i = (x >> 9) as usize;
    let t = x & 511;
    let b = p[i];
    let c = p[i + 1];
    let a = if i == 0 { 2 * b - c } else { p[i - 1] };
    let d = if i == 7 { 2 * c - b } else { p[i + 2] };
    let scale = |v: i32| (v * t) >> 9;
    b + (scale(c - a + scale(2 * a - 5 * b + 4 * c - d + scale(-a + 3 * b - 3 * c + d))) >> 1)
}

#[inline]
fn glow(strength: i32) -> i32 {
    let f = strength.clamp(0, 256);
    (f * f) >> 8
}

#[inline]
fn grain(color: u32, n: i32) -> u32 {
    let adjust = |shift: u32| (((color >> shift) & 255) as i32 + n).clamp(0, 255) as u32;
    (adjust(16) << 16) | (adjust(8) << 8) | adjust(0)
}

struct North {
    x: i32,
    sky: u32,
    arc: i32,
    fold: i32,
    light: i32,
    peak: i32,
    hill: i32,
    slope: i32,
    shore: i32,
}

impl North {
    fn new(x: i32) -> Self {
        let sky = mix(0x052c46, 0x0d1136, x >> 4);
        let arc = curve(x, [290, 840, 1115, 1035, 800, 1360, 1590, 1470, 1310])
            + (noise(x * 2) >> 3)
            + (noise(x * 5) >> 4);
        let fold = curve(x, [-260, 250, 840, 985, 910, 1090, 1390, 1220, 1000]);
        let light = curve(x, [245, 242, 198, 168, 255, 197, 177, 151, 202])
            + (noise(x * 9) >> 3)
            + (noise(x * 31) >> 3);
        // Encostas sobrepostas. O pico mais alto fica no terço esquerdo.
        let mut peak = 2250;
        let mut slope = 0;
        for (cx, cy, l, r) in [
            (-115, 1530, 6, 5),
            (857, 1700, 5, 7),
            (1310, 1350, 6, 5),
            (1620, 1605, 8, 5),
            (2120, 1710, 6, 5),
            (2390, 1820, 6, 7),
            (2860, 1810, 5, 6),
            (3340, 1550, 4, 5),
            (3850, 1660, 5, 7),
            (4300, 1440, 4, 4),
        ] {
            let y = cy
                + if x < cx {
                    (cx - x) * l / 8
                } else {
                    (x - cx) * r / 8
                };
            if y < peak {
                peak = y;
                slope = (cx - x).clamp(-48, 48);
            }
        }
        let crag = |u| {
            (noise(u * 3) >> 2) + (noise(u * 9) >> 3) + (noise(u * 23) >> 4) + (noise(u * 81) >> 5)
        };
        let hill =
            curve(x, [1780, 1970, 2040, 2080, 2020, 1920, 2000, 1870, 1560]) + crag(x + 724) / 2;
        let shore =
            curve(x, [1890, 2090, 2150, 2180, 2160, 2155, 2110, 2020, 1830]) + crag(x + 1800) / 4;
        Self {
            x,
            sky,
            arc,
            fold,
            light,
            peak: peak + crag(x),
            hill,
            slope,
            shore,
        }
    }

    fn air(&self, y: i32) -> u32 {
        let mut c = mix(self.sky, 0x13728a, glow((y + 220) >> 3));
        let d = self.arc - y;
        let f = self.fold - y;
        if d > -580 || f > -460 {
            // As estrias se curvam com o vento solar.
            let phase = self.x * 32 + (((self.x - 2300) * d) >> 8);
            let rays = noise(phase >> 1) / 5 + noise(phase * 2) / 7;
            let lum = (self.light + rays).max(0);
            let veil = glow(if f > 0 { 235 - f / 4 } else { 235 + f / 2 });
            c = mix(c, 0x1ea492, (veil * lum) >> 9);
            let soft = glow(if d > 0 { 254 - d / 5 } else { 254 + d / 2 });
            let bright = glow(if d > 0 { 256 - d / 2 } else { 256 + d });
            let glow = mix(0x0ef89d, 0x41efba, (self.x >> 4) + rays);
            c = mix(c, glow, (soft * lum) >> 8);
            c = mix(c, 0xbdffca, (bright * lum) >> 9);
        }
        // Uma estrela de posição e brilho independentes por célula esparsa.
        let star = seed(((self.x >> 5) + (y >> 5) * 131) as u32);
        if star & 7 == 0 {
            let dx = (self.x & 31) - ((star >> 6) & 15) as i32 - 8;
            let dy = (y & 31) - ((star >> 10) & 15) as i32 - 8;
            let size = if star & 0x38 == 0 { 11 } else { 4 };
            let power = (size - dx * dx - dy * dy) * 25;
            if power > 0 {
                c = mix(c, 0xf1ffff, power);
            }
        }
        c
    }

    fn scene(&self, y: i32) -> u32 {
        if y >= self.shore {
            return mix(0x061222, 0x091a29, (2212 - y) >> 1);
        }
        if y >= self.hill {
            return mix(0x122740, 0x184258, (2150 - y) >> 1);
        }
        if y < self.peak {
            return self.air(y);
        }
        let depth = y - self.peak;
        // Fraturas oblíquas e neve entre as rochas das duas faces.
        let x = self.x;
        let shift = noise(x * 2 + y * 5) / 2 + noise(y * 16 - x * 8) / 3;
        let phase = x * 7 + y * 4 + shift;
        let right = x * 7 - y * 6 + shift;
        let exposure = (self.slope + shift).clamp(-64, 64);
        let face = (noise(phase) * (64 + exposure) + noise(right) * (64 - exposure)) >> 7;
        let rock = face
            + noise(x * 9 - y * 11) / 2
            + noise(phase * 3 + y * 21) / 2
            + noise(x * 71 + y * 55) / 3;
        let snow = 1730 - y + rock - depth / 2;
        let lit = 62 + exposure / 2 + rock / 2;
        let dark = mix(0x0d1c32, 0x327078, lit);
        let ice = mix(0x325277, 0xbafbf0, lit * 2);
        mix(dark, ice, snow * 3 + 90)
    }

    fn sample(&self, y: i32, random: i32) -> u32 {
        if y < 2212 {
            return self.scene(y);
        }
        let v = y - 2212;
        let ripple = noise(y * 1741 + (self.x >> 1)) + noise(y * 1021 + self.x * 2) / 2;
        let reflected = 2211 - ((v * 15) >> 3) + ((ripple * v) >> 11);
        let water = mix(0x041424, 0x03102a, v / 3);
        let scene = self.scene(reflected);
        let light = 135 - v / 12 + (ripple >> 2) + (random >> 4);
        mix(water, scene, light)
    }
}

struct Sunset {
    sun_x: i32,
    distant: i32,
    crest: i32,
    cut: i32,
    dune: i32,
    wind: i32,
    edge: i32,
    front: i32,
    top: u32,
    sand: u32,
    radius: i32,
}

impl Sunset {
    fn new(x: i32, w: usize, h: usize) -> Self {
        let sun_x = ((x - 1130) * 3 * w as i32 / (4 * h as i32)).clamp(-12000, 12000);
        Self {
            sun_x,
            radius: (1536 / h as i32).clamp(1, 16),
            distant: curve(x, [1570, 1690, 1650, 1670, 1590, 1510, 1700, 1600, 1500])
                + noise(x * 2) / 13,
            crest: curve(x, [1950, 1910, 1810, 1720, 1610, 1305, 1460, 1590, 1800]),
            cut: curve(x, [2660, 2530, 2320, 2230, 2040, 1315, 1160, 980, 540]),
            dune: curve(x, [2250, 2180, 2010, 2110, 2310, 2190, 1970, 1830, 1760]),
            wind: curve(x, [2460, 2240, 2020, 1930, 1730, 1390, 1550, 1660, 1860]),
            edge: curve(x, [2700, 2710, 2640, 2470, 2390, 2440, 2410, 2250, 2140]),
            front: curve(x, [2460, 2520, 2660, 2800, 2930, 2920, 2720, 2550, 2610]),
            top: mix(0x865292, 0x493c82, x >> 4),
            sand: mix(0xf06843, 0xffca72, x / 10 - 60),
        }
    }

    fn sample(&self, y: i32) -> u32 {
        // Amostrar dos dois lados do contorno da duna para suavizar o recorte.
        let r = self.radius;
        for ridge in [self.front, self.edge, self.dune, self.crest, self.distant] {
            let d = y - ridge;
            if d.abs() < r {
                return mix(self.shade(y - r), self.shade(y + r), 128 + d * 128 / r);
            }
        }
        self.shade(y)
    }

    fn shade(&self, y: i32) -> u32 {
        if y >= self.front {
            let d = y - self.front;
            return mix(0x1b1034, 0x8d2b46, glow(223 - d / 2));
        }
        if y >= self.edge {
            let d = y - self.edge;
            let base = mix(0x2b1748, 0x96364a, glow(270 - d / 2));
            return mix(base, 0xf17144, glow(198 - d * 3));
        }
        if y >= self.dune {
            let d = y - self.dune;
            let sun = glow(256 - (y - self.wind) / 2);
            let base = mix(0x471b51, 0xcc4340, sun);
            let face = mix(base, 0xf67d37, glow(256 - d / 2));
            return mix(face, 0xffc460, glow(230 - d * 6));
        }
        if y >= self.crest {
            let depth = y - self.crest;
            let shade = y - self.cut;
            let shadow = mix(0x291943, 0x90354e, glow(255 - shade / 4));
            let face = mix(self.sand, 0xd63534, glow(depth / 2));
            return mix(
                mix(face, shadow, 128 + shade * 25),
                0xffde8b,
                glow(246 - depth * 10),
            );
        }
        if y >= self.distant {
            return mix(0xfc9470, 0xbb495c, (y - self.distant) * 2);
        }
        let d2 = self.sun_x * self.sun_x + (y - 1275) * (y - 1275);
        let sky = mix(self.top, 0xff8796, (y * 5) >> 4);
        let sky = mix(sky, 0xffb174, (y - 720) * 3 / 10);
        let sky = mix(sky, 0xffcb80, glow(255 - d2 / 5100));
        let sky = mix(sky, 0xffed96, glow(233 - d2 / 710));
        mix(sky, 0xfff5cd, 128 + (142 * 142 - d2) / 5)
    }
}

struct Glass {
    a: i32,
    b: i32,
    c: i32,
    top: u32,
    glint: i32,
}

impl Glass {
    fn new(x: i32) -> Self {
        Self {
            a: curve(x, [920, 1070, 1180, 1570, 1810, 1450, 830, 420, 190]),
            b: curve(x, [1970, 1600, 1360, 1410, 1800, 1910, 1580, 1020, 770]),
            c: curve(x, [2700, 2240, 1940, 1820, 1910, 2220, 2290, 2050, 1640]),
            top: mix(0x352199, 0xaf63f7, x >> 4),
            glint: curve(x, [180, 215, 150, 255, 215, 180, 234, 256, 185]),
        }
    }

    fn sample(&self, y: i32) -> u32 {
        let base = mix(self.top, 0x140539, y >> 3);
        let d0 = y - self.a;
        let mut color = mix(base, 0xab66ff, glow(229 - d0.abs() / 4));
        color = mix(color, 0xebe8ff, glow(256 - d0.abs() * 7));
        if d0 > 0 {
            let glass = mix(0x2c076d, 0x7238f7, glow(255 - d0 / 3));
            color = mix(color, glass, (d0 * 6).min(206));
            let streak = (d0 - 60 - (self.glint - 140)).abs();
            color = mix(color, 0xac8eff, glow(114 - streak * 2));
        }
        let d1 = y - self.b;
        color = mix(color, 0x9325ff, glow(241 - d1.abs() / 3));
        if d1 > 0 {
            let glass = mix(0x1e034c, 0xa569fe, glow(247 - d1 / 4));
            color = mix(color, glass, (d1 * 3).min(232));
        }
        color = mix(
            color,
            0xf9bbff,
            (glow(256 - d1.abs() * 3) * self.glint) >> 8,
        );
        color = mix(color, 0xffebfd, glow(210 - d1.abs() * 11));
        let d2 = y - self.c;
        if d2 > 0 {
            let glass = mix(0x25044a, 0x4622c8, glow(240 - d2 / 3));
            color = mix(color, glass, (d2 * 6).min(226));
        }
        let echo = (d2 - 2 * (self.glint - 128)).abs();
        color = mix(color, 0x9664ff, glow(120 - echo));
        mix(color, 0xcdbaff, glow(239 - d2.abs() * 9))
    }
}

enum Column {
    Aurora(North),
    Waves(Glass),
    Dunes(Sunset),
}

impl Column {
    fn new(x: usize, w: usize, h: usize, variant: u8) -> Self {
        let u = ((2 * x + 1) * 2048 / w) as i32;
        match variant {
            1 => Self::Aurora(North::new(u)),
            2 => Self::Waves(Glass::new(u)),
            _ => Self::Dunes(Sunset::new(u, w, h)),
        }
    }
    fn sample(&self, x: usize, y: usize, h: usize) -> u32 {
        let v = ((2 * y + 1) * 1536 / h) as i32;
        let random = (seed((x + y * 4127) as u32) >> 24) as i32 - 128;
        let result = match self {
            Self::Aurora(a) => a.sample(v, random),
            Self::Waves(g) => g.sample(v),
            Self::Dunes(s) => s.sample(v),
        };
        grain(result, (random + 32) >> 6)
    }
}

#[cfg(test)]
pub fn pixel(x: usize, y: usize, w: usize, h: usize, variant: u8) -> u32 {
    if x >= w || y >= h || w > 4096 || h > 2160 || !(1..=3).contains(&variant) {
        return 0;
    }
    Column::new(x, w, h, variant).sample(x, y, h)
}

pub fn draw(pixels: &mut [u32], w: usize, h: usize, stride: usize, variant: u8) {
    if w == 0
        || w > 4096
        || h == 0
        || h > 2160
        || stride < w
        || pixels.len() < w
        || (pixels.len() - w) / stride < h - 1
        || !(1..=3).contains(&variant)
    {
        return;
    }
    for x in 0..w {
        let col = Column::new(x, w, h, variant);
        for y in 0..h {
            pixels[y * stride + x] = col.sample(x, y, h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{draw, pixel};

    #[test]
    fn miniaturas_correspondem_a_cada_pixel_sem_tocar_no_padding() {
        let (w, h, stride) = (158, 94, 165);
        let mut image = [u32::MAX; 165 * 94];
        for variant in 1..=3 {
            draw(&mut image, w, h, stride, variant);
            for (y, row) in image.chunks_exact(stride).enumerate() {
                for (x, &color) in row[..w].iter().enumerate() {
                    assert_eq!(color, pixel(x, y, w, h, variant));
                    assert!(color <= 0xffffff);
                }
                assert!(row[w..].iter().all(|&c| c == u32::MAX));
            }
        }
    }

    #[test]
    fn rejeita_cortes_sem_alterar_o_destino() {
        let mut data = [0; 20];
        for (w, h, stride, variant) in [
            (4, 5, 3, 1),
            (5, 5, 5, 1),
            (0, 1, 0, 3),
            (2, 0, 2, 1),
            (2, 2, usize::MAX, 2),
            (4, 5, 4, 0),
            (4, 5, 4, 4),
        ] {
            draw(&mut data, w, h, stride, variant);
            assert_eq!(data, [0; 20]);
        }
        assert_eq!(pixel(0, 0, 0, 0, 3), 0);
        assert_eq!(pixel(1, 0, 1, 1, 1), 0);
        assert_eq!(pixel(0, 1, 1, 1, 1), 0);
        assert_eq!(pixel(0, 0, 1, 1, u8::MAX), 0);
    }

    #[test]
    fn resolucoes_extremas() {
        for (w, h) in [(1, 1), (1, 2160), (4096, 1), (4096, 2160)] {
            for variant in 1..=3 {
                for x in [0, w / 2, w - 1] {
                    for y in [0, h / 2, h - 1] {
                        assert!((1..=0xffffff).contains(&pixel(x, y, w, h, variant)));
                    }
                }
            }
        }
    }

    #[test]
    fn paletas_da_aurora_do_vidro_e_das_dunas() {
        let rgb = |x, y, variant| {
            let [_, r, g, b] = pixel(x, y, 880, 520, variant).to_be_bytes();
            (r, g, b)
        };
        let (r, g, b) = rgb(100, 120, 1);
        assert!(g > r && g > b);
        let (r, g, b) = rgb(440, 260, 2);
        assert!(b > r && r > g);
        let (r, g, b) = rgb(243, 216, 3);
        assert!(r >= 250 && g >= 235 && b >= 195);
    }
}
