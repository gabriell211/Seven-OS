//! Dois fios de partículas com profundidade, sem ponto flutuante nem alocação.
//! Cada partícula nasce e termina numa amostra da fita do próprio Orbit.
#![forbid(unsafe_code)]
use crate::{
    canvas::{mix, Canvas},
    orbit_icons::{paint_faded, tile, OrbitIcon::Orbit},
};

const DURATION_MS: u64 = 2800;
const STEPS: u64 = 112;

#[derive(Default)]
pub struct Motion {
    start: Option<u64>,
    step: u64,
    pub reduced: bool,
}

impl Motion {
    pub fn play(&mut self, now: u64) {
        if !self.reduced {
            self.start = Some(now);
            self.step = 0;
            crate::log!("PARTICULAS inicio");
        }
    }
    pub fn running(&self) -> bool {
        self.start.is_some()
    }
    pub fn cancel(&mut self) {
        self.start = None;
        self.step = 0;
    }
    pub fn advance(&mut self, now: u64, interval_600ms: u64) -> bool {
        let Some(start) = self.start else {
            return false;
        };
        let elapsed_ms = now.wrapping_sub(start).saturating_mul(600) / interval_600ms.max(1);
        let step = elapsed_ms.saturating_mul(STEPS) / DURATION_MS;
        if step >= STEPS {
            self.cancel();
            crate::log!("PARTICULAS fim");
            return true;
        }
        if self.step == step {
            return false;
        }
        self.step = step;
        true
    }
    pub fn draw(&self, c: &mut Canvas, cx: i32, cy: i32, compact: bool) {
        let size = if compact { 96 } else { 140 };
        let time = (self.step * 1024 / STEPS) as i32;
        let travel = smooth(512 - (time - 512).abs(), 420);
        let fade = smooth(512 - (time - 512).abs(), 218);
        if fade < 256 {
            paint_faded(
                c,
                Orbit,
                cx - size / 2,
                cy - size / 2,
                size,
                (256 - fade) as u32,
            );
        }
        if fade == 0 {
            return;
        }
        let Some(t) = tile(Orbit, 140) else {
            return;
        };
        // As amostras de trás são cobertas pelas da frente nos cruzamentos.
        for front in [false, true] {
            for (row, bytes) in t.rgba.chunks_exact(t.pitch).enumerate().step_by(2) {
                let y = row as i32 + t.y - 70;
                for (col, rgba) in bytes.as_chunks::<4>().0.iter().enumerate().step_by(2) {
                    if rgba[3] < 80 {
                        continue;
                    }
                    let x = col as i32 + t.x - 70;
                    let seed = hash((row * 140 + col + 1) as u32);
                    let strand = x + y / 4 >= 0;
                    // Correntes em sentidos opostos. O deslocamento cai a zero nas pontas.
                    let id = (seed & 1023) as i32;
                    let flow = wave(time + id / 2) * id.min(1024 - id) / 1024;
                    let u = id + if strand { flow } else { -flow };
                    let spin = 2 * u - 2 * time + if strand { 512 } else { 0 };
                    let z = wave(spin + 256);
                    if (z >= 0) != front {
                        continue;
                    }
                    let width = (seed >> 10 & 63) as i32 - 32;
                    let noise = (seed >> 16 & 63) as i32 - 32;
                    // Um feixe de cada lado do eixo da fita. O ângulo
                    // da espiral e o brilho variam com a profundidade.
                    let dust = seed >> 22 & 7 == 0;
                    let spread = if dust { 6 } else { 2 };
                    let target_x = (u - 512) * 5 + width * spread + wave(spin - 80) / 2;
                    let target_y = wave(spin) * (38 + width / 7) / 16 + noise * spread;
                    let drift = wave(seed as i32 & 1023) * travel * (256 - travel) / 16384;
                    let px = (x * 16 * (256 - travel) + target_x * travel) / 256 + drift / 2;
                    let py = (y * 16 * (256 - travel) + target_y * travel) / 256 + drift / 6;
                    let px = cx * 16 + px * size / 140;
                    let py = cy * 16 + py * size / 140;
                    let source = u32::from_be_bytes([0, rgba[0], rgba[1], rgba[2]]);
                    let tone = if strand { 0xff42a6 } else { 0x9444ff };
                    let silk = mix(source, tone, (travel / 2) as u32);
                    let shine = seed >> 25 & 3 == 0;
                    let color = mix(
                        silk,
                        0xffeeff,
                        if shine { 185 } else { ((z + 256) / 6) as u32 },
                    );
                    let alpha = (fade * (205 + z / 5) / 256) as u32;
                    if shine {
                        // Halo suave, mais nítido quando o fio passa por cima.
                        for dy in -3i32..=3 {
                            for dx in -3i32..=3 {
                                let rr = dx * dx + dy * dy;
                                if rr < 12 {
                                    let strength =
                                        alpha * (12 - rr) as u32 / (if front { 52 } else { 105 });
                                    c.dot((px >> 4) + dx, (py >> 4) + dy, silk, strength);
                                }
                            }
                        }
                    }
                    spark(c, px, py, color, alpha);
                }
            }
        }
    }
}

