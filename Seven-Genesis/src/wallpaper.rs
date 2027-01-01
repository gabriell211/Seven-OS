//! Fundos do Genesis. O lago usa o PNG convertido no host para RGB888.
//! O tema claro usa as ondas procedurais, disponíveis também em tons escuros.

const SKY_SIZE: usize = 896 * 510 * 3;
#[cfg(test)]
static SKY: &[u8; SKY_SIZE] = &[0; SKY_SIZE];
#[cfg(not(test))]
static mut SKY: Option<&'static [u8; SKY_SIZE]> = None;
pub fn sky(x: usize, y: usize, w: usize, h: usize) -> u32 {
    let i = 3 * ((y * 510 / h).min(509) * 896 + (x * 896 / w).min(895));
    // Descompactado antes da primeira janela e imutável após init.
    #[cfg(not(test))]
    let rgb = unsafe { SKY.expect("fundo do Orbit não inicializado") };
    #[cfg(test)]
    let rgb = SKY;
    u32::from_be_bytes([0, rgb[i], rgb[i + 1], rgb[i + 2]])
}

const LAKE_W: usize = 1672;
const LAKE_H: usize = 941;
#[cfg(not(test))]
static mut RGB: Option<&'static [u8; LAKE_W * LAKE_H * 3]> = None;

#[cfg(not(test))]
fn decode<const N: usize>(data: &[u8]) -> &'static [u8; N] {
    // Após o boot, cada fundo recebe páginas exclusivas do alocador linear.
    // Elas não voltam ao pool e a referência publicada é somente de leitura.
    let pages = crate::memory::dma_alloc(N).expect("memória do papel de parede");
    let pixels = unsafe { &mut *pages.ptr().cast::<[u8; N]>() };
    assert!(crate::lake_unpack::unpack(data, pixels), "papel de parede");
    pixels
}

/// # Safety
/// Apenas uma vez na CPU de boot, antes de publicar qualquer janela.
#[cfg(not(test))]
pub unsafe fn init() {
    SKY = Some(decode(include_bytes!("../assets/orbit.slk")));
    RGB = Some(decode(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/lake.slk"
    ))));
}
#[cfg(test)]
static RGB: &[u8; LAKE_W * LAKE_H * 3] = include_bytes!("../assets/lake.rgb");

fn valid(pixels: &[u32], width: usize, height: usize, stride: usize) -> bool {
    (320..=4096).contains(&width)
        && (200..=2160).contains(&height)
        && stride >= width
        && pixels.len() >= width
        && (pixels.len() - width) / stride >= height - 1
}

// O passo é o mesmo nos dois eixos. Com 20 bits de fração, o erro
// acumulado até a última coluna em 4K fica abaixo de 1/256 de pixel.
struct Crop {
    x: usize,
    y: usize,
    step: usize,
}

impl Crop {
    fn new(w: usize, h: usize) -> Self {
        let step = ((LAKE_W << 20) / w).min((LAKE_H << 20) / h);
        Self {
            x: ((LAKE_W << 20) - step * (w - 1)) / 2,
            y: ((LAKE_H << 20) - step * (h - 1)) / 2,
            step,
        }
    }
}

// Posição relativa ao centro do primeiro pixel. Na borda repetimos a
// última amostra, mantendo ambos os vizinhos sempre dentro da imagem.
fn axis(center: usize, len: usize) -> (usize, u32) {
    let p = center.saturating_sub(1 << 19);
    let i = (p >> 20).min(len - 2);
    let t = ((p - (i << 20) + (1 << 11)) >> 12).min(256);
    (i, t as u32)
}

fn pair(index: usize, t: u32) -> u32 {
    #[cfg(not(test))]
    let rgb = unsafe { RGB.expect("papel de parede não inicializado") };
    #[cfg(test)]
    let rgb = RGB;
    let s = &rgb[index..index + 6];
    let left = u32::from_be_bytes([0, s[0], s[1], s[2]]);
    let right = u32::from_be_bytes([0, s[3], s[4], s[5]]);
    blend(left, right, t, 128)
}

