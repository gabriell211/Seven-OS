//! Primeiro início de um Genesis instalado. Os ajustes só são publicados
//! depois da última confirmação e não exigem conexão com serviço externo.
#![forbid(unsafe_code)]
use super::{rect, Desktop, Rect};
use crate::{canvas::Font::Body, personal::DisplayName};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hello,
    Region,
    Pin,
    Unlock,
    Access,
    Theme,
    Review,
}
use Step::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Language,
    Keyboard,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Language,
    Keyboard,
    Power,
}

impl Menu {
    pub fn rows(self) -> usize {
        if self == Self::Language {
            1
        } else {
            2
        }
    }
}

#[derive(Clone, Copy)]
pub struct Wizard {
    pub step: Step,
    pub failed: bool,
    pub field: Field,
    pub pending: DisplayName,
    pub caret: usize,
    pub menu: Option<Menu>,
    pub option: usize,
    pub pin_field: usize,
    pub pin_lengths: [usize; 2],
    pub pin_notice: &'static str,
    pub checking: bool,
}

pub fn card(w: i32, h: i32) -> Rect {
    rect((w - 604) / 2, (h - 440) / 2, 604, 440)
}
pub fn next(r: Rect) -> Rect {
    rect(r.right() - 183, r.bottom() - 72, 149, 44)
}
pub fn back(r: Rect) -> Rect {
    rect(r.x + 34, r.bottom() - 72, 112, 44)
}
pub fn choice(r: Rect, n: i32) -> Rect {
    rect(r.x + 66, r.y + 179 + n * 72, 472, 62)
}
pub fn theme(r: Rect, n: i32) -> Rect {
    rect(r.x + 48 + n * 174, r.y + 165, 160, 145)
}
pub const THEMES: [u8; 3] = [2, 1, 3];

#[derive(Clone, Copy)]
pub struct Form(pub Rect);
impl Form {
    pub fn new(w: i32, h: i32) -> Self {
        let width = (w - 38).min(790);
        let height = if h >= 568 {
            (h - 144).min(512)
        } else {
            (h - 24).min(430)
        };
        Self(rect((w - width) / 2, (h - height) / 2 - 4, width, height))
    }
    pub fn divider(self) -> i32 {
        self.0.x + self.0.w * 297 / 790
    }
    pub fn field(self, field: Field) -> Rect {
        let r = self.0;
        let left = self.divider() + r.w * 38 / 790;
        let offset = [138, 232, 326][field as usize];
        rect(
            left,
            r.y + r.h * offset / 512,
            r.right() - left - r.w * 35 / 790,
            r.h * 48 / 512,
        )
    }
    pub fn pin(self, index: usize) -> Rect {
        self.field(if index == 0 {
            Field::Keyboard
        } else {
            Field::Name
        })
    }
    pub fn next(self) -> Rect {
        let r = self.0;
        let right = self.field(Field::Name).right();
        rect(
            right - 210,
            r.bottom() - r.h * 86 / 512,
            210,
            r.h * 48 / 512,
        )
    }
    pub fn orb(self) -> Rect {
        let r = self.0;
        let d = (self.divider() - r.x) * 232 / 297;
        rect(
            (r.x + self.divider() - d) / 2,
            r.y + r.h * 236 / 512 - d / 2,
            d,
            d,
        )
    }
    pub fn back(self) -> Rect {
        let n = self.next();
        rect((self.divider() + self.0.x) / 2 - 57, n.y, 114, n.h)
    }
}

pub fn footer(w: i32, h: i32, power: bool) -> Rect {
    let side = if h < 660 { 32 } else { 56 };
    rect(
        w - side - if power { 20 } else { 80 },
        h - side - 20,
        40,
        40,
    )
}
pub fn item(w: i32, h: i32, menu: Menu, index: usize) -> Rect {
    let row = index as i32 * 38;
    let form = Form::new(w, h);
    if menu == Menu::Power {
        let anchor = footer(w, h, true);
        return rect(anchor.right() - 185, anchor.y - 90 + row, 185, 38);
    }
    let field = form.field(if menu == Menu::Language {
        Field::Language
    } else {
        Field::Keyboard
    });
    rect(field.x, field.bottom() + 9 + row, field.w, 38)
}

