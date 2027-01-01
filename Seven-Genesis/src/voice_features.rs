//! Assinatura acústica local de uma expressão curta. Entrada mono a 8 kHz.
//! Não guarda o áudio nem precisa de operações em ponto flutuante.
#![forbid(unsafe_code)]

extern crate alloc;
use alloc::vec::Vec;
const BANDS: usize = 14;
pub type Frame = [u8; BANDS];
// 2*cos(2*pi*f/8000) em Q14 para centros de bandas da fala.
const TUNING: [i32; 28] = [
    32597, 32441, 32211, 31922, 31538, 31051, 30448, 29726, 28826, 27736, 26404, 24884, 23116,
    21085, 18757, 16056, 13014, 9635, 5862, 1775, -2571, -7148, -11823, -16458, -20887, -24917,
    -28590, -31319,
];
fn energy(samples: &[i16], k: i32) -> u64 {
    let (mut x, mut y) = (0i64, 0i64);
    for (i, &s) in samples.iter().enumerate() {
        let window = i.min(samples.len() - 1 - i).min(32) as i64;
        let next = ((i64::from(s) * window) >> 5) + ((i64::from(k) * x) >> 14) - y;
        y = x;
        x = next;
    }
    (x * x + y * y - ((i64::from(k) * x) >> 14) * y).max(1) as u64
}

// Janela de 10 ms. Uma batida isolada no microfone não deve estender
// a palavra até a margem da gravação. A parada manual preenche a cauda
// com zeros, por isso o piso é medido sobre o trecho recebido.
fn voiced(pcm: &[i16]) -> Option<(usize, usize)> {
    if !(800..=20000).contains(&pcm.len()) {
        return None;
    }
    let n = pcm.iter().rposition(|&s| s != 0)? + 1;
    let mut means = [0u32; 250];
    let levels = &mut means[..n.div_ceil(80)];
    if levels.len() < 8 {
        return None;
    }
    for (sample, value) in pcm[..n].chunks(80).zip(levels.iter_mut()) {
        *value = sample
            .iter()
            .map(|s| u32::from(s.unsigned_abs()))
            .sum::<u32>()
            / 80;
    }
    let mut sorted = [0u32; 250];
    let sorted = &mut sorted[..levels.len()];
    sorted.copy_from_slice(levels);
    sorted.sort_unstable();
    let noise = sorted[levels.len() / 10];
    let top = sorted[levels.len() - 3];
    if top < 60 {
        return None;
    }
    // Se o trecho inteiro contém voz não há uma estimativa confiável
    // de silêncio. Mantê-lo para comparação em vez de cortar as vogais.
    let floor = if noise * 2 < top {
        (noise * 3 / 2).max(top / 18)
    } else {
        top / 18
    };
    let voice = |w: &[u32]| w.iter().filter(|&&s| s > floor.max(16)).count() >= 2;
    let first = levels.windows(3).position(voice)? * 80;
    let last = ((levels.windows(3).rposition(voice)? + 3) * 80).min(pcm.len()) - 1;
    (last - first >= 640).then_some((first, last))
}

pub fn extract(pcm: &[i16]) -> Option<Vec<Frame>> {
    let (first, last) = voiced(pcm)?;
    let mut frames = Vec::new();
    for block in pcm[first.saturating_sub(160)..(last + 161).min(pcm.len())]
        .windows(200)
        .step_by(120)
    {
        let mut bins = [0; BANDS];
        let mut max = 0;
        for (v, pair) in bins.iter_mut().zip(TUNING.as_chunks::<2>().0) {
            let e = energy(block, pair[0]) + energy(block, pair[1]);
            let log = e.ilog2();
            *v = (log * 4 + ((e.saturating_mul(4) >> log) as u32 & 3)) as u8;
            max = max.max(*v);
        }
        for b in &mut bins {
            *b = 60u8.saturating_sub(max - *b);
        }
        frames.push(bins);
    }
    (frames.len() >= 6).then_some(frames)
}

// Alinhamento temporal dinâmico. Duas linhas de custo com limite fixo.
pub fn distance(a: &[Frame], b: &[Frame]) -> u32 {
    if a.is_empty()
        || b.is_empty()
        || a.len() > 168
        || b.len() > 168
        || a.len() > b.len() * 2
        || b.len() > a.len() * 2
    {
        return u32::MAX;
    }
    let mut prev = [u32::MAX / 2; 169];
    let mut next = prev;
    prev[0] = 0;
    for x in a {
        // Depois da troca de linhas, só a origem (0,0) tem custo zero.
        // Reutilizar esse zero permitiria descartar prefixos inteiros.
        next[0] = u32::MAX / 2;
        for (j, y) in b.iter().enumerate() {
            let difference = x
                .iter()
                .zip(y)
                .map(|(m, n)| u32::from(m.abs_diff(*n)))
                .sum::<u32>();
            let prior = prev[j].min(prev[j + 1].min(next[j]) + 14);
            next[j + 1] = prior + difference;
        }
        core::mem::swap(&mut prev, &mut next);
    }
    prev[b.len()] / (a.len() + b.len()) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alinhamento_simetrico_nao_descarta_prefixos() {
        let a = [[31; BANDS]; 10];
        let mut b = [[31; BANDS]; 16];
        b[..6].fill([5; BANDS]);
        assert_eq!(distance(&a, &a), 0);
        assert!(distance(&b, &a) > 54);
        assert_eq!(distance(&a, &b), distance(&b, &a));
        assert_eq!(distance(&b, &a[..7]), u32::MAX);
    }

    #[test]
    fn ruido_e_estalos_nao_alongam_uma_palavra_curta() {
        let mut input = [0i16; 20000];
        input[0] = i16::MIN;
        input[19999] = i16::MAX;
        assert!(extract(&input).is_none());
        for (i, s) in input.iter_mut().enumerate().take(19999).skip(1) {
            let level = if (6000..12000).contains(&i) {
                15000
            } else {
                900
            };
            *s = if i % 21 < 10 { level } else { -level };
        }
        let (start, end) = voiced(&input).unwrap();
        assert!((5900..=6000).contains(&start));
        assert!((11999..=12100).contains(&end));
        assert!(extract(&input).unwrap().len() < 60);
    }
}