fn sample(x: usize, (row, fy): (usize, u32)) -> u32 {
    let (col, fx) = axis(x, LAKE_W);
    let i = 3 * (row * LAKE_W + col);
    blend(pair(i, fx), pair(i + 3 * LAKE_W, fx), fy, 128)
}

/// Cor XRGB8888 de um ponto da miniatura com o mesmo recorte do desktop.
pub fn lake(x: usize, y: usize, w: usize, h: usize) -> u32 {
    if x >= w || y >= h || w > 4096 || h > 2160 {
        return 0;
    }
    let crop = Crop::new(w, h);
    sample(crop.x + x * crop.step, axis(crop.y + y * crop.step, LAKE_H))
}

/// Renderiza um fundo XRGB8888. A distância entre linhas é medida em pixels.
pub fn draw(pixels: &mut [u32], width: usize, height: usize, stride: usize, light: bool) {
    if light {
        waves(pixels, width, height, stride, true);
        return;
    }
    if !valid(pixels, width, height, stride) {
        return;
    }
    let crop = Crop::new(width, height);
    for y in 0..height {
        let row = axis(crop.y + y * crop.step, LAKE_H);
        let mut x = crop.x;
        for p in &mut pixels[y * stride..][..width] {
            *p = sample(x, row);
            x += crop.step;
        }
    }
}

/// Ondas de cetim. As curvas são amostradas uma vez por coluna. As faixas
/// são opacas, então basta pintar da frente para trás até cobrir cada coluna.
pub fn waves(pixels: &mut [u32], width: usize, height: usize, stride: usize, light: bool) {
    if !valid(pixels, width, height, stride) {
        return;
    }
    for x in 0..width {
        let mut col = Column {
            pixels: &mut pixels[x..],
            stride,
            height: height as i32,
            cut: height as i32 * 256,
            seed: (x as u32).wrapping_mul(0x717d342d),
            light,
        };
        let u = (x * 32768 / width) as i32;
        let stop = |c| ramp(u >> 4, c);

        // Primeiro plano em anil, com reflexo turquesa no lado esquerdo.
        col.layer(
            curve(u, [1010, 938, 921, 938, 970, 976, 894, 751, 644]),
            310,
            &[
                (0, stop([0x57dbf1, 0x174fbb, 0x162968, 0x4639af, 0xc297ff])),
                (18, stop([0x1389c3, 0x103787, 0x192960, 0x3c34aa, 0xa67cfd])),
                (
                    130,
                    stop([0x13458a, 0x0e2054, 0x0c1743, 0x29328d, 0x8155ef]),
                ),
                (
                    440,
                    stop([0x0c2755, 0x091a38, 0x152359, 0x282780, 0x4134c6]),
                ),
                (
                    850,
                    stop([0x081f3b, 0x082446, 0x0a1f48, 0x142264, 0x162181]),
                ),
                (1500, 0x091439),
            ],
        );
        col.layer(
            curve(u, [827, 726, 709, 772, 882, 955, 977, 921, 848]),
            350,
            &[
                (0, stop([0x9ffffc, 0x34d1ed, 0x506dff, 0x6e4cce, 0xa568ed])),
                (16, stop([0x3de8dc, 0x10a5d0, 0x304ce2, 0x5c3acb, 0x8163fa])),
                (
                    110,
                    stop([0x0cbfbf, 0x137acb, 0x243ab8, 0x47239f, 0x552cc6]),
                ),
                (
                    464,
                    stop([0x086289, 0x0c397c, 0x181779, 0x251161, 0x40248c]),
                ),
                (950, 0x091b47),
            ],
        );
        // Face principal, do azul petróleo ao violeta.
        col.layer(
            curve(u, [-60, 200, 540, 738, 781, 722, 587, 489, 444]),
            625,
            &[
                (0, stop([0xd4fff8, 0x6efaff, 0x4aa9ed, 0x7ea9ff, 0xffc8ff])),
                (9, stop([0x51ebce, 0x0dcbeb, 0x286ccd, 0x5974ed, 0xb28df6])),
                (65, stop([0x0cb4a0, 0x0ba7c9, 0x235acb, 0x435edd, 0x9666e7])),
                (
                    245,
                    stop([0x046784, 0x0964aa, 0x1a3ea9, 0x2b3fbd, 0x5d43c8]),
                ),
                (
                    530,
                    stop([0x06426b, 0x0b316e, 0x182072, 0x232986, 0x362295]),
                ),
                (
                    900,
                    stop([0x0c2553, 0x0a1c48, 0x11174a, 0x171854, 0x271867]),
                ),
                (1800, 0x061c3a),
            ],
        );
        // Dobra ao fundo.
        col.layer(
            curve(u, [990, 1010, 1000, 984, 870, 635, 276, 75, -20]),
            700,
            &[
                (0, stop([0x0b7bc2, 0x0e5aab, 0x235b9f, 0x6196e4, 0xa292ff])),
                (12, stop([0x094173, 0x0f387f, 0x1d4187, 0x4175da, 0x7d6bf3])),
                (
                    230,
                    stop([0x0b2c62, 0x0f265b, 0x112658, 0x1646a4, 0x593dd4]),
                ),
                (
                    520,
                    stop([0x08193a, 0x0b1c3e, 0x0a1c42, 0x162466, 0x321e88]),
                ),
                (1800, 0x100e46),
            ],
        );
        col.layer(
            curve(u, [-260, 42, 484, 866, 950, 1000, 1000, 1000, 1000]),
            390,
            &[
                (0, 0x9bf8ff),
                (12, 0x0ed3e4),
                (100, 0x0e9ec0),
                (420, 0x075d97),
                (1200, 0x0e336a),
            ],
        );
        // Luz difusa atrás das dobras.
        col.layer(
            0,
            1024,
            &[
                (0, stop([0x085d73, 0x0f385e, 0x141b3a, 0x23215e, 0x6543a4])),
                (
                    360,
                    stop([0x054d73, 0x0f4669, 0x132a51, 0x1a2151, 0x211352]),
                ),
                (
                    900,
                    stop([0x033854, 0x052650, 0x071630, 0x101237, 0x1a1741]),
                ),
                (1024, 0x061633),
            ],
        );
    }
}

