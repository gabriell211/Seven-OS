//! Estado de janela do Orbit. Favoritos, atalhos e históricos são locais ao espaço.
#![forbid(unsafe_code)]
use crate::{
    canvas::{rect, Rect},
    orbit_icons::OrbitIcon::*,
    orbit_tabs::Tabs,
};
use alloc::{string::String, vec::Vec};
pub const DEST: [(&str, &str, crate::orbit_icons::OrbitIcon); 5] = [
    ("YouTube", "https://www.youtube.com/", Youtube),
    ("GitHub", "https://github.com/", Github),
    ("Drive", "https://drive.google.com/", Drive),
    ("Gmail", "https://mail.google.com/", Gmail),
    ("Figma", "https://www.figma.com/", Figma),
];
#[derive(Default, Clone, Copy, PartialEq)]
pub enum Panel {
    #[default]
    None,
    Favorites,
    History,
    Downloads,
    Tabs,
    Security,
    Style,
    More,
    Profile,
    Tools,
    Install,
    Apps,
    Message,
}
#[derive(Default)]
pub struct State {
    pub downloads: crate::orbit_download::Downloads,
    pub vocabulary: crate::orbit_voice::Vocabulary,
    pub teaching: bool,
    pub tabs: Tabs,
    pub favorites: Vec<String>,
    pub custom: Option<String>,
    pub choice: usize,
    pub search: bool,
    pub adding: bool,
    pub pending_site: Option<(String, bool)>,
    pub plain: bool,
    pub panel: Panel,
    pub command: Option<usize>,
    pub submenu: Panel,
    pub subitem: Option<usize>,
    pub message: &'static str,
}
impl State {
    pub fn close(&mut self) {
        self.tabs = Tabs::default();
        self.pending_site = None;
        self.choice = 0;
        self.panel = Panel::None;
        self.search = false;
        self.adding = false;
        self.teaching = false;
    }
    pub fn notice(&mut self, s: &'static str) {
        self.message = s;
        self.panel = Panel::Message;
    }
    pub fn toggle(&mut self, s: &str) {
        if let Some(i) = self.favorites.iter().position(|u| u == s) {
            self.favorites.remove(i);
        } else if self.favorites.len() < 8 {
            self.favorites.push(String::from(s));
        } else {
            self.notice("Limite de oito favoritos nesta janela.");
        }
    }
    pub fn layout(&self, r: Rect) -> Layout {
        Layout {
            r,
            body: r,
            compact: r.h < 532,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Layout {
    pub r: Rect,
    pub body: Rect,
    pub compact: bool,
}
impl Layout {
    // O menu acompanha a extremidade direita do botão de três pontos.
    pub fn more(self) -> Rect {
        let x = (self.r.right() - 426).max(self.r.x + 320);
        rect(
            x,
            self.r.y + self.header() - 6,
            274,
            48 + 11 * self.row_height(),
        )
    }
    fn row_height(self) -> i32 {
        ((self.r.h - 136) / 11).clamp(23, 31)
    }
    pub fn command(self, index: usize) -> Rect {
        let a = self.more();
        let groups = [2, 5, 8, 10].into_iter().filter(|&i| index >= i).count() as i32;
        rect(
            a.x + 7,
            a.y + 8 + self.row_height() * index as i32 + 8 * groups,
            260,
            self.row_height() - 1,
        )
    }
    pub fn submenu(self, index: usize, n: usize) -> Rect {
        let a = self.more();
        let h = 52 + 32 * n.clamp(1, 8) as i32;
        let y = (self.command(index).y - 6).min(a.bottom() - h);
        rect(a.x - 312, y, 308, h)
    }
    pub fn header(self) -> i32 {
        90
    }
    pub fn reading(self) -> Rect {
        rect(self.r.x, self.r.y + 16, self.r.w, self.r.h - 16)
    }
    pub fn top_tab(self, index: usize, count: usize) -> Rect {
        let step = ((self.r.w - 279) / count.max(1) as i32).min(184);
        rect(
            self.r.x + 92 + index as i32 * step,
            self.r.y + 9,
            step - 4,
            34,
        )
    }
    pub fn top_add(self, count: usize) -> Rect {
        let q = self.top_tab(count, count);
        rect(q.x + 1, q.y, 34, 34)
    }
    pub fn button(self, i: usize) -> Rect {
        let center = match i {
            0 => self.body.x + 27,
            1 => self.body.x + 69,
            2 => self.body.x + 102,
            3 => self.body.x + 138,
            4 => self.r.right() - 258,
            5 => self.r.right() - 213,
            6 => self.r.right() - 170,
            _ => self.address().right() - 20,
        };
        let row = if i == 0 { 0 } else { self.header() - 56 };
        let shift = if (1..=3).contains(&i) { 40 } else { 0 };
        rect(center - 15 - shift, self.r.y + 13 + row, 30, 32)
    }
    pub fn home_button(self) -> Rect {
        let q = self.button(3);
        rect(q.x + 35, q.y, q.w, q.h)
    }
    pub fn address(self) -> Rect {
        let shift = 40;
        rect(
            self.body.x + 198 - shift,
            self.r.y + self.header() - 42,
            self.body.w - 493 + shift,
            31,
        )
    }
    pub fn logo_center(self) -> (i32, i32) {
        (
            self.body.cx(),
            self.r.y + if self.compact { 146 } else { 175 },
        )
    }
    pub fn search(self) -> Rect {
        let w = 505.min(self.body.w - 48);
        rect(
            self.body.cx() - w / 2,
            self.r.y + if self.compact { 250 } else { 296 },
            w,
            45,
        )
    }
    pub fn recorder(self) -> Rect {
        let a = self.search();
        let w = a.w.min(310);
        rect(a.cx() - w / 2, a.y, w, 46)
    }
    pub fn record_button(self, i: usize) -> Rect {
        let a = self.recorder();
        let x = [a.x + 24, a.right() - 67, a.right() - 24][i];
        rect(x - 21, a.y + 2, 42, 42)
    }
    pub fn shortcut(self, i: usize) -> Rect {
        rect(
            self.body.cx() - 174 + 87 * i as i32 - 32,
            self.search().bottom() + 27,
            64,
            54,
        )
    }
    pub fn customize(self) -> Rect {
        rect(self.r.right() - 150, self.r.bottom() - 55, 128, 34)
    }
    pub fn popup(self) -> Rect {
        rect(
            self.body.cx() - 198,
            self.body.y + (self.r.h - 330).min(79),
            396,
            324,
        )
    }
    pub fn item(self, i: usize) -> Rect {
        let q = self.popup();
        rect(q.x + 14, q.y + 52 + 32 * i as i32, q.w - 28, 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gravador_cabe_na_busca_e_acoes_nao_se_sobrepoem() {
        for (w, h) in [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1280, 720),
            (1366, 768),
        ] {
            let mut win = crate::workspace::Windows::new(w, h);
            win.open(crate::workspace::App::Navegador);
            let r = win.area(crate::workspace::App::Navegador);
            let l = State::default().layout(r);
            for count in 1..=6 {
                let last = l.top_tab(count - 1, count);
                let add = l.top_add(count);
                assert!(last.w >= 48 && last.right() < add.x);
                assert!(add.right() < r.right() - 139);
                assert!(l.button(0).right() <= l.top_tab(0, count).x);
                assert!(last.bottom() < l.address().y);
            }
            let panel = l.more();
            assert!(panel.x > r.x && panel.right() <= r.right());
            assert!(l.command(10).bottom() <= panel.bottom());
            if r.h >= 389 {
                assert!(panel.bottom() <= r.bottom());
            }
            for n in 0..=8 {
                let sub = l.submenu(5, n);
                assert!(sub.x > r.x && sub.right() < panel.x && sub.bottom() <= panel.bottom());
            }
            let a = l.recorder();
            assert_eq!((a.w, a.h, a.cx()), (310, 46, l.search().cx()));
            assert!(a.x >= l.body.x && a.right() < r.right());
            for i in 0..3 {
                let q = l.record_button(i);
                assert!(q.w >= 40 && q.h >= 40 && q.y >= a.y && q.bottom() <= a.bottom());
                assert!(q.x >= a.x && q.right() <= a.right());
                if i > 0 {
                    assert!(l.record_button(i - 1).right() < q.x);
                }
            }
            assert!(l.button(3).right() <= l.home_button().x);
            assert!(l.home_button().right() <= l.address().x);
            assert!(l.address().w > 80);
            assert!(l.button(7).cx() == l.address().right() - 20);
        }
    }
}