// Recorte pelo limite entre caracteres. A posição PS/2 usa a mesma
// origem que a renderização, mesmo se o apelido for maior do que o campo.
pub fn visible_start(name: &str, caret: usize, width: i32) -> usize {
    let mut start = 0;
    while start < caret && Body.width(&name[start..caret]) > width {
        start += name[start..].chars().next().unwrap().len_utf8();
    }
    start
}
fn pointer_caret(wizard: Wizard, r: Rect, x: i32) -> usize {
    let text = wizard.pending.text();
    let start = visible_start(text, wizard.caret, r.w - 72);
    let mut left = r.x + 52;
    for (i, ch) in text[start..].char_indices() {
        let advance = Body.width(ch.encode_utf8(&mut [0; 4]));
        if x <= left + advance / 2 || left + advance > r.right() - 20 {
            return start + i;
        }
        left += advance;
    }
    text.len()
}

impl Desktop {
    pub fn welcome(&mut self) {
        self.user.looks.iter_mut().for_each(|l| l.theme = 2);
        self.welcome_stage(Hello);
        self.paint_background();
    }
    pub(super) fn welcome_stage(&mut self, step: Step) {
        self.entry.clear();
        if matches!(step, Hello | Region | Pin | Unlock) {
            self.new_pin = None;
        }
        let pending = self.welcome.map_or(self.user.name, |w| w.pending);
        self.welcome = Some(Wizard {
            step,
            failed: false,
            field: Field::Name,
            pending,
            caret: pending.text().len(),
            menu: None,
            option: 0,
            pin_field: 0,
            pin_lengths: [0; 2],
            pin_notice: "",
            checking: false,
        });
        crate::log!(
            "PRIMEIRO etapa={}",
            match step {
                Hello => "boas-vindas",
                Region => "regiao",
                Pin => "pin",
                Unlock => "desbloqueio",
                Access => "acessibilidade",
                Theme => "aparencia",
                Review => "resumo",
            }
        );
    }
    fn welcome_option(&mut self, step: Step, idx: usize) {
        match step {
            Region => {
                self.user.br = idx == 0;
                crate::log!("PRIMEIRO br={}", self.user.br);
            }
            Access => {
                self.user.contrast = idx != 0;
                crate::log!("PRIMEIRO contraste={}", self.user.contrast);
            }
            Theme => {
                let t = THEMES[idx];
                for look in &mut self.user.looks {
                    look.theme = t;
                }
                self.user.light = t == 1;
                crate::log!("PRIMEIRO tema={t}");
            }
            _ => (),
        }
    }
    fn welcome_open(&mut self, menu: Menu) {
        if let Some(w) = &mut self.welcome {
            w.menu = Some(menu);
            w.option = usize::from(menu == Menu::Keyboard && !self.user.br);
        }
    }
    fn welcome_pick(&mut self, menu: Menu, option: usize) {
        if let Some(w) = &mut self.welcome {
            w.menu = None;
            match menu {
                Menu::Language => w.field = Field::Keyboard,
                Menu::Keyboard => {
                    w.field = Field::Name;
                    self.welcome_option(Region, option);
                }
                Menu::Power =>
                {
                    #[cfg(not(test))]
                    if option == 0 {
                        crate::power::restart()
                    } else {
                        crate::power::off()
                    }
                }
            }
        }
    }
    pub(super) fn welcome_key(&mut self, key: u8) {
        let Some(mut wizard) = self.welcome else {
            return;
        };
        if wizard.checking {
            return;
        }
        let stage = wizard.step;
        if let Some(menu) = wizard.menu {
            match key {
                9 | 0x84 | 0x85 => wizard.option = (wizard.option + 1) % menu.rows(),
                27 => wizard.menu = None,
                10 | 13 | 32 => return self.welcome_pick(menu, wizard.option),
                _ => (),
            }
            self.welcome = Some(wizard);
            return;
        }
        if matches!(stage, Pin | Unlock) {
            if key == 27 && stage == Pin {
                return self.welcome_stage(Region);
            }
            if self.user.blocked || self.limit.waiting() {
                return;
            }
            match key {
                9 if stage == Unlock && !self.shell.fs.prepared && self.user.next_user() => {
                    self.welcome = None;
                    self.welcome_stage(Unlock);
                    self.windows.top_dock(self.look().raised);
                    self.reset_config();
                    self.paint_background();
                    crate::log!("PESSOAS selecao alterada");
                    return;
                }
                9 if stage == Pin => wizard.pin_field ^= 1,
                10 | 13 => return self.welcome_advance(),
                _ if self.entry.edit(wizard.pin_field, key) => {
                    wizard.pin_lengths = self.entry.lengths();
                    wizard.pin_notice = "";
                }
                _ => (),
            }
            self.welcome = Some(wizard);
            return;
        }
        if stage == Region && key != 27 {
            match key {
                9 => {
                    wizard.field = match wizard.field {
                        Field::Language => Field::Keyboard,
                        Field::Keyboard => Field::Name,
                        Field::Name => Field::Language,
                    };
                }
                10 | 13 if wizard.field == Field::Name => return self.welcome_advance(),
                10 | 13 | 32 | 0x84 | 0x85 if wizard.field != Field::Name => {
                    return self.welcome_open(if wizard.field == Field::Keyboard {
                        Menu::Keyboard
                    } else {
                        Menu::Language
                    });
                }
                _ if wizard.field == Field::Name => {
                    wizard.failed =
                        !wizard.pending.edit(&mut wizard.caret, key) && (32..=126).contains(&key);
                }
                _ => (),
            }
            self.welcome = Some(wizard);
            return;
        }
        match key {
            27 => self.welcome_stage(match stage {
                Hello => return,
                Region => Hello,
                Pin => Region,
                Unlock => return,
                Access => Pin,
                Theme => Access,
                Review => Theme,
            }),
            9 | 32 => match stage {
                Access => self.welcome_option(Access, usize::from(!self.user.contrast)),
                Theme => {
                    let idx = THEMES
                        .iter()
                        .position(|&t| t == self.look().theme)
                        .unwrap_or(0);
                    self.welcome_option(Theme, (idx + 1) % 3);
                }
                _ => (),
            },
            10 | 13 => self.welcome_advance(),
            _ => (),
        }
    }
    fn welcome_advance(&mut self) {
        let Some(mut wizard) = self.welcome else {
            return;
        };
        match wizard.step {
            Hello => self.welcome_stage(Region),
            Region => {
                if wizard.pending.complete() {
                    wizard.pending = wizard.pending.trimmed();
                    self.welcome = Some(wizard);
                    self.welcome_stage(Pin);
                } else {
                    wizard.failed = true;
                    wizard.field = Field::Name;
                    self.welcome = Some(wizard);
                }
            }
            Pin | Unlock => {
                if wizard.checking || self.user.blocked || self.limit.waiting() {
                    return;
                }
                if wizard.pin_lengths[0] != 4 {
                    wizard.pin_notice = "Digite os quatro dígitos.";
                    wizard.pin_field = 0;
                } else if wizard.step == Pin && wizard.pin_lengths[1] != 4 {
                    wizard.pin_field = 1;
                    wizard.pin_notice = "Confirme os quatro dígitos.";
                } else if wizard.step == Pin && !self.entry.matches() {
                    self.entry.clear();
                    wizard.pin_lengths = [0; 2];
                    wizard.pin_field = 0;
                    wizard.pin_notice = "Os PINs são diferentes. Tente de novo.";
                } else {
                    wizard.checking = true;
                    wizard.pin_notice = "Verificando…";
                }
                self.welcome = Some(wizard);
            }
            Access => self.welcome_stage(Theme),
            Theme => self.welcome_stage(Review),
            Review => {
                let Some(verifier) = self.new_pin.take() else {
                    return self.welcome_stage(Pin);
                };
                let previous = self.user.name;
                self.user.pin = Some(verifier);
                self.user.name = wizard.pending;
                if let Err(e) = self.user.confirm_settings() {
                    self.user.name = previous;
                    self.new_pin = self.user.pin.take();
                    crate::log!("PRIMEIRO falha={e}");
                    wizard.failed = true;
                    self.welcome = Some(wizard);
                    return;
                }
                crate::log!(
                    "PRIMEIRO salvo br={} contraste={} tema={}",
                    self.user.br,
                    self.user.contrast,
                    self.look().theme
                );
                self.welcome = None;
                self.prepare_home();
                self.reset_config();
                self.paint_background();
            }
        }
    }
    // Repintar a tela antes da derivação do verificador em CPU virtual.
    pub fn finish_pin(&mut self) -> bool {
        let Some(mut wizard) = self.welcome.filter(|w| w.checking) else {
            return false;
        };
        wizard.checking = false;
        if wizard.step == Pin {
            self.new_pin = self.entry.register(&self.user.disk_id, super::ticks());
            if self.new_pin.is_some() {
                self.welcome_stage(Access);
            } else {
                self.welcome_stage(Pin);
            }
            return true;
        }
        let ok = self
            .user
            .pin
            .as_ref()
            .is_some_and(|pin| self.entry.unlock(pin));
        self.entry.clear();
        if ok {
            self.welcome = None;
            self.prepare_home();
            self.limit = Default::default();
            self.last_time = None;
            self.paint_background();
            crate::log!("PRIMEIRO desbloqueado");
        } else {
            self.limit.failed(super::ticks());
            wizard.pin_lengths = [0; 2];
            wizard.pin_notice = if self.limit.waiting() {
                "Aguarde 30 segundos para tentar de novo."
            } else {
                "PIN incorreto. Tente de novo."
            };
            self.welcome = Some(wizard);
            crate::log!("PRIMEIRO pin incorreto");
        }
        true
    }

