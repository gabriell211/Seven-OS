//! Estado das janelas e dos utilitários. Sem dependência de dispositivos.
#![forbid(unsafe_code)]
use crate::{
    canvas::{rect, Rect},
    console::Line,
};
use App::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Busca,
    Arquivos,
    Terminal,
    Notas,
    Calculadora,
    Ajustes,
    Navegador,
    Lixeira,
    Site1,
    Site2,
    Site3,
    Site4,
}
// Ordem estável dos comandos F1 a F6, F9 e F10.
pub const DOCK: [App; 8] = [
    Busca,
    Arquivos,
    Terminal,
    Notas,
    Calculadora,
    Ajustes,
    Navegador,
    Lixeira,
];
pub const VISUAL: [App; 8] = [
    Arquivos,
    Navegador,
    Busca,
    Notas,
    Terminal,
    Calculadora,
    Ajustes,
    Lixeira,
];
pub const SITES: [App; 4] = [Site1, Site2, Site3, Site4];
const WINDOW_COUNT: usize = DOCK.len() + SITES.len();

impl App {
    pub fn site_index(self) -> Option<usize> {
        SITES.iter().position(|&app| app == self)
    }
    pub fn name(self) -> &'static str {
        match self {
            Busca => "Busca",
            Arquivos => "Arquivos",
            Terminal => "Terminal",
            Notas => "Notas",
            Calculadora => "Calculadora",
            Ajustes => "Ajustes",
            Navegador => "Seven Orbit",
            Lixeira => "Lixeira",
            Site1 | Site2 | Site3 | Site4 => "Aplicativo da web",
        }
    }
    pub fn tile(self, w: i32, h: i32) -> Rect {
        let Some(i) = VISUAL.iter().position(|&a| a == self) else {
            // Aplicativos da web não ocupam um botão fixo no Dock.
            return Rect::default();
        };
        let offset = if self == Lixeira {
            258
        } else {
            -168 + 58 * i as i32
        };
        rect(w / 2 + offset - 19, h - 63, 38, 38)
    }
    fn initial(self, w: i32, h: i32) -> Rect {
        let (width, height, dx, dy) = match self {
            Busca => (480, 386, 0, -35),
            Arquivos => (722, 432, -58, 11),
            Terminal => (586, 410, -42, 16),
            Notas => (472, 365, -85, 20),
            Calculadora => (294, 384, 190, -5),
            Ajustes => (970, 568, 0, 10),
            Navegador | Site1 | Site2 | Site3 | Site4 => ((w - 160).clamp(900, 1120), 566, 0, 10),
            Lixeira => (616, 452, 0, 6),
        };
        let (width, height) = (width.min(w - 24), height.min(h - 142));
        let mut r = rect(
            (w - width) / 2 + dx,
            (h - height) / 2 + dy - 28,
            width,
            height,
        );
        keep_visible(&mut r, w, h);
        r
    }
}