// Catmull-Rom: oito segmentos, com tangentes extrapoladas nas extremidades.
// O resultado conserva cinco bits fracionários para suavizar as curvas.
fn curve(u: i32, p: [i32; 9]) -> i32 {
    let i = (u >> 12) as usize;
    let t = (u & 4095) as i64;
    let (b, c) = (p[i], p[i + 1]);
    let a = if i == 0 { 2 * b - c } else { p[i - 1] };
    let d = if i == 7 { 2 * c - b } else { p[i + 2] };
    let k = (-a + 3 * b - 3 * c + d) as i64 * t + (2 * a - 5 * b + 4 * c - d) as i64 * 4096;
    let m = ((k * t) >> 12) + 4096 * (c - a) as i64;
    32 * b + ((m * t) >> 20) as i32
}

fn mix(a: u32, b: u32, t: u32) -> u32 {
    blend(a, b, t, 0)
}

fn blend(a: u32, b: u32, t: u32, bias: u32) -> u32 {
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t + (bias << 16) + bias) >> 8;
    let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t + (bias << 8)) >> 8;
    (rb & 0xff00ff) | (g & 0xff00)
}

fn ramp(u: i32, c: [u32; 5]) -> u32 {
    let i = (u >> 9) as usize;
    let t = (u as u32 >> 1) & 255;
    mix(c[i], c[i + 1], (t * t * (768 - 2 * t)) >> 16)
}

struct Column<'a> {
    pixels: &'a mut [u32],
    stride: usize,
    height: i32,
    cut: i32,
    seed: u32,
    light: bool,
}