    pub(super) fn welcome_click(&mut self) {
        let Some(mut wizard) = self.welcome else {
            return;
        };
        let (w, h) = self.bounds();
        if wizard.checking {
            return;
        }
        let r = card(w, h);
        let pos = self.position;
        if wizard.step == Unlock
            && wizard.menu.is_none()
            && !self.shell.fs.prepared
            && self.user.can_switch()
            && Form::new(w, h).field(Field::Name).hit(pos)
        {
            self.welcome_key(9);
            return;
        }
        if let Some(menu) = wizard.menu {
            if let Some(index) = (0..menu.rows()).find(|&i| item(w, h, menu, i).hit(pos)) {
                self.welcome_pick(menu, index);
            } else {
                wizard.menu = None;
                self.welcome = Some(wizard);
            }
            return;
        }
        if h >= 568 {
            if footer(w, h, true).hit(pos) {
                self.welcome_open(Menu::Power);
                return;
            }
            if footer(w, h, false).hit(pos) {
                self.welcome_option(Access, usize::from(!self.user.contrast));
                return;
            }
        }
        if matches!(wizard.step, Region | Pin | Unlock) {
            let form = Form::new(w, h);
            if form.next().hit(pos) {
                self.welcome_advance();
                return;
            }
            if wizard.step != Unlock && form.back().hit(pos) {
                self.welcome_key(27);
                return;
            }
            if wizard.step != Region {
                if wizard.step == Pin {
                    for i in 0..2 {
                        if form.pin(i).hit(pos) {
                            wizard.pin_field = i;
                            self.welcome = Some(wizard);
                        }
                    }
                }
                return;
            }
            for field in [Field::Language, Field::Keyboard, Field::Name] {
                let f = form.field(field);
                if f.hit(pos) {
                    wizard.field = field;
                    if field == Field::Name {
                        wizard.caret = pointer_caret(wizard, f, pos.0);
                    }
                    self.welcome = Some(wizard);
                    if field != Field::Name {
                        self.welcome_open(if field == Field::Keyboard {
                            Menu::Keyboard
                        } else {
                            Menu::Language
                        });
                    }
                    break;
                }
            }
            return;
        }
        if next(r).hit(pos) {
            self.welcome_advance();
            return;
        }
        if wizard.step != Hello && back(r).hit(pos) {
            self.welcome_key(27);
            return;
        }
        if wizard.step == Access {
            for n in 0..2 {
                if choice(r, n).hit(pos) {
                    self.welcome_option(Access, n as usize);
                }
            }
        } else if wizard.step == Theme {
            for n in 0..3 {
                if theme(r, n).hit(pos) {
                    self.welcome_option(Theme, n as usize);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escolha_reversivel_e_sem_publicacao_em_erro() {
        let mut d = Desktop::new(800, 600, 1, Default::default());
        d.welcome();
        d.welcome_key(27);
        assert_eq!(d.welcome.unwrap().step, Hello);
        d.welcome_key(13);
        assert!(d.br());
        let r = card(800, 600);
        let f = Form::new(800, 600);
        let click = |d: &mut Desktop, b: Rect| {
            d.position = (b.cx(), b.y + 10);
            d.welcome_click();
        };
        click(&mut d, f.next());
        assert!(d.welcome.unwrap().failed);
        click(&mut d, f.field(Field::Keyboard));
        click(&mut d, item(800, 600, Menu::Keyboard, 1));
        assert!(!d.br());
        click(&mut d, f.field(Field::Keyboard));
        click(&mut d, item(800, 600, Menu::Keyboard, 0));
        assert!(d.br());
        for ch in " João César ".chars() {
            d.welcome_key(ch as u8);
        }
        click(&mut d, f.next());
        assert_eq!(d.welcome.unwrap().step, Pin);
        d.welcome_key(13);
        assert_eq!(d.welcome.unwrap().step, Pin);
        for &k in b"0012\t0013\r" {
            d.welcome_key(k);
        }
        assert_eq!(d.welcome.unwrap().pin_lengths, [0; 2]);
        assert!(!d.finish_pin());
        for &k in b"0012\t0012\r" {
            d.welcome_key(k);
        }
        assert!(d.finish_pin());
        assert_eq!(d.welcome.unwrap().step, Access);
        d.welcome_key(32);
        assert!(d.user.contrast);
        click(&mut d, back(r));
        assert_eq!(d.welcome.unwrap().pending.text(), "João César");
        assert_eq!(d.welcome.unwrap().step, Pin);
        assert!(d.new_pin.is_none());
        assert_eq!(d.entry.lengths(), [0; 2]);
        for &k in b"0000\r0000\r" {
            d.welcome_key(k);
        }
        assert!(d.finish_pin());
        click(&mut d, next(r));
        d.welcome_key(9);
        assert!(d.light());
        click(&mut d, back(r));
        d.welcome_key(13);
        assert_eq!(d.look().theme, 1);
        click(&mut d, theme(r, 2));
        assert_eq!(d.look().theme, 3);
        click(&mut d, next(r));
        click(&mut d, next(r));
        assert!(d.welcome.unwrap().failed);
        assert_eq!(d.welcome.unwrap().step, Review);
        assert_eq!(d.welcome.unwrap().pending.text(), "João César");
        assert_eq!(d.user.name.text(), "");
    }

    #[test]
    fn menus_e_edicao_em_telas_estreitas() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768), (1280, 720)] {
            let mut d = Desktop::new(w as usize, h as usize, 1, Default::default());
            let f = Form::new(w, h);
            assert!(f.next().y > f.field(Field::Name).bottom());
            assert!(f.orb().bottom() < f.back().y);
            assert!(f.orb().right() < f.divider());
            d.welcome();
            for k in [13, 9, 13, 13, 13, 0x85, 13] {
                d.welcome_key(k);
            }
            assert!(!d.br());
            for k in [9, 9, 13, 0x84, 13] {
                d.welcome_key(k);
            }
            assert!(d.br());
            for _ in 0..24 {
                d.welcome_key(b'W');
            }
            let b = f.field(Field::Name);
            d.position = (b.x + 52, b.y + 8);
            d.welcome_click();
            assert!(d.welcome.unwrap().caret < 24);
            d.welcome_key(8);
            d.welcome_key(0x8b);
            assert!(d.welcome.unwrap().pending.text().len() < 24);
            if h >= 568 {
                let b = footer(w, h, true);
                d.position = (b.cx(), b.y + 10);
                d.welcome_click();
                assert_eq!(d.welcome.unwrap().menu, Some(Menu::Power));
                d.welcome_key(27);
                assert!(d.welcome.unwrap().menu.is_none());
                assert_eq!(d.welcome.unwrap().step, Region);
            }
        }
    }
}