fn keep_visible(r: &mut Rect, w: i32, h: i32) {
    r.x = r.x.clamp(4, w - 4 - r.w);
    r.y = r.y.clamp(39, h - 94 - r.h);
}
#[derive(Clone, Copy, Default)]
pub struct Window {
    pub visible: bool,
    pub running: bool,
    pub large: bool,
    normal: Rect,
}
impl Window {
    pub fn bounds(self, w: i32, h: i32) -> Rect {
        if self.large {
            rect(4, 39, w - 8, h - 133)
        } else {
            self.normal
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Minimize,
    Maximize,
    Close,
}
pub const CONTROLS: [Control; 3] = [Control::Minimize, Control::Maximize, Control::Close];
impl Control {
    pub fn hit_area(self, app: App, r: Rect) -> Rect {
        self.area(r).offset(0, if app == Navegador { 7 } else { 0 })
    }
    pub fn area(self, r: Rect) -> Rect {
        rect(r.right() - 111 + self as i32 * 34, r.y + 7, 29, 28)
    }
}
pub struct Windows {
    pub stack: [App; WINDOW_COUNT],
    slots: [Window; WINDOW_COUNT],
    drag: Option<(App, i32, i32)>,
    offset: i32,
    w: i32,
    h: i32,
}
impl Windows {
    pub fn new(w: i32, h: i32) -> Self {
        let mut stack = [Busca; WINDOW_COUNT];
        stack[..DOCK.len()].copy_from_slice(&DOCK);
        stack[DOCK.len()..].copy_from_slice(&SITES);
        Self {
            stack,
            slots: [Window::default(); WINDOW_COUNT],
            drag: None,
            offset: 0,
            w,
            h,
        }
    }
    pub fn get(&self, app: App) -> Window {
        self.slots[app as usize]
    }
    pub fn top_dock(&mut self, raised: bool) {
        self.offset = if raised { 72 } else { 0 };
        self.drag = None;
    }
    pub fn area(&self, app: App) -> Rect {
        self.get(app).bounds(self.w, self.h).offset(0, self.offset)
    }
    pub fn top(&self) -> Option<App> {
        self.stack
            .iter()
            .copied()
            .rev()
            .find(|a| self.get(*a).visible)
    }
    pub fn at(&self, p: (i32, i32)) -> Option<App> {
        self.stack
            .iter()
            .copied()
            .rev()
            .find(|a| self.get(*a).visible && self.area(*a).hit(p))
    }
    pub fn open(&mut self, app: App) {
        let slot = &mut self.slots[app as usize];
        if !slot.running {
            slot.normal = app.initial(self.w, self.h);
            slot.running = true;
        }
        slot.visible = true;
        let idx = self.stack.iter().position(|a| *a == app).unwrap();
        self.stack[idx..].rotate_left(1);
        self.drag = None;
    }
    pub fn cycle(&mut self) {
        if let Some(next) = self.stack.iter().copied().find(|a| self.get(*a).running) {
            self.open(next);
        }
    }
    pub fn command(&mut self, app: App, op: Control) {
        self.drag = None;
        let slot = &mut self.slots[app as usize];
        match op {
            Control::Minimize => slot.visible = false,
            Control::Maximize => slot.large = !slot.large,
            Control::Close => *slot = Window::default(),
        }
    }
    pub fn start(&mut self, app: App, x: i32, y: i32) {
        let r = self.area(app);
        if !self.get(app).large {
            self.drag = Some((app, x - r.x, y - r.y));
        }
    }
    pub fn motion(&mut self, x: i32, y: i32, left: bool) {
        if let Some((app, dx, dy)) = self.drag {
            let r = &mut self.slots[app as usize].normal;
            r.x = x - dx;
            r.y = y - dy - self.offset;
            keep_visible(r, self.w, self.h);
        }
        if !left {
            self.drag = None;
        }
    }
}
pub const BUTTONS: [u8; 19] = *b"C<%/789*456-123+S0=";
pub fn button(r: Rect, idx: usize) -> Rect {
    let (col, row) = (idx as i32 % 4, idx as i32 / 4);
    let (w, h) = ((r.w - 26) / 4, (r.h - 124) / 5);
    rect(
        r.x + 16 + col * w,
        r.y + 111 + row * h,
        if idx == 18 { 2 * w - 6 } else { w - 6 },
        h - 6,
    )
}
#[derive(Default)]
pub struct Calculator {
    value: i64,
    acc: i64,
    op: u8,
    fresh: bool,
    error: bool,
}
impl Calculator {
    pub fn display(&self) -> Line {
        if self.error {
            Line::from("Erro")
        } else {
            Line::format(format_args!("{}", self.value))
        }
    }
    pub fn expression(&self) -> Line {
        if self.op == 0 {
            Line::default()
        } else {
            Line::format(format_args!("{} {}", self.acc, self.op as char))
        }
    }
    pub fn key(&mut self, b: u8) {
        if matches!(b, b'c' | b'C') {
            *self = Self::default();
            return;
        }
        if self.error && b.is_ascii_digit() {
            *self = Self::default();
        }
        if self.error {
            return;
        }
        let value = match b {
            b'0'..=b'9' => {
                if self.fresh {
                    self.value = 0;
                    self.fresh = false;
                }
                let digit = (b - b'0') as i64;
                self.value
                    .checked_mul(10)
                    .and_then(|n| n.checked_add(if n < 0 { -digit } else { digit }))
            }
            8 | 127 | b'<' => {
                self.fresh = false;
                Some(self.value / 10)
            }
            b'S' | b's' => {
                self.fresh = false;
                self.value.checked_neg()
            }
            b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | 10 | 13 => {
                let v = if self.fresh && self.op != 0 {
                    Some(self.acc)
                } else {
                    match self.op {
                        b'+' => self.acc.checked_add(self.value),
                        b'-' => self.acc.checked_sub(self.value),
                        b'*' => self.acc.checked_mul(self.value),
                        b'/' => self.acc.checked_div(self.value),
                        b'%' => self.acc.checked_rem(self.value),
                        _ => Some(self.value),
                    }
                };
                self.fresh = true;
                self.op = if matches!(b, b'=' | 10 | 13) { 0 } else { b };
                self.acc = v.unwrap_or(0);
                v
            }
            _ => return,
        };
        if let Some(n) = value.filter(|n| n.unsigned_abs() <= 99_999_999_999) {
            self.value = n;
        } else {
            self.error = true;
        }
    }
}
pub fn search_row(r: Rect, i: usize) -> Rect {
    let h = (r.h - 118) / 6;
    rect(r.x + 18, r.y + 103 + i as i32 * h, r.w - 36, h - 3)
}
pub fn file_row(r: Rect, i: usize) -> Rect {
    rect(r.x + 182, r.y + 95 + i as i32 * 60, r.w - 200, 55)
}
pub fn page_button(r: Rect) -> Rect {
    rect(r.right() - 155, r.bottom() - 54, 135, 35)
}
pub fn print_button(r: Rect) -> Rect {
    rect(r.right() - 216, r.bottom() - 51, 102, 33)
}
pub fn save_button(r: Rect) -> Rect {
    rect(r.right() - 106, r.bottom() - 51, 86, 33)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foco_limites_e_maximizacao() {
        for (w, h) in [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1280, 800),
            (3840, 2160),
        ] {
            let mut manager = Windows::new(w, h);
            for app in manager.stack {
                manager.open(app);
                let r = manager.area(app);
                assert_eq!(manager.at((r.x, r.y)), Some(app));
                manager.start(app, r.x + 2, r.y + 2);
                manager.motion(-999, 9999, false);
                let moved = manager.area(app);
                assert_eq!(moved.bottom(), h - 94);
                assert_eq!(moved.x, 4);
                manager.command(app, Control::Maximize);
                assert_eq!(manager.area(app).w, w - 8);
                manager.command(app, Control::Maximize);
                assert_eq!(manager.area(app), moved);
                manager.command(app, Control::Minimize);
                assert_eq!(manager.top(), None);
            }
            manager.cycle();
            assert_eq!(manager.top(), Some(Busca));
            manager.cycle();
            assert_eq!(manager.top(), Some(Arquivos));
            manager.command(Arquivos, Control::Close);
            assert_eq!(manager.top(), Some(Busca));
        }
    }
    #[test]
    fn sites_tem_janelas_proprias_sem_alterar_o_dock() {
        let mut manager = Windows::new(1024, 768);
        assert_eq!(manager.stack.len(), 12);
        assert_eq!(manager.stack[..DOCK.len()], DOCK);
        for (i, app) in manager.stack.into_iter().enumerate() {
            assert_eq!(app as usize, i);
            assert_eq!(app.site_index(), i.checked_sub(DOCK.len()));
        }
        let normal = rect(62, 83, 900, 566);
        manager.open(Navegador);
        assert_eq!(manager.area(Navegador), normal);
        for app in SITES {
            assert!(!VISUAL.contains(&app));
            assert_eq!(app.tile(1024, 768), Rect::default());
            assert_eq!(app.name(), "Aplicativo da web");
            manager.open(app);
            assert_eq!(manager.area(app), normal);
            assert_eq!(manager.at((512, 384)), Some(app));
            for op in CONTROLS {
                let area = op.area(normal);
                assert_eq!(op.hit_area(app, normal), area);
                assert_eq!(op.hit_area(Navegador, normal), area.offset(0, 7));
            }
        }
        let order = [Navegador, Site1, Site2, Site3, Site4];
        for app in order {
            manager.cycle();
            assert_eq!(manager.top(), Some(app));
        }
        for app in order.into_iter().rev() {
            assert_eq!(manager.at((512, 384)), Some(app));
            manager.command(app, Control::Minimize);
            assert!(manager.get(app).running);
            assert!(!manager.get(app).visible);
        }
        assert_eq!(manager.top(), None);
        assert_eq!(manager.at((512, 384)), None);
    }
    #[test]
    fn maximizar_restaurar_e_fechar_site_preserva_os_demais() {
        let mut manager = Windows::new(1024, 768);
        for app in [Site3, Site4, Site1, Navegador, Site2] {
            manager.open(app);
        }
        let normal = manager.area(Navegador);
        manager.start(Site2, 70, 90);
        manager.motion(90, 100, false);
        let moved = normal.offset(20, 10);
        assert_eq!(manager.area(Site2), moved);
        assert_eq!(manager.at((70, 90)), Some(Navegador));
        manager.command(Site2, Control::Maximize);
        assert_eq!(manager.area(Site2), rect(4, 39, 1016, 635));
        assert_eq!(manager.at((70, 90)), Some(Site2));
        manager.command(Site2, Control::Minimize);
        assert_eq!(manager.top(), Some(Navegador));
        for other in [Navegador, Site1, Site3, Site4] {
            assert!(manager.get(other).visible);
            assert_eq!(manager.area(other), normal);
        }
        manager.open(Site2);
        assert!(manager.get(Site2).large);
        manager.command(Site2, Control::Maximize);
        assert_eq!(manager.area(Site2), moved);
        manager.command(Navegador, Control::Close);
        for app in [Site2, Site1, Site4, Site3] {
            assert_eq!(manager.top(), Some(app));
            manager.command(app, Control::Close);
            assert!(!manager.get(app).running);
        }
        assert_eq!(manager.top(), None);
        manager.open(Site2);
        assert_eq!(manager.area(Site2), normal);
        assert!(!manager.get(Navegador).running);
    }
    #[test]
    fn calculos_inteiros() {
        for (s, expected) in [
            ("12*4-6=", "42"),
            ("5/0=", "Erro"),
            ("15s+4=", "-11"),
            ("9*+5=", "14"),
            ("99999999999*99999999999=", "Erro"),
            ("5/0=72<", "7"),
        ] {
            let mut calc = Calculator::default();
            for b in s.bytes() {
                calc.key(b);
            }
            assert_eq!(calc.display().text(), expected);
        }
    }
}
