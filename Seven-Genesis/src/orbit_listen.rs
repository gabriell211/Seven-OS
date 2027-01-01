//! Escuta iniciada pelo usuário, limitada a uma frase, sem envio automático.
#![forbid(unsafe_code)]
use super::*;
use crate::{canvas::Canvas, orbit::Layout};
use alloc::{string::String, vec::Vec};

pub(super) struct Take {
    start: u64,
    label: Option<String>,
    next: usize,
    levels: [u8; 32],
    samples: Option<Vec<i16>>,
}

impl Drop for Take {
    fn drop(&mut self) {
        if let Some(samples) = self.samples.as_mut() {
            samples.fill(0);
            core::hint::black_box(samples);
        }
        self.levels.fill(0);
    }
}

impl Take {
    pub(super) fn paint(&self, c: &mut Canvas, layout: Layout, at: (i32, i32)) {
        let r = layout.recorder();
        let y = r.y + 23;
        c.shadow(r, 23);
        c.flat(r, 23, 0xe7e8ed);
        c.flat(r.inset(1), 22, 0xffffff);
        let first = r.x + 47;
        let span = r.w - 136;
        for (i, &level) in self.levels.iter().enumerate() {
            let x = first + span * i as i32 / 31;
            let half = 1 + level as i32 / 2;
            let color = if level == 0 { 0xd2d2d4 } else { 0x858587 };
            c.flat(rect(x - 1, y - half, 3, half * 2 + 1), 1, color);
        }
        for i in 0..3 {
            let a = layout.record_button(i);
            let x = a.cx();
            let hot = a.hit(at);
            let shade = match (i == 2, hot) {
                (true, true) => 0x0098e6,
                (true, false) => 0x00a7f3,
                (false, true) => 0xe8e8ea,
                (false, false) => 0xf3f3f4,
            };
            c.flat(a.inset(6), 15, shade);
            match i {
                0 => {
                    c.line((x - 5, y - 5), (x + 5, y + 5), 2, 0x111111);
                    c.line((x + 5, y - 5), (x - 5, y + 5), 2, 0x111111);
                }
                1 => c.flat(
                    rect(x - 5, y - 5, 10, 10),
                    3,
                    if self.samples.is_some() {
                        0xa0a0a2
                    } else {
                        0x101010
                    },
                ),
                _ => {
                    c.line((x, y + 6), (x, y - 6), 2, 0xffffff);
                    c.line((x - 5, y - 1), (x, y - 6), 2, 0xffffff);
                    c.line((x + 5, y - 1), (x, y - 6), 2, 0xffffff);
                }
            }
        }
    }
    fn freeze(&mut self, samples: Vec<i16>) {
        // A síntese final abrange toda a frase, inclusive uma parada antecipada.
        let end = samples.iter().rposition(|&s| s != 0).map_or(1, |i| i + 1);
        for (i, v) in self.levels.iter_mut().enumerate() {
            *v = crate::audio::level(&samples[end * i / 32..end * (i + 1) / 32]);
        }
        self.samples = Some(samples);
        crate::log!("VOZ parada");
    }
}
impl Desktop {
    pub(in crate::desktop) fn listen(&mut self, label: Option<String>) {
        self.motion.cancel();
        let result = self
            .output
            .as_mut()
            .ok_or("Conecte uma entrada de áudio compatível.")
            .and_then(|d| d.listen());
        if let Err(reason) = result {
            self.tools.orbit.notice(reason);
            return;
        }
        self.voice = Some(Take {
            start: ticks(),
            label,
            next: 0,
            levels: [0; 32],
            samples: None,
        });
        crate::log!("VOZ ouvindo");
    }
    pub(super) fn cancel_voice(&mut self) {
        if self.voice.take().is_some() {
            if let Some(card) = self.output.as_mut() {
                card.cancel_listen();
            }
            crate::log!("VOZ cancelada");
        }
    }
    pub(super) fn voice_press(&mut self, p: (i32, i32)) -> bool {
        let l = self.tools.orbit.layout(self.windows.area(Navegador));
        if l.record_button(0).hit(p) {
            self.cancel_voice();
        } else if l.record_button(1).hit(p) {
            self.stop_voice();
        } else if l.record_button(2).hit(p) {
            self.submit_voice();
        } else if !l.recorder().hit(p) {
            self.cancel_voice();
            // O botão do microfone ficou oculto. Um segundo clique
            // no mesmo lugar não pode reiniciar a escuta.
            return l.search().hit(p);
        }
        true
    }
    pub(super) fn voice_poll(&mut self) -> bool {
        let Some(v) = self.voice.as_mut() else {
            return false;
        };
        if v.samples.is_some() {
            return false;
        }
        if ticks().wrapping_sub(v.start) > self.interval.saturating_mul(9) {
            self.cancel_voice();
            self.tools
                .orbit
                .notice("A entrada de áudio não respondeu a tempo.");
            return true;
        }
        let Some(card) = self.output.as_mut().filter(|d| d.hearing()) else {
            self.cancel_voice();
            self.tools.orbit.notice("Sem entrada de áudio.");
            return true;
        };
        let change = card.peaks(&mut v.next, &mut v.levels);
        match card.capture() {
            Ok(None) => return change,
            Err(e) => {
                self.cancel_voice();
                self.tools.orbit.notice(e);
            }
            Ok(Some(samples)) => v.freeze(samples),
        }
        true
    }
    pub(super) fn stop_voice(&mut self) {
        let Some(v) = self.voice.as_mut() else { return };
        if v.samples.is_some() {
            return;
        }
        match self
            .output
            .as_mut()
            .ok_or("Sem entrada de áudio.")
            .and_then(|c| c.stop_listen())
        {
            Ok(Some(samples)) => v.freeze(samples),
            result => {
                self.cancel_voice();
                self.tools
                    .orbit
                    .notice(result.err().unwrap_or("Sem entrada de áudio."));
            }
        }
    }
    pub(super) fn submit_voice(&mut self) {
        self.stop_voice();
        let Some(mut v) = self.voice.take() else {
            return;
        };
        let Some(samples) = v.samples.as_ref() else {
            return;
        };
        let t = &mut self.tools;
        if let Some(label) = v.label.take() {
            let result = t.orbit.vocabulary.teach(label, samples);
            t.orbit.notice(
                result
                    .err()
                    .unwrap_or("Pesquisa por voz salva neste espaço."),
            );
        } else {
            match t.orbit.vocabulary.recognize(samples) {
                Ok(found) if found.review => {
                    t.orbit.search = t.web.review_text(found.text);
                    if t.orbit.search {
                        crate::log!("VOZ revisar");
                    } else {
                        t.orbit.notice("Confira a pesquisa.");
                    }
                }
                Ok(found) => {
                    if t.web.submit_text(found.text) {
                        crate::log!("VOZ preenchida");
                        self.browser_ready();
                    } else {
                        t.orbit.notice("Pesquisa longa demais.");
                    }
                }
                Err(e) => {
                    t.orbit.notice(e);
                    crate::log!("VOZ sem resultado");
                }
            }
        }
    }
}