impl Column<'_> {
    fn palette(&self, c: u32) -> u32 {
        if !self.light {
            return c;
        }
        let r = ((c >> 16) & 255) as i32;
        let g = ((c >> 8) & 255) as i32;
        let b = (c & 255) as i32;
        let red = (246 - ((b - r) * 88 + (g - r) * 24) / 128).clamp(0, 250);
        let green = (250 - ((b - g) * 86 + (r - g) * 32) / 128).clamp(0, 253);
        let blue = (254 - ((g - r) * 16 + (b - r) * 9) / 128).clamp(0, 255);
        ((red << 16) | (green << 8) | blue) as u32
    }

    // Posições verticais em 1/256 de pixel. As faixas atrás de uma
    // superfície opaca têm o intervalo visível encurtado ou vazio.
    fn layer(&mut self, top: i32, depth: i32, stops: &[(i32, u32)]) {
        let y = (top * self.height) >> 7;
        if y >= self.cut || self.cut <= 0 {
            return;
        }
        let mut a = y;
        let mut c0 = self.palette(stops[0].1);
        if self.light && y != 0 {
            c0 = mix(c0, 0xfdfeff, 235);
        }
        let shadow = if self.light { 0x304696 } else { 0x060d2a };
        let radius = self.height / 7;
        let falloff = 2048 / radius;
        let shadow_start = if self.cut < self.height * 256 {
            (self.cut >> 8) - radius
        } else {
            self.height
        };
        for &(t, c) in &stops[1..] {
            let b = y + ((((depth * self.height) >> 2) * t) >> 10);
            let c1 = self.palette(c);
            let from = (a >> 8).max(0);
            let to = b.min(self.cut) >> 8;
            if from < to {
                // Cor em ponto fixo. As três divisões são feitas uma única vez
                // por intervalo. O interior do gradiente usa apenas incrementos.
                let offset = (from << 8) + 255 - a;
                let channel = |s: u32| {
                    let start = (((c0 >> s) & 255) as i32) << 15;
                    let end = (((c1 >> s) & 255) as i32) << 15;
                    let step = ((end - start) << 8) / (b - a);
                    (start + ((offset as i64 * step as i64) >> 8) as i32, step)
                };
                let (mut r, dr) = channel(16);
                let (mut g, dg) = channel(8);
                let (mut blue, db) = channel(0);
                let mut i = from as usize * self.stride;
                for row in from..to {
                    self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = (self.seed >> 17) as i32;
                    let rgb = (((r + noise) >> 15) << 16)
                        | (((g + noise) >> 15) << 8)
                        | ((blue + noise) >> 15);
                    let mut color = rgb as u32;
                    if row > shadow_start {
                        let strength = ((row - shadow_start) * falloff) >> 4;
                        color = mix(color, shadow, ((strength * strength) >> 7) as u32);
                    }
                    self.pixels[i] = color;
                    i += self.stride;
                    r += dr;
                    g += dg;
                    blue += db;
                }
            }
            if b >= self.cut {
                // O pixel dividido por duas superfícies recebe a contribuição
                // de cada uma segundo a área coberta.
                let coverage = (self.cut & 255) as u32;
                if coverage != 0 {
                    let ratio = ((self.cut - a) * 256 / (b - a)) as u32;
                    let under = mix(mix(c0, c1, ratio), shadow, 125);
                    let i = (self.cut >> 8) as usize * self.stride;
                    self.pixels[i] = mix(self.pixels[i], under, coverage);
                }
                break;
            }
            a = b;
            c0 = c1;
        }
        self.cut = y;
    }
}

