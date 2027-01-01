//! A instalação é exclusiva de um destino de laboratório preparado no host.
//! Não enumera discos físicos. O conteúdo do módulo vem da própria mídia.
#![forbid(unsafe_code)]
use crate::{
    canvas::{rect, Rect},
    install_media::Image,
    personal::Personal,
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Phase {
    #[default]
    Off,
    Menu,
    Recovery,
    Unavailable,
    Destination,
    Selected,
    Choose,
    Confirm,
    Busy,
    Success,
    Refused,
}
use Phase::*;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Progress {
    pub pass: u8,
    pub percent: u8,
}
impl Progress {
    pub fn label(self) -> &'static str {
        match self.pass {
            1 => "Conferindo o espaço de destino",
            2 => "Copiando o sistema",
            _ => "Verificando a cópia",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popover {
    Power,
    Access,
    Language,
}
pub const TOOLS: [Popover; 3] = [Popover::Power, Popover::Access, Popover::Language];

#[derive(Default, Clone, Copy)]
pub struct Installer {
    pub opening: Option<(u64, u32)>,
    pub popover: Option<Popover>,
    pub contrast: bool,
    pub large_pointer: bool,
    pub gpt: bool,
    pub ports: [Option<(u8, u8)>; 2],
    pub index: usize,
    pub progress: Option<Progress>,
    pub conflict: bool,
    pub ambiguous: bool,
    pub phase: Phase,
    module: Option<Image<'static>>,
    pub media: Option<Media>,
    pub focus: Option<usize>,
}

#[derive(Clone, Copy)]
pub struct Media {
    pub valid: bool,
    pub ready: bool,
    pub recovered: bool,
    pub compact: bool,
}

pub fn choice(r: Rect, i: usize) -> Rect {
    let h = 2 * r.y + r.h;
    let height = (h * 78 / 1000).clamp(40, 56);
    let width = if i == 0 {
        (h * 514 / 1000).clamp(304, 370)
    } else {
        252
    };
    let cy = h * if i == 0 { 727 } else { 816 } / 1000;
    rect(r.cx() - width / 2, cy - height / 2, width, height)
}

pub fn foot(r: Rect, tool: Popover) -> Rect {
    let (w, h) = (2 * r.cx(), 2 * r.y + r.h);
    let y = if h >= 680 { h - 56 } else { h - 27 };
    match tool {
        Popover::Language => rect(24, y - 20, 242, 40),
        Popover::Access => rect(w - 136, y - 20, 44, 40),
        Popover::Power => rect(w - 76, y - 20, 44, 40),
    }
}
pub fn popup(r: Rect, tool: Popover) -> Rect {
    let w = 2 * r.cx();
    let x = match tool {
        Popover::Language => 24,
        Popover::Access => w - 362,
        Popover::Power => w - 270,
    };
    rect(x, foot(r, tool).y - 117, 246, 108)
}
pub fn item(r: Rect, tool: Popover, i: i32) -> Rect {
    let panel = popup(r, tool);
    rect(panel.x + 6, panel.y + 7 + i * 48, panel.w - 12, 46)
}

pub fn power(r: Rect, restart: bool) -> Rect {
    rect(
        r.cx() + if restart { -151 } else { 7 },
        r.bottom() - 66,
        144,
        41,
    )
}

pub fn compact_buttons(r: Rect) -> Rect {
    rect(r.x, r.y - 70, r.w, r.h)
}

fn power_request(restart: bool) {
    if restart {
        crate::log!("INSTALADOR reiniciar");
        #[cfg(not(test))]
        crate::power::restart();
    } else {
        crate::log!("INSTALADOR desligar");
        #[cfg(not(test))]
        crate::power::off();
    }
}
pub fn bounds(w: i32, h: i32) -> Rect {
    rect(w / 2 - 276, h / 2 - 172, 552, 344)
}
// O painel gráfico mantém a mesma posição em todas as etapas de formatação.
// O desenho, a navegação por Tab e os cliques usam o mesmo retângulo.
fn wide(r: Rect) -> bool {
    r.h > 344
}
pub fn action(r: Rect) -> Rect {
    if wide(r) {
        rect(r.right() - 309, r.bottom() - 76, 277, 48)
    } else {
        rect(r.right() - 193, r.bottom() - 68, 165, 43)
    }
}
pub fn cancel(r: Rect) -> Rect {
    if wide(r) {
        rect(r.x + 32, r.bottom() - 76, 108, 46)
    } else {
        rect(r.x + 28, r.bottom() - 68, 190, 43)
    }
}
pub fn check(r: Rect) -> Rect {
    if wide(r) {
        rect(r.x + 51, r.bottom() - 151, r.w - 102, 42)
    } else {
        rect(r.x + 29, r.y + 211, r.w - 58, 42)
    }
}
pub fn destination(r: Rect) -> Rect {
    rect(r.x + 40, r.y + r.h / 2 - 72, r.w - 80, 122)
}
pub fn back(r: Rect) -> Rect {
    rect(r.x + 149, action(r).y, 106, action(r).h)
}
impl Installer {
    pub fn panel(&self, w: i32, h: i32) -> Rect {
        if self.media.is_none()
            || w < 640
            || h < 480
            || matches!(self.phase, Off | Menu | Recovery | Unavailable)
        {
            return bounds(w, h);
        }
        let width = (w - 32).min(if w >= 1200 { 790 } else { 864 });
        let height = (h - 24).min(if w >= 1200 { 512 } else { 492 });
        rect((w - width) / 2, (h - height) / 2, width, height)
    }
    pub fn tile(&self, r: Rect, i: usize) -> Rect {
        if self.ports[1].is_none() {
            return destination(r);
        }
        let step = if r.h < 480 { 108 } else { 122 };
        let cy = r.y + r.h / 2 - 2 + if i == 0 { -step / 2 } else { step / 2 };
        rect(r.x + 40, cy - (step - 16) / 2, r.w - 80, step - 16)
    }
    pub fn finish_opening(&mut self) {
        if self.opening.take().is_some() {
            crate::log!("INSTALADOR abertura=pronta");
        }
    }
    pub fn has_footer(&self, r: Rect) -> bool {
        self.media.is_some_and(|m| !m.compact)
            && !matches!(self.phase, Off | Busy | Success)
            && (r.y >= 53 || self.phase == Menu)
    }
    fn tools(&mut self, r: Rect, pos: (i32, i32)) -> bool {
        if !self.has_footer(r) {
            return false;
        }
        if let Some(which) = TOOLS.into_iter().find(|&tool| foot(r, tool).hit(pos)) {
            self.popover = if self.popover == Some(which) {
                None
            } else {
                Some(which)
            };
            crate::log!("INSTALADOR painel={:?}", which);
            return true;
        }
        let Some(tool) = self.popover.take() else {
            return false;
        };
        for i in 0..2 {
            if !item(r, tool, i).hit(pos) {
                continue;
            }
            match tool {
                Popover::Power => power_request(i == 0),
                Popover::Access => {
                    let flag = if i == 0 {
                        &mut self.contrast
                    } else {
                        &mut self.large_pointer
                    };
                    *flag = !*flag;
                    self.popover = Some(tool);
                    crate::log!("INSTALADOR acesso={} ativo={}", i, flag);
                }
                Popover::Language => (),
            }
            break;
        }
        true
    }
    fn select(&mut self, phase: Phase) {
        self.phase = phase;
        self.focus = None;
        crate::log!("INSTALADOR {:?}", phase);
    }

    pub fn lock(
        &mut self,
        module: Option<Image<'static>>,
        ready: bool,
        recovered: bool,
        compact: bool,
    ) {
        self.media = Some(Media {
            valid: module.is_some(),
            ready,
            recovered,
            compact,
        });
        self.module = module;
        self.select(Menu);
    }

    // Ordem de navegação pelo teclado. A troca de página não deixa nenhuma
    // ação pré-selecionada, mesmo ao manter Enter pressionado.
    fn targets(&self, r: Rect) -> [Option<Rect>; 7] {
        let mut result = [None; 7];
        if let Some(tool) = self.popover {
            result[0] = Some(item(r, tool, 0));
            if tool != Popover::Language {
                result[1] = Some(item(r, tool, 1));
            }
        } else {
            let mut n = 0;
            for target in self.controls(r).into_iter().flatten() {
                result[n] = Some(target);
                n += 1;
            }
            if self.has_footer(r) {
                for tool in TOOLS {
                    result[n] = Some(foot(r, tool));
                    n += 1;
                }
            }
        }
        result
    }

    fn controls(&self, r: Rect) -> [Option<Rect>; 4] {
        if self.media.is_some_and(|m| m.compact) {
            let base = compact_buttons(r);
            return [
                Some(power(base, true)),
                Some(power(base, false)),
                None,
                None,
            ];
        }
        match self.phase {
            Menu => [Some(choice(r, 0)), Some(choice(r, 1)), None, None],
            Destination | Selected => [
                Some(self.tile(r, 0)),
                self.ports[1].map(|_| self.tile(r, 1)),
                (self.phase == Selected).then_some(action(r)),
                Some(cancel(r)),
            ],
            Choose | Confirm if self.media.is_some() => [
                Some(check(r)),
                Some(cancel(r)),
                Some(back(r)),
                (self.phase == Confirm).then_some(action(r)),
            ],
            Choose | Confirm => [
                Some(check(r)),
                Some(cancel(r)),
                (self.phase == Confirm).then_some(action(r)),
                None,
            ],
            Recovery if self.gpt && self.media.is_some_and(|m| m.ready && m.valid) => {
                [Some(action(r)), Some(cancel(r)), None, None]
            }
            Recovery | Refused | Unavailable => [Some(action(r)), None, None, None],
            Success => [Some(cancel(r)), Some(action(r)), None, None],
            Busy | Off => [None; 4],
        }
    }

    pub fn focused(&self, r: Rect) -> Option<Rect> {
        self.targets(r).get(self.focus?).copied().flatten()
    }

    pub fn key(&mut self, r: Rect, key: u8) {
        self.finish_opening();
        match key {
            27 => self.dismiss(),
            9 => {
                let n = self.targets(r).iter().flatten().count();
                if n > 0 {
                    self.focus = Some(self.focus.map_or(0, |i| (i + 1) % n));
                }
            }
            10 | 13 | 32 => {
                if let Some(rect) = self.focused(r) {
                    self.press(r, (rect.cx(), rect.y + rect.h / 2));
                }
            }
            _ => (),
        }
    }

    pub fn start(&mut self, module: Option<Image<'static>>) {
        if self.media.is_some() {
            return;
        }
        self.phase = if module.is_some() { Choose } else { Refused };
        self.module = module;
        crate::log!("INSTALADOR {:?}", self.phase);
    }
    pub fn dismiss(&mut self) {
        self.focus = None;
        if self.popover.take().is_some() {
            return;
        }
        if self.media.is_some() {
            match self.phase {
                Menu | Busy | Success => (),
                Choose | Confirm => self.select(Selected),
                _ => self.select(Menu),
            }
        } else if self.phase != Busy {
            self.phase = Off;
            self.module = None;
            crate::log!("INSTALADOR fechado");
        }
    }
    pub fn press(&mut self, r: Rect, pos: (i32, i32)) {
        self.focus = None;
        if self.opening.is_some() {
            self.finish_opening();
            return;
        }
        if self.tools(r, pos) {
            return;
        }
        if let Some(media) = self.media {
            if self.phase == Menu {
                let base = if media.compact { compact_buttons(r) } else { r };
                if media.compact && power(base, true).hit(pos) {
                    power_request(true);
                } else if media.compact && power(base, false).hit(pos) {
                    power_request(false);
                } else if !media.compact && choice(r, 0).hit(pos) {
                    self.index = 0;
                    self.select(if self.module.is_none() || !media.ready {
                        Unavailable
                    } else {
                        Destination
                    });
                } else if !media.compact && choice(r, 1).hit(pos) {
                    self.select(Recovery);
                    crate::log!(
                        "RECUPERACAO midia={} destino={} sistema={}",
                        media.valid,
                        media.ready,
                        media.recovered
                    );
                }
                return;
            }
            if self.phase == Success {
                if action(r).hit(pos) {
                    power_request(true);
                } else if cancel(r).hit(pos) {
                    power_request(false);
                }
                return;
            }
        }
        match self.phase {
            Recovery
                if self.gpt
                    && self.media.is_some_and(|m| m.ready && m.valid)
                    && cancel(r).hit(pos) =>
            {
                self.select(Destination)
            }
            Recovery | Unavailable if action(r).hit(pos) => self.dismiss(),
            Destination | Selected if cancel(r).hit(pos) => self.dismiss(),
            Destination | Selected
                if self.tile(r, 0).hit(pos)
                    || self.ports[1].is_some() && self.tile(r, 1).hit(pos) =>
            {
                self.index = usize::from(!self.tile(r, 0).hit(pos));
                crate::log!("INSTALADOR destino={}", self.index);
                self.select(Selected);
            }
            Selected if action(r).hit(pos) => self.select(Choose),
            Choose | Confirm if self.media.is_some() && back(r).hit(pos) => self.dismiss(),
            Choose | Confirm if self.media.is_some() && cancel(r).hit(pos) => self.select(Menu),
            Choose | Confirm if cancel(r).hit(pos) => self.dismiss(),
            Choose | Confirm if check(r).hit(pos) => {
                self.phase = if self.phase == Confirm {
                    Choose
                } else {
                    Confirm
                };
                crate::log!("INSTALADOR {:?}", self.phase);
            }
            Confirm if action(r).hit(pos) => self.phase = Busy,
            Success | Refused if action(r).hit(pos) => self.dismiss(),
            _ => {}
        }
    }
    pub fn run(&mut self, user: &mut Personal, paint: &mut dyn FnMut(Progress)) -> bool {
        if self.phase != Busy {
            return false;
        }
        crate::log!("INSTALADOR verificando");
        let result = self
            .module
            .ok_or("Modulo de instalacao invalido")
            .and_then(|bytes| {
                user.install(
                    self.index,
                    self.ports.get(self.index).copied().flatten(),
                    bytes,
                    paint,
                )
            });
        self.conflict = result == Err(crate::store::CONFLICT);
        self.phase = match result {
            Ok(()) => {
                crate::log!("INSTALADOR concluido");
                Success
            }
            Err(e) => {
                crate::log!("INSTALADOR recusado {e}");
                Refused
            }
        };
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sem_midia_nao_aceita_confirmacao() {
        let r = bounds(800, 600);
        let mut f = Installer::default();
        f.start(None);
        assert_eq!(f.phase, Refused);
        f.press(r, (check(r).x, check(r).y));
        assert_eq!(f.phase, Refused);
        f.press(r, (action(r).x, action(r).y));
        assert_eq!(f.phase, Off);
        assert!(!f.run(&mut Personal::default(), &mut |_| {}));
    }

    #[test]
    fn clique_simples_e_repetido_nao_instala() {
        let r = bounds(800, 600);
        let mut f = Installer::default();
        f.start(Some(crate::install_media::tests::media()));
        assert_eq!(f.phase, Choose);
        let button = action(r);
        for _ in 0..3 {
            f.press(r, (button.x, button.y));
        }
        assert_eq!(f.phase, Choose);
        let flag = check(r);
        f.press(r, (flag.x, flag.y));
        assert_eq!(f.phase, Confirm);
        f.press(r, (flag.x, flag.y));
        assert_eq!(f.phase, Choose);
        f.press(r, (flag.x, flag.y));
        f.press(r, (button.x, button.y));
        assert_eq!(f.phase, Busy);
        assert!(f.run(&mut Personal::default(), &mut |_| {}));
        assert_eq!(f.phase, Refused);
        assert!(!f.run(&mut Personal::default(), &mut |_| {}));
        f.dismiss();
        assert_eq!(f.phase, Off);
    }
    fn center(r: Rect) -> (i32, i32) {
        (r.cx(), r.y + r.h / 2)
    }

    #[test]
    fn painel_de_disco_cabe_e_preserva_controles_separados() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768), (1366, 768)] {
            let mut f = Installer {
                gpt: true,
                media: Some(Media {
                    valid: true,
                    ready: true,
                    compact: false,
                    recovered: false,
                }),
                phase: Destination,
                ports: [Some((1, 0)), Some((2, 0))],
                ..Default::default()
            };
            let r = f.panel(w, h);
            assert!(r.x >= 16 && r.w >= 608 && r.y >= 12 && r.bottom() <= h - 12);
            for stage in [
                Destination,
                Selected,
                Choose,
                Confirm,
                Busy,
                Success,
                Refused,
            ] {
                f.phase = stage;
                assert_eq!(r, f.panel(w, h));
                let targets = f.controls(r);
                for a in targets.into_iter().flatten() {
                    assert!(
                        r.hit((a.x, a.y)) && a.right() <= r.right() && a.bottom() <= r.bottom()
                    );
                    for b in targets.into_iter().flatten().filter(|&b| b != a) {
                        assert!(
                            b.x >= a.right()
                                || b.right() <= a.x
                                || b.y >= a.bottom()
                                || b.bottom() <= a.y
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn gpt_do_destino_a_confirmacao_sem_etapa_intermediaria() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768), (1366, 768)] {
            let r = bounds(w, h);
            let mut f = Installer {
                gpt: true,
                ..Default::default()
            };
            f.lock(
                Some(crate::install_media::tests::media()),
                true,
                false,
                false,
            );
            f.press(r, center(choice(r, 0)));
            let r = f.panel(w, h);
            for _ in 0..3 {
                f.press(r, center(action(r)));
            }
            assert_eq!(f.phase, Destination);
            f.press(r, center(destination(r)));
            assert_eq!(f.phase, Selected);
            f.press(r, center(action(r)));
            assert_eq!(f.phase, Choose);
            f.press(r, center(back(r)));
            assert_eq!(f.phase, Selected);
            for _ in 0..5 {
                f.press(r, center(action(r)));
            }
            assert_eq!(f.phase, Choose);
            assert!(!f.run(&mut Personal::default(), &mut |_| {}));
            f.press(r, center(check(r)));
            assert_eq!(f.phase, Confirm);
            f.press(r, center(back(r)));
            assert_eq!(f.phase, Selected);
            f.press(r, center(action(r)));
            assert_eq!(f.phase, Choose);
            f.press(r, center(check(r)));
            f.press(r, center(cancel(r)));
            assert_eq!(f.phase, Menu);
            assert!(!f.run(&mut Personal::default(), &mut |_| {}));
        }
    }

    #[test]
    fn gpt_teclado_volta_um_passo_e_remove_autorizacao() {
        let r = bounds(1024, 768);
        let mut f = Installer {
            gpt: true,
            ..Default::default()
        };
        f.lock(
            Some(crate::install_media::tests::media()),
            true,
            false,
            false,
        );
        for (tabs, phase) in [(1, Destination), (1, Selected), (2, Choose), (1, Confirm)] {
            for _ in 0..tabs {
                f.key(r, 9);
            }
            f.key(r, 13);
            f.key(r, 13);
            assert_eq!(f.phase, phase);
            assert_eq!(f.focus, None);
        }
        f.key(r, 27);
        assert_eq!(f.phase, Selected);
        f.key(r, 9);
        f.key(r, 9);
        f.key(r, 13);
        assert_eq!(f.phase, Choose);
        for phase in [Selected, Menu] {
            f.key(r, 27);
            assert_eq!(f.phase, phase);
        }
        assert!(!f.run(&mut Personal::default(), &mut |_| {}));
    }

    #[test]
    fn iso_bloqueia_esc_e_so_instala_com_destino_e_imagem() {
        let r = bounds(1024, 768);
        let valid = crate::install_media::tests::media();
        for (module, ready) in [(None, false), (None, true), (Some(valid), false)] {
            let mut f = Installer::default();
            f.lock(module, ready, false, false);
            f.dismiss();
            assert_eq!(f.phase, Menu);
            f.press(r, center(choice(r, 0)));
            assert_eq!(f.phase, Unavailable);
            f.press(r, center(check(r)));
            f.press(r, center(action(r)));
            assert_eq!(f.phase, Menu);
            assert!(!f.run(&mut Personal::default(), &mut |_| {}));
            f.key(r, 9);
            f.key(r, 9);
            f.key(r, 13);
            assert_eq!(f.phase, Recovery);
            f.key(r, 27);
            f.key(r, 27);
            assert_eq!(f.phase, Menu);
        }
    }

    #[test]
    fn teclado_cancela_confirmacao_e_bloqueia_repeticao() {
        let r = bounds(1024, 768);
        let mut f = Installer::default();
        f.lock(
            Some(crate::install_media::tests::media()),
            true,
            false,
            false,
        );
        f.key(r, 9);
        for _ in 0..4 {
            f.key(r, 13);
        }
        assert_eq!(f.phase, Destination);
        let r = f.panel(1024, 768);
        f.press(r, center(destination(r)));
        f.press(r, center(action(r)));
        assert_eq!(f.phase, Choose);
        f.key(r, 9);
        f.key(r, 32);
        assert_eq!(f.phase, Confirm);
        f.key(r, 27);
        assert_eq!(f.phase, Selected);
        f.press(r, center(action(r)));
        assert_eq!(f.phase, Choose);
        f.press(r, center(check(r)));
        for _ in 0..4 {
            f.key(r, 9);
        }
        f.key(r, 13);
        assert_eq!(f.phase, Busy);
        f.dismiss();
        assert_eq!(f.phase, Busy);
        assert!(f.run(&mut Personal::default(), &mut |_| {}));
        assert_eq!(f.phase, Refused);
        f.dismiss();
        assert_eq!(f.phase, Menu);
        f.phase = Success;
        f.dismiss();
        assert_eq!(f.phase, Success);
    }
}
