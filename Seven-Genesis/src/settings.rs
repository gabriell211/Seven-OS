//! Configurações. A geometria compartilhada evita áreas de clique invisíveis.
#![forbid(unsafe_code)]
use super::*;
use crate::personal::Look;

pub const NAMES: [&str; 10] = [
    "Visão geral",
    "Sistema",
    "Rede e Bluetooth",
    "Dispositivos",
    "Aparência",
    "Espaços",
    "Aplicativos",
    "Acessibilidade",
    "Privacidade e segurança",
    "Atualizações",
];
pub const COLORS: [u32; 7] = [
    0x087aff, 0x8a57f6, 0xe74092, 0xff812c, 0x23bf60, 0x0dcbe4, 0xffbc28,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjustment {
    Brightness,
    Volume,
    Glass,
}
#[derive(Default)]
pub struct Config {
    pub(super) people: super::user_panel::Manager,
    pub page: usize,
    pub editing: bool,
    pub rename: crate::personal::DisplayName,
    pub caret: usize,
    pub folder: Text<16>,
    pub start: usize,
    pub notice: &'static str,
    pub query: Text<18>,
    pub writing: bool,
    pub draft: Look,
    pub target: usize,
    pub all: bool,
    pub popup: bool,
    pub saved: bool,
    pub slider: Option<Adjustment>,
    pub volume_preview: Option<u8>,
    pub gallery: bool,
}
#[derive(Clone, Copy)]
pub struct Layout(pub Rect);
impl Layout {
    pub fn side(self) -> i32 {
        (self.0.w * 265 / 970).clamp(172, 265)
    }
    pub fn line(self, i: usize) -> Rect {
        let r = self.0;
        let step = (r.h - 20 - 188.min(r.h / 3)) / 10;
        rect(
            r.x + 10,
            r.bottom() - 20 - step * (10 - i as i32),
            self.side() - 18,
            step,
        )
    }
    pub fn search(self) -> Rect {
        rect(
            self.0.x + 19,
            self.0.y + if self.0.h < 430 { 43 } else { 73 },
            self.side() - 36,
            32,
        )
    }
    pub fn account(self) -> Rect {
        let r = self.search();
        rect(
            r.x,
            r.bottom() + 6,
            r.w,
            (self.line(0).y - r.bottom() - 13).min(65),
        )
    }
    pub fn block(self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        let r = self.0;
        let dx = |a: i32| r.x + self.side() + (r.w - self.side()) * a / 705;
        let dy = |a: i32| r.y + r.h * a / 568;
        rect(dx(x), dy(y), dx(x + w) - dx(x), dy(y + h) - dy(y))
    }
    pub fn theme(self, i: usize) -> Rect {
        self.block(420 + 89 * i as i32, 124, 89, 36)
    }
    pub fn accent(self, i: usize) -> Rect {
        self.block(417 + 38 * i as i32, 207, 38, 43)
    }
    pub fn paper(self, i: usize) -> Rect {
        self.block(20 + 171 * i as i32, 321, 160, 96)
    }
    pub fn spaces(self) -> Rect {
        self.block(200, 46, 220, 33)
    }
    pub fn choice(self, i: usize) -> Rect {
        self.block(200, 81 + i as i32 * 43, 220, 43)
    }
    pub fn slider(self, home: bool) -> Rect {
        if home {
            self.block(39, 438, 279, 28)
        } else {
            self.block(312, 439, 289, 28)
        }
    }
    pub fn volume(self) -> Rect {
        self.block(372, 438, 277, 28)
    }
    pub fn app(self, i: usize) -> Rect {
        self.block(
            22 + (i as i32 % 2) * 335,
            95 + (i as i32 / 2) * 106,
            325,
            95,
        )
    }
    pub fn person(self, i: usize) -> Rect {
        self.block(22, 99 + i as i32 * 57, 660, 57)
    }
    pub fn people_button(self, i: usize) -> Rect {
        self.block(22 + i as i32 * 167, 480, 158, 45)
    }
    pub fn row(self, i: usize) -> Rect {
        self.block(22, 95 + i as i32 * 67, 660, 59)
    }
}
fn fold(c: char) -> char {
    match c.to_ascii_lowercase() {
        'ã' | 'á' | 'â' => 'a',
        'ê' | 'é' => 'e',
        'ç' => 'c',
        'ó' | 'ô' | 'õ' => 'o',
        'í' => 'i',
        'ú' => 'u',
        v => v,
    }
}
impl Config {
    pub fn entries(&self) -> impl Iterator<Item = usize> + '_ {
        (0..10).filter(|&i| {
            let t = self.query.string();
            NAMES[i].char_indices().any(|(n, _)| {
                NAMES[i][n..]
                    .chars()
                    .map(fold)
                    .take(t.chars().count())
                    .eq(t.chars().map(fold))
            })
        })
    }
    pub fn select(&mut self, index: usize) {
        self.people = Default::default();
        self.editing = false;
        self.notice = "";
        self.start = 0;
        self.page = index;
        self.query = Text::default();
        self.writing = false;
        self.popup = false;
        self.gallery = false;
        crate::log!("CONFIG pagina={index}");
    }
}
impl Desktop {
    pub fn look(&self) -> Look {
        self.user.looks[self.active]
    }
    pub fn light(&self) -> bool {
        self.light_theme(self.look().theme)
    }
    pub fn light_theme(&self, theme: u8) -> bool {
        match theme {
            1 => true,
            2 => false,
            3 => ("07:00".."19:00").contains(&self.clock.hour()),
            _ => self.user.light,
        }
    }
    pub fn dock_y(&self) -> i32 {
        if self.look().raised {
            44
        } else {
            self.bounds().1 - 72
        }
    }
    pub fn tile(&self, a: App) -> Rect {
        let (w, h) = self.bounds();
        a.tile(w, h).offset(0, self.dock_y() - (h - 72))
    }
    pub fn glass(&self, base: u32) -> u32 {
        if self.user.contrast {
            256
        } else {
            (256 - (256 - base) * u32::from(self.look().glass) / 60).max(68)
        }
    }
    pub fn reset_config(&mut self) {
        self.cfg = Config {
            target: self.active,
            draft: self.look(),
            ..Config::default()
        };
    }
    fn commit_look(&mut self) {
        if self.cfg.all {
            self.user.looks.fill(self.cfg.draft);
        } else {
            self.user.looks[self.cfg.target] = self.cfg.draft;
        }
        self.windows.top_dock(self.look().raised);
        self.user.dirty = true;
        self.user.save();
        self.paint_background();
        self.cfg.saved = true;
        crate::log!("AJUSTES estado={}", self.user.settings_status());
        crate::log!(
            "ESTILO espaco={} todos={} fundo={} cor={} tema={} vidro={} superior={}",
            self.cfg.target + 1,
            self.cfg.all,
            self.cfg.draft.paper,
            self.cfg.draft.accent,
            self.cfg.draft.theme,
            self.cfg.draft.glass,
            self.cfg.draft.raised
        );
    }
    pub fn network_details(&self) -> [Line; 3] {
        #[cfg(not(test))]
        if let Some(net) = &self.network {
            return net.details();
        }
        core::array::from_fn(|_| Line::from("Indisponível"))
    }
    fn renew_address(&mut self) {
        self.cfg.notice = "Sem adaptador";
        #[cfg(not(test))]
        if let Some(net) = self.network.as_mut() {
            self.cfg.notice = if net.renew() {
                ""
            } else if net.busy() {
                "Navegador em uso"
            } else {
                "Sem conexão"
            };
        }
    }
    fn begin_edit(&mut self) {
        self.cfg.notice = "";
        self.cfg.writing = false;
        self.cfg.editing = true;
        self.cfg.rename = self.user.name;
        self.cfg.caret = self.cfg.rename.text().len();
        self.cfg.folder = Text::default();
    }
    fn apply_edit(&mut self) {
        if self.cfg.page == 11 {
            match self.shell.fs.add_folder(self.cfg.folder.string()) {
                Err(_) => {
                    self.cfg.notice = "Nome inválido, repetido ou sem espaço";
                    return;
                }
                Ok(()) => {
                    self.cfg.start = (self.shell.fs.root_folders().count() - 1) / 3 * 3;
                    self.cfg.notice = if self.user.has_homes() && !self.user.guest() {
                        "Pasta criada"
                    } else {
                        "Pasta criada nesta sessão"
                    };
                    crate::log!("PASTA criada");
                }
            }
        } else if self.cfg.page == 10 {
            let next = self.cfg.rename.trimmed();
            if !next.complete() {
                self.cfg.notice = "Informe um nome";
                return;
            }
            let old = self.user.name;
            self.user.name = next;
            if self.user.confirm_settings().is_err() {
                self.user.name = old;
                self.cfg.notice = "Não foi possível salvar";
                return;
            }
            self.cfg.notice = "Nome salvo";
            crate::log!("CONTA nome salvo");
        }
        self.cfg.editing = false;
    }
    pub fn config_key(&mut self, key: u8) -> bool {
        if matches!(self.cfg.page, 14..=16) && !self.cfg.writing && self.peripheral_key(key) {
            return true;
        }
        if self.cfg.page == 12 && !self.cfg.writing {
            self.people_key(key);
            return true;
        }
        if self.cfg.editing {
            match key {
                10 | 13 => self.apply_edit(),
                27 => {
                    self.cfg.editing = false;
                    self.cfg.notice = "";
                }
                _ => {
                    self.cfg.notice = "";
                    if self.cfg.page == 11 {
                        self.cfg.folder.push(key);
                    } else {
                        self.cfg.rename.edit(&mut self.cfg.caret, key);
                    }
                }
            }
            return true;
        }
        if self.cfg.writing {
            match key {
                10 | 13 => {
                    let index = self.cfg.entries().next();
                    if let Some(i) = index {
                        self.cfg.select(i);
                    }
                }
                27 => {
                    self.cfg.writing = false;
                    self.cfg.query = Text::default();
                }
                _ => {
                    self.cfg.query.push(key);
                }
            }
            return true;
        }
        if key == 27 && (self.cfg.popup || self.cfg.gallery) {
            self.cfg.popup = false;
            self.cfg.gallery = false;
            return true;
        }
        if self.cfg.page == 0 && self.output.is_some() {
            match key.to_ascii_lowercase() {
                b'm' => {
                    self.toggle_sound();
                    return true;
                }
                b'v' => {
                    self.set_volume(self.volume());
                    return true;
                }
                b'+' | b'=' => {
                    self.set_volume((self.volume() + 5).min(100));
                    return true;
                }
                b'-' => {
                    self.set_volume(self.volume().saturating_sub(5));
                    return true;
                }
                _ => {}
            }
        }
        match key.to_ascii_lowercase() {
            b'p' if self.cfg.page == 3 => {
                self.office.editing = false;
                self.cfg.select(14);
            }
            b'i' if self.cfg.page == 3 => self.cfg.select(13),
            27 | 8 if self.cfg.page == 13 => self.cfg.select(3),
            b'd' if self.cfg.page == 2 => self.renew_address(),
            b'u' => self.cfg.select(10),
            b'g' if self.cfg.page == 10 && self.user.has_homes() => self.open_people(),
            b'p' if self.cfg.page == 10 => self.cfg.select(11),
            b'n' if self.cfg.page == 11 || (self.cfg.page == 10 && self.user.pin.is_some()) => {
                self.begin_edit()
            }
            b't' => self.setting(0),
            b'c' => self.setting(1),
            b'b' => self.setting(2),
            b'r' => self.setting(3),
            b'/' => self.cfg.writing = true,
            b'0'..=b'9' => self.cfg.select((key - b'0') as usize),
            10 | 13 | 0x1c if self.cfg.page == 4 => self.commit_look(),
            _ => return false,
        }
        true
    }
    pub fn volume(&self) -> u8 {
        self.cfg
            .volume_preview
            .unwrap_or_else(|| self.user.effective_volume())
    }
    fn toggle_sound(&mut self) {
        let level = if self.volume() > 0 {
            0
        } else {
            self.audible_level
        };
        self.set_volume(level);
    }
    fn set_volume(&mut self, level: u8) {
        let Some(output) = self.output.as_mut() else {
            return;
        };
        let value = level.min(100);
        if let Err(reason) = output.play(value) {
            self.output = None;
            crate::log!("AUDIO indisponivel {reason}");
            return;
        }
        if value != 0 {
            self.audible_level = value;
        }
        if self.user.volume != Some(value) {
            self.user.volume = Some(value);
            self.user.dirty = true;
            self.user.save();
        }
        crate::log!("VOLUME {value}");
    }
    pub fn adjust(&mut self, x: i32, finish: bool) {
        let Some(kind) = self.cfg.slider else { return };
        let layout = Layout(self.windows.area(Ajustes));
        let r = match kind {
            Adjustment::Volume => layout.volume(),
            _ => layout.slider(kind == Adjustment::Brightness),
        };
        let v = (((x - r.x) * 100 + r.w / 2) / r.w).clamp(0, 100) as u8;
        if kind == Adjustment::Volume {
            self.cfg.volume_preview = (!finish).then_some(v);
            if finish {
                self.set_volume(v);
            }
        } else if kind == Adjustment::Brightness {
            self.user.looks[self.active].brightness = v.max(20);
            if self.cfg.target == self.active {
                self.cfg.draft.brightness = v.max(20);
            }
            self.user.dirty = true;
            if finish {
                self.user.save();
                crate::log!("BRILHO {}", self.look().brightness);
            }
        } else {
            self.cfg.draft.glass = v;
            self.cfg.saved = false;
        }
        if finish {
            self.cfg.slider = None;
        }
    }
    pub fn config_press(&mut self, pt: (i32, i32), sys: &System) {
        let l = Layout(self.windows.area(Ajustes));
        let hit = |r: Rect| r.hit(pt);
        if self.cfg.editing {
            if hit(l.row(1)) {
                self.apply_edit();
            } else if !hit(l.row(0)) {
                self.cfg.editing = false;
                self.cfg.notice = "";
            }
            return;
        }
        self.cfg.writing = hit(l.search());
        if self.cfg.writing {
            return;
        }
        let pick = self
            .cfg
            .entries()
            .enumerate()
            .find(|(n, _)| hit(l.line(*n)))
            .map(|(_, i)| i);
        if let Some(page) = pick {
            self.cfg.select(page);
            return;
        }
        if hit(l.account()) {
            self.cfg.select(10);
            return;
        }
        let page = self.cfg.page;
        if page == 4 && self.cfg.popup {
            if let Some(i) = (0..self.count).find(|&i| hit(l.choice(i))) {
                self.cfg.target = i;
                self.cfg.draft = self.user.looks[i];
                self.cfg.saved = false;
            }
            self.cfg.popup = false;
            return;
        }
        let adjust = match page {
            0 if self.output.is_some() && hit(l.volume().inset(-6)) => Some(Adjustment::Volume),
            0 if hit(l.slider(true).inset(-6)) => Some(Adjustment::Brightness),
            4 if !self.cfg.gallery && hit(l.slider(false).inset(-6)) => Some(Adjustment::Glass),
            _ => None,
        };
        if adjust.is_some() {
            self.cfg.slider = adjust;
            self.adjust(pt.0, false);
            return;
        }
        if page == 12 && self.people_list() {
            if let Some(i) = (0..self.visible_users()).find(|&i| hit(l.person(i))) {
                self.cfg.people.selected = self.visible_user(i);
                self.cfg.notice = "";
            }
            if let Some((_, key)) = (0..4)
                .find(|&i| hit(l.people_button(i)))
                .and_then(|i| self.account_action(i))
            {
                self.people_key(key);
            }
            return;
        }
        let row = (0..6).find(|&i| hit(l.row(i)));
        match page {
            0 => {
                if hit(l.block(56, 211, 155, 32)) || hit(l.block(20, 484, 665, 61)) {
                    self.cfg.select(1);
                } else if hit(l.block(20, 334, 665, 60)) {
                    self.cfg.select(2);
                } else if self.output.is_some() && hit(l.block(353, 405, 52, 37)) {
                    self.toggle_sound();
                } else if hit(l.block(352, 405, 333, 67)) {
                    self.cfg.select(3);
                }
            }
            2 if row == Some(5) => self.renew_address(),
            10 if row == Some(0) && self.user.pin.is_some() => self.begin_edit(),
            12 => {
                if let Some(i) = row {
                    self.people_click(i);
                }
            }
            10 if row == Some(2) && self.user.has_homes() => self.open_people(),
            10 if row == Some(5) => self.cfg.select(11),
            11 if row == Some(0) => self.begin_edit(),
            11 if row == Some(1) => self.cfg.select(10),
            11 if row == Some(5) => {
                self.cfg.start = if self.cfg.start + 3 < self.shell.fs.root_folders().count() {
                    self.cfg.start + 3
                } else {
                    0
                };
            }
            11 => {
                if let Some(i @ 2..=4) = row {
                    let folder = self
                        .shell
                        .fs
                        .root_folders()
                        .nth(self.cfg.start + i - 2)
                        .map(|n| alloc::format!("/{n}"));
                    if let Some(name) = folder {
                        self.tools.files.visit(&name);
                        self.open(Arquivos, sys);
                    }
                }
            }
            10 if matches!(row, Some(3 | 4)) => self.session_action(row == Some(4)),
            1 if row == Some(2) => self.setting(3),
            3 if row == Some(2) => {
                self.office.editing = false;
                self.cfg.select(14);
            }
            14..=16 => {
                let key = if hit(l.block(22, 502, 290, 43)) {
                    Some(27)
                } else if page == 14 {
                    match row {
                        Some(0) if self.office.waiting => Some(b'x'),
                        Some(0) if self.office.editing && pt.0 > l.row(0).right() - 114 => Some(13),
                        Some(0) if self.office.editing => None,
                        Some(0) => Some(b'a'),
                        Some(i) if !self.office.editing => Some(b'0' + i as u8),
                        _ => None,
                    }
                } else if page == 16 {
                    if self.office.removing && row == Some(5) {
                        Some(13)
                    } else {
                        row.map(|i| b"mptsxr"[i])
                    }
                } else if hit(l.block(425, 290, 246, 50)) {
                    Some(b'd')
                } else if hit(l.block(425, 356, 246, 50)) {
                    Some(b'x')
                } else {
                    None
                };
                if let Some(k) = key {
                    self.peripheral_key(k);
                }
            }
            3 if row == Some(5) => self.cfg.select(13),
            13 if hit(l.block(22, 502, 290, 43)) => self.cfg.select(3),
            3 if row == Some(0) => self.setting(2),
            3 if row == Some(4) && self.output.is_some() => self.set_volume(self.volume()),
            4 => {
                self.cfg.saved = false;
                if self.cfg.gallery {
                    if let Some(i) = (0..4)
                        .find(|&i| hit(l.block(20 + (i % 2) * 338, 95 + (i / 2) * 222, 325, 208)))
                    {
                        self.cfg.draft.paper = i as u8;
                        self.cfg.gallery = false;
                    }
                    return;
                }
                if hit(l.spaces()) {
                    self.cfg.popup = true;
                    return;
                }
                if hit(l.block(588, 280, 110, 39)) {
                    self.cfg.gallery = true;
                    return;
                }
                if let Some(i) = (0..3).find(|&i| hit(l.theme(i))) {
                    self.cfg.draft.theme = [1, 2, 3][i];
                }
                if let Some(i) = (0..7).find(|&i| hit(l.accent(i))) {
                    self.cfg.draft.accent = i as u8;
                }
                if let Some(i) = (0..4).find(|&i| hit(l.paper(i))) {
                    self.cfg.draft.paper = i as u8;
                }
                if hit(l.block(550, 473, 137, 40)) {
                    self.cfg.draft.raised = !self.cfg.draft.raised;
                }
                if hit(l.block(20, 523, 340, 39)) {
                    self.cfg.all = !self.cfg.all;
                }
                if hit(l.block(517, 523, 171, 39)) {
                    self.commit_look();
                }
            }
            5 if row.is_some_and(|i| i < self.count) => self.switch(row.unwrap(), sys),
            6 => {
                if let Some(i) = (0..DOCK.len()).find(|&i| hit(l.app(i))) {
                    self.open(DOCK[i], sys);
                }
            }
            7 if row == Some(0) => self.setting(1),
            7 if row == Some(1) => self.setting(3),
            7 if row == Some(2) => self.setting(0),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sem_saida_nao_grava_volume_nem_altera_o_brilho() {
        let board = crate::apps::Board::default();
        let sys = System {
            board: &board,
            firmware: "BIOS",
            pool: 65536,
            virtio: false,
            edu: false,
        };
        let mut desk = Desktop::new(1024, 768, u64::MAX, Personal::default());
        desk.key(0x16, &sys);
        let area = Layout(desk.windows.area(Ajustes)).volume();
        assert_eq!((area.x, area.right(), area.y + area.h / 2), (664, 941, 534));
        for key in b"v+-m" {
            assert!(!desk.config_key(*key));
        }
        desk.config_press((775, 534), &sys);
        assert_eq!(desk.cfg.page, 3);
        assert!(desk.cfg.slider.is_none() && desk.user.volume.is_none());
        assert_eq!(desk.look().brightness, 100);
        assert!(!desk.user.dirty);
    }
    #[test]
    fn painel_compartilha_geometria_e_salva_so_no_destino() {
        let board = crate::apps::Board::default();
        let sys = System {
            board: &board,
            firmware: "BIOS",
            pool: 65536,
            virtio: false,
            edu: false,
        };
        let mut desk = Desktop::new(1280, 720, u64::MAX, Personal::default());
        desk.key(0x16, &sys);
        let frame = desk.windows.area(Ajustes);
        assert_eq!((frame.x, frame.y, frame.w, frame.h), (155, 58, 970, 568));
        let layout = Layout(frame);
        let click = |desk: &mut Desktop, r: Rect| desk.config_press((r.cx(), r.y + r.h / 2), &sys);
        click(&mut desk, layout.line(4));
        // Um único evento só pode atuar na superfície visível no início do clique.
        click(&mut desk, layout.block(591, 287, 102, 29));
        assert!(desk.cfg.gallery);
        assert_eq!(desk.cfg.draft.paper, 0);
        click(&mut desk, layout.block(358, 317, 325, 208));
        assert!(!desk.cfg.gallery);
        assert_eq!(desk.cfg.draft.paper, 3);
        click(&mut desk, layout.spaces());
        click(&mut desk, layout.choice(2));
        click(&mut desk, layout.paper(3));
        click(&mut desk, layout.accent(5));
        click(&mut desk, layout.theme(2));
        click(&mut desk, layout.block(557, 479, 118, 29));
        assert_eq!(desk.user.looks, [Look::default(); 5]);
        desk.key(0x1c, &sys);
        assert_eq!(
            desk.user.looks[2],
            Look {
                paper: 3,
                theme: 3,
                accent: 5,
                raised: true,
                ..Look::default()
            }
        );
        assert_eq!(desk.look(), Look::default());
        desk.switch(2, &sys);
        desk.open(Ajustes, &sys);
        let r = desk.windows.area(Ajustes);
        assert!(r.y > desk.dock_y() + 58 && r.bottom() < 720);
        desk.windows.start(Ajustes, r.x + 2, r.y + 3);
        desk.windows.motion(4, 5, false);
        assert!(desk.windows.area(Ajustes).y > desk.dock_y() + 58);
        desk.key(b'/', &sys);
        for k in b"aparencia" {
            desk.key(*k, &sys);
        }
        desk.key(10, &sys);
        assert_eq!(desk.cfg.page, 4);
    }
    #[test]
    fn ajustes_em_todos_os_tamanhos_sem_exceder_o_quadro() {
        let board = crate::apps::Board::default();
        let sys = System {
            board: &board,
            firmware: "BIOS",
            pool: 65536,
            virtio: false,
            edu: false,
        };
        for (w, h) in [(640, 480), (800, 600), (1280, 720)] {
            let mut desk = Desktop::new(w, h, u64::MAX, Personal::default());
            let mut pixels = vec![0xabcdef01; (w + 3) * (h + 1)];
            desk.open(Ajustes, &sys);
            let l = Layout(desk.windows.area(Ajustes));
            assert!(l.side() >= 172 && l.search().bottom() <= l.line(0).y);
            for i in 0..=10 {
                desk.cfg.select(i);
                desk.render(&mut pixels, w + 3, &sys);
            }
            desk.cfg.select(4);
            desk.cfg.gallery = true;
            desk.render(&mut pixels, w + 3, &sys);
            assert!(pixels
                .chunks(w + 3)
                .all(|row| row[w..].iter().all(|x| *x == 0xabcdef01)));
            assert!(pixels[(w + 3) * h..].iter().all(|x| *x == 0xabcdef01));
        }
    }
}