/// A paisagem da instalação e do primeiro acesso é descompactada uma única
/// vez por entrada no assistente. Somente o cache comum do desktop permanece.
pub fn horizon(out: &mut [u32], w: usize, h: usize, stride: usize) {
    const W: usize = 1024;
    const H: usize = 576;
    if !valid(out, w, h, stride) {
        return;
    }
    let mut source = alloc::vec::Vec::new();
    if source.try_reserve_exact(W * H * 3).is_err() {
        return waves(out, w, h, stride, false);
    }
    source.resize(W * H * 3, 0);
    if !crate::lake_unpack::unpack(include_bytes!("../assets/horizonte.slk"), &mut source) {
        return waves(out, w, h, stride, false);
    }
    let rgb = |i: usize| u32::from_be_bytes([0, source[i], source[i + 1], source[i + 2]]);
    let pos = |index, span, length| axis((((index * 2 + 1) * length) << 19) / span, length);
    for j in 0..h {
        let (row, y) = pos(j, h, H);
        for (i, p) in out[j * stride..][..w].iter_mut().enumerate() {
            let (col, x) = pos(i, w, W);
            let offset = (row * W + col) * 3;
            let pair = |k| blend(rgb(k), rgb(k + 3), x, 128);
            *p = blend(pair(offset), pair(offset + W * 3), y, 128);
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::{draw, lake, waves, LAKE_H, LAKE_W, RGB};
    #[test]
    fn native_size_is_bit_exact_rgb888() {
        for y in [0, 1, LAKE_H / 2, LAKE_H - 1] {
            for x in [0, 1, LAKE_W / 2, LAKE_W - 1] {
                let offset = 3 * (LAKE_W * y + x);
                assert_eq!(
                    lake(x, y, LAKE_W, LAKE_H).to_be_bytes()[1..],
                    RGB[offset..offset + 3]
                );
            }
        }
    }

    #[test]
    fn thumbnail_and_desktop_share_the_centered_crop() {
        let (w, h) = (800, 600);
        let mut frame = std::vec![u32::MAX;w*h];
        draw(&mut frame, w, h, w, false);
        for y in [0, 1, h / 2, h - 1] {
            for x in [0, 1, w / 2, w - 1] {
                assert_eq!(frame[y * w + x], lake(x, y, w, h));
            }
        }
        // Um recorte 1:1 preserva o centro mesmo quando só há um pixel.
        assert_eq!(lake(0, 0, 1, 1), lake(40, 40, 81, 81));
        assert_eq!(lake(0, 0, 0, 0), 0);
        assert_eq!(lake(800, 0, 800, 600), 0);
        assert_eq!(lake(0, 0, usize::MAX, 1), 0);
    }

    #[test]
    fn both_procedural_palettes_still_available() {
        let (w, h) = (640, 480);
        let mut a = std::vec![0;w*h];
        let mut b = a.clone();
        draw(&mut a, w, h, w, true);
        waves(&mut b, w, h, w, true);
        assert!(a == b);
        waves(&mut b, w, h, w, false);
        assert!(a != b);
        draw(&mut a, w, h, w, false);
        assert!(a != b);
    }

    #[test]
    fn ignores_incomplete_frames_and_invalid_geometry() {
        let mut frame = std::vec![0;640*480-1];
        for stride in [0, 639, 640, usize::MAX] {
            draw(&mut frame, 640, 480, stride, false);
        }
        draw(&mut frame, 0, 0, 0, true);
        draw(&mut frame, usize::MAX, 200, usize::MAX, true);
        assert!(frame.iter().all(|&p| p == 0));
    }

    #[test]
    fn themes_cover_each_visible_pixel_and_preserve_padding() {
        let (w, h, stride) = (641, 481, 659);
        let n = (h - 1) * stride + w;
        let mut frame = std::vec![u32::MAX;stride*h];
        draw(&mut frame[..n], w, h, stride, false);
        let dark = frame.clone();
        draw(&mut frame[..n], w, h, stride, true);
        assert_ne!(
            dark[stride * (h / 2) + w / 2],
            frame[stride * (h / 2) + w / 2]
        );
        for buf in [&frame, &dark] {
            for row in buf.chunks_exact(stride) {
                assert!(row[..w].iter().all(|&p| p <= 0x00ffffff));
                assert!(row[w..].iter().all(|&p| p == u32::MAX));
            }
        }
        draw(&mut frame[..n], w, h, stride, false);
        assert!(frame == dark);
    }
}