// As unidades de posição guardam quatro bits de fração. A cobertura de
// quatro pixels vizinhos impede saltos ao cruzar uma fronteira de pixel.
fn spark(c: &mut Canvas, px: i32, py: i32, rgb: u32, strength: u32) {
    let (x, y) = (px >> 4, py >> 4);
    let (a, b) = ((px & 15) as u32, (py & 15) as u32);
    for (dx, wx) in [(0, 16 - a), (1, a)] {
        for (dy, wy) in [(0, 16 - b), (1, b)] {
            c.dot(x + dx, y + dy, rgb, (strength * wx * wy / 144).min(256));
        }
    }
}
fn hash(mut k: u32) -> u32 {
    k = (k ^ (k >> 16)).wrapping_mul(0x7feb352d);
    k = (k ^ (k >> 15)).wrapping_mul(0x846ca68b);
    k ^ (k >> 16)
}
// Seno parabólico periódico com amplitude 256.
fn wave(t: i32) -> i32 {
    let p = t & 511;
    let v = p * (512 - p) / 256;
    if t & 512 == 0 {
        v
    } else {
        -v
    }
}
fn smooth(t: i32, limit: i32) -> i32 {
    let x = t.min(limit) * 256 / limit;
    x * x * (768 - 2 * x) / 65536
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orbit_icons::paint;
    #[test]
    fn interlace_recompoe_a_fita_e_dorme() {
        let base = 0x020617;
        let mut still = alloc::vec![base; 432*160];
        let mut frame = still.clone();
        paint(
            &mut Canvas::new(&mut still, 432, 432, 160),
            Orbit,
            146,
            10,
            140,
        );
        let mut effect = Motion::default();
        effect.play(70);
        assert!(!effect.advance(85, 600));
        let mut frames = 0;
        for ms in (0..=2800).step_by(25) {
            if effect.advance(70 + ms, 600) {
                frames += 1
            }
            frame.fill(base);
            effect.draw(&mut Canvas::new(&mut frame, 432, 432, 160), 216, 80, false);
            if ms == 0 || ms == 2800 {
                assert_eq!(frame, still)
            }
            if ms == 1400 {
                for band in [11..106, 326..421] {
                    assert!(
                        frame
                            .as_chunks::<432>()
                            .0
                            .iter()
                            .flat_map(|line| &line[band.clone()])
                            .filter(|&&v| v != base)
                            .count()
                            > 220
                    );
                }
            }
            for (y, row) in frame.as_chunks::<432>().0.iter().enumerate() {
                assert!(
                    row.iter()
                        .enumerate()
                        .all(|(x, &v)| v == base
                            || ((11..422).contains(&x) && (10..150).contains(&y)))
                );
            }
        }
        assert_eq!(frames, STEPS);
        assert!(!effect.advance(10000, 600));
        effect.reduced = true;
        effect.play(10000);
        assert!(!effect.running());
    }
    #[test]
    fn relogio_contorna_e_salta_quadros_atrasados() {
        let mut m = Motion::default();
        m.play(u64::MAX - 400);
        assert!(m.advance(999, 600));
        assert_eq!(m.step, STEPS / 2);
        m.cancel();
        assert!(!m.running());
        assert_eq!(m.step, 0);
    }
}
