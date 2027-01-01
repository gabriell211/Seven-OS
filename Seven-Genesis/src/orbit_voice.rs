//! Reconhecimento local de comandos curtos por alinhamento temporal.
//! A seta de envio ou Enter autoriza navegar. O áudio fica na máquina.
#![forbid(unsafe_code)]
use crate::voice_features::{distance, extract, Frame};
use alloc::{string::String, vec::Vec};
const DATA: &[u8] = include_bytes!("../assets/orbit/voz.bin");
const DEFAULTS: [&str; 14] = [
    "seven://ajuda",
    "seven://privacidade",
    "seven://ajuda",
    "seven://atalhos",
    "notícias",
    "previsão do tempo",
    "música",
    "vídeos",
    "https://www.youtube.com/",
    "https://github.com/",
    "https://mail.google.com/",
    "https://drive.google.com/",
    "https://www.figma.com/",
    "Seven OS",
];
pub const NO_SOUND: &str = "Fale uma frase curta perto do microfone.";
pub const UNKNOWN: &str = "Não reconheci. Tente ajuda ou notícias.";
// Um resultado incerto pode preencher a busca para revisão, mas nunca
// deve abrir um site ou arquivo sem a confirmação do texto.
#[derive(Debug, PartialEq)]
pub struct Match<'a> {
    pub text: &'a str,
    pub review: bool,
}
fn classify<'a>((score, text): (u32, &'a str), second: u32) -> Result<Match<'a>, &'static str> {
    let weak = score > 54;
    let margin = if weak { 10 } else { 4 };
    if score > 94 || score + margin > second {
        return Err(UNKNOWN);
    }
    Ok(Match { text, review: weak })
}

#[derive(Default)]
pub struct Vocabulary {
    personal: Vec<(String, Vec<Frame>)>,
}

impl Vocabulary {
    pub fn clear(&mut self) {
        for (_, frames) in &mut self.personal {
            frames.fill([0; 14]);
        }
        self.personal.clear();
    }
    pub fn teach(&mut self, label: String, audio: &[i16]) -> Result<(), &'static str> {
        if label.trim().is_empty() || label.len() > 96 {
            return Err("Use uma frase de até 96 bytes.");
        }
        let frames = extract(audio).ok_or(NO_SOUND)?;
        if let Some(v) = self.personal.iter_mut().find(|(s, _)| *s == label) {
            v.1.fill([0; 14]);
            v.1 = frames;
        } else if self.personal.len() < 8 {
            self.personal.push((label, frames));
        } else {
            return Err("Já há oito pesquisas de voz neste espaço.");
        }
        Ok(())
    }
    pub fn recognize(&self, audio: &[i16]) -> Result<Match<'_>, &'static str> {
        let input = extract(audio).ok_or(NO_SOUND)?;
        let mut first = (u32::MAX, "");
        let mut second = u32::MAX;
        let mut consider = |label, score| {
            if score < first.0 {
                if label != first.1 {
                    second = first.0;
                }
                first = (score, label);
            } else if label != first.1 {
                second = second.min(score);
            }
        };
        for (label, original) in &self.personal {
            consider(label.as_str(), distance(&input, original));
        }
        let mut data = DATA;
        while let Some((&[id, len], rest)) = data.split_first_chunk::<2>() {
            let (block, next) = rest.split_at(len as usize * 14);
            let (ref_frames, _) = block.as_chunks::<14>();
            consider(DEFAULTS[id as usize], distance(&input, ref_frames));
            data = next;
        }
        classify(first, second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resultados_proximos_e_destinos_incertos_nao_navegam() {
        assert_eq!(classify((u32::MAX, ""), u32::MAX), Err(UNKNOWN));
        assert_eq!(classify((91, "vídeos"), 99), Err(UNKNOWN));
        assert_eq!(classify((48, "música"), 48), Err(UNKNOWN));
        assert!(classify((80, "notícias"), 100).unwrap().review);
        assert!(classify((80, "https://site.test/"), 100).unwrap().review);
        assert!(classify((80, "arquivo:///a.html"), 100).unwrap().review);
        assert!(classify((80, "seven://ajuda"), 100).unwrap().review);
        assert!(!classify((41, "notícias"), 100).unwrap().review);
    }
    #[test]
    fn todas_as_referencias_sao_validas() {
        let mut data = DATA;
        let mut count = [0; 14];
        while !data.is_empty() {
            let id = data[0] as usize;
            let n = data[1] as usize;
            count[id] += 1;
            assert!((6..=168).contains(&n));
            data = &data[2 + n * 14..];
        }
        assert_eq!(count, [4; 14]);
    }
    #[test]
    fn voz_pessoal_silencio_e_limpeza() {
        let mut v = Vocabulary::default();
        let pcm: Vec<i16> = (0..9_000)
            .map(|i| {
                if (i / (30 + i / 2000)) % 2 == 0 {
                    9000
                } else {
                    -9000
                }
            })
            .collect();
        assert_eq!(v.recognize(&[0; 20000]), Err(NO_SOUND));
        assert_eq!(v.recognize(&pcm), Err(UNKNOWN));
        v.teach(String::from("tempo em Recife"), &pcm).unwrap();
        assert_eq!(v.recognize(&pcm).unwrap().text, "tempo em Recife");
        v.clear();
        assert_eq!(v.recognize(&pcm), Err(UNKNOWN));
    }
}
