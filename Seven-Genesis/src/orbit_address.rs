//! Sugestões locais. A digitação nunca inicia uma conexão.
#![forbid(unsafe_code)]
use super::*;
const ROWS: usize = 5;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Typed,
    Tab(usize),
    Bookmark,
    Recent,
    Local,
}
#[derive(Clone, Copy)]
struct Hint<'a> {
    label: &'a str,
    url: &'a str,
    target: Target,
}

fn contains(text: &str, query: &str) -> bool {
    !query.is_empty()
        && text
            .as_bytes()
            .windows(query.len())
            .any(|w| w.eq_ignore_ascii_case(query.as_bytes()))
}
pub(super) fn visible(text: &str, caret: usize, width: i32) -> (&str, usize) {
    let mut first = 0;
    while first < caret && Small.width(&text[first..caret]) > width {
        first += text[first..].chars().next().unwrap().len_utf8();
    }
    (fit(Small, &text[first..], width), first)
}
fn nearest(text: &str, pixel: i32) -> usize {
    let mut x = 0;
    for (i, s) in text.char_indices() {
        let right = Small.width(&text[..i + s.len_utf8()]);
        if pixel < (x + right) / 2 {
            return i;
        }
        x = right;
    }
    text.len()
}
fn panel(l: OrbitLayout, n: usize) -> Rect {
    let a = l.address();
    let width = a.w.max(350).min(l.body.w - 24);
    rect(
        a.x.min(l.r.right() - width - 12),
        a.bottom() + 6,
        width,
        10 + 37 * n as i32,
    )
}
fn row(r: Rect, i: usize) -> Rect {
    rect(r.x + 5, r.y + 5 + i as i32 * 37, r.w - 10, 37)
}
impl Desktop {
    fn hints(&self) -> [Option<Hint<'_>>; ROWS] {
        let t = &self.tools;
        let b = &t.web;
        let o = &t.orbit;
        let mut items = [None; ROWS];
        let draft = b.address().trim();
        if !b.editing() || b.selected() || o.panel != Menu::None || o.search || draft.is_empty() {
            return items;
        }
        items[0] = Some(Hint {
            label: draft,
            url: draft,
            target: Target::Typed,
        });
        let mut n = 1;
        let mut add = |label, url, target| {
            if n == ROWS || items[1..n].iter().flatten().any(|h| h.url == url) {
                return;
            }
            if contains(label, draft) || contains(url, draft) {
                items[n] = Some(Hint { label, url, target });
                n += 1;
            }
        };
        for i in 0..o.tabs.len() {
            if Some(i) != o.tabs.index() {
                if let Some(page) = o.tabs.page(b, i) {
                    if page.url() != "orbit://nova" {
                        add(o.tabs.title(b, i), page.url(), Target::Tab(i));
                    }
                }
            }
        }
        for (label, url) in [
            ("Ajuda", "seven://ajuda"),
            ("Privacidade", "seven://privacidade"),
            ("Atalhos", "seven://atalhos"),
        ] {
            add(label, url, Target::Local);
        }
        for url in &o.favorites {
            add(url, url, Target::Bookmark);
        }
        for url in b.recent() {
            add(url, url, Target::Recent);
        }
        for &(label, url, _) in DEST.iter().chain(QUICK.iter()) {
            add(label, url, Target::Local);
        }
        items
    }

    fn use_hint(&mut self, i: usize) -> bool {
        let Some(h) = self.hints().get(i).copied().flatten() else {
            return false;
        };
        match h.target {
            Target::Typed => return false,
            Target::Tab(index) => {
                self.tools.web.blur();
                self.change_tab(1, index)
            }
            _ => {
                let url = String::from(h.url);
                self.visit(&url)
            }
        }
        self.tools.orbit.choice = 0;
        true
    }
    pub(in crate::desktop) fn address_key(&mut self, key: u8) -> bool {
        let o = &self.tools.orbit;
        if !self.tools.web.editing() || o.panel != Menu::None || o.adding || o.teaching {
            return false;
        }
        if matches!(key, 0x84 | 0x85) {
            let n = self.hints().iter().flatten().count();
            if n > 0 {
                self.tools.orbit.choice = (o.choice + if key == 0x84 { n - 1 } else { 1 }) % n;
            }
            return true;
        }
        if matches!(key, 10 | 13) {
            if self.tools.web.address().trim().is_empty() {
                return true;
            }
            if o.choice != 0 && self.use_hint(o.choice) {
                return true;
            }
        }
        if (32..=126).contains(&key) || key >= 160 {
            self.tools.orbit.search = false;
        }
        self.tools.orbit.choice = 0;
        false
    }
    pub(super) fn address_press(&mut self, l: OrbitLayout, p: (i32, i32)) -> bool {
        self.tools.orbit.choice = 0;
        let a = l.address();
        if a.hit(p) && p.0 >= a.x + 31 && !l.button(7).hit(p) && !self.tools.orbit.search {
            let b = &mut self.tools.web;
            if b.editing() {
                let (text, first) = visible(b.address(), b.cursor(), a.w - 75);
                b.caret(first + nearest(text, p.0 - a.x - 38));
            } else {
                b.focus();
            }
            return true;
        }
        let n = self.hints().iter().flatten().count();
        let r = panel(l, n);
        if n == 0 || !r.hit(p) {
            return false;
        }
        if let Some(i) = (0..n).find(|&i| row(r, i).hit(p)) {
            if !self.use_hint(i) {
                self.utility_key(Navegador, 13);
            }
        }
        true
    }

    pub(in crate::desktop::surface::browser_ui) fn draw_hints(
        &self,
        c: &mut Canvas,
        p: &Palette,
        l: OrbitLayout,
        on: bool,
    ) {
        let items = self.hints();
        let n = items.iter().flatten().count();
        if n == 0 {
            return;
        }
        let r = panel(l, n);
        c.shadow(r, 15);
        c.flat(r, 15, p.edge);
        c.flat(r.inset(1), 14, p.pane);
        let pointer = (0..n).find(|&i| on && self.pointer && row(r, i).hit(self.position));
        let selected = pointer.unwrap_or(self.tools.orbit.choice);
        for (i, h) in items.iter().flatten().enumerate() {
            let q = row(r, i);
            if i == selected {
                c.flat(q, 11, mix(p.pane, p.accent, 48));
                c.flat(rect(q.x + 1, q.y + 9, 3, 19), 1, p.accent);
            }
            let (icon, action) = match h.target {
                Target::Typed if crate::browser::is_search(h.label) => (10, "Pesquisar"),
                Target::Typed => (11, "Acessar"),
                Target::Tab(_) => (6, "Ir para a aba"),
                Target::Bookmark => (4, "Favorito"),
                Target::Recent => (2, "Histórico"),
                Target::Local => (11, h.url),
            };
            let x = q.x + 17;
            let y = q.y + 18;
            match icon {
                10 => {
                    ring(c, x, y, 5, p.ink);
                    c.line((x + 4, y + 4), (x + 8, y + 8), 2, p.ink);
                }
                11 => {
                    ring(c, x, y, 7, p.ink);
                    c.line((x - 7, y), (x + 7, y), 1, p.ink);
                    lines(
                        c,
                        x,
                        y,
                        &[(0, -7), (-3, 0), (0, 7), (3, 0), (0, -7)],
                        1,
                        p.ink,
                    );
                }
                _ => orbit_menu::icon(c, icon, x, y, p.ink),
            }
            let right = fit(Small, action, (q.w / 2) - 24);
            let tx = q.right() - 14 - Small.width(right);
            c.text(
                q.x + 33,
                q.y + 10,
                Small,
                p.ink,
                fit(Small, h.label, tx - q.x - 44),
            );
            c.text(tx, q.y + 10, Small, p.sub, right);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digitar_registra_apenas_ao_confirmar_e_reutiliza_a_aba() {
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        d.windows.open(Navegador);
        let r = d.windows.area(Navegador);
        d.utility_press(Navegador, r, (512, 401));
        assert!(d.tools.orbit.search);
        for k in b"aju" {
            d.utility_key(Navegador, *k);
        }
        assert_eq!(d.tools.web.address(), "aju");
        assert!(!d.tools.orbit.search && d.tools.web.is_home());
        assert_eq!(d.hints()[1].unwrap().target, Target::Local);
        d.utility_key(Navegador, 0x85);
        d.utility_key(Navegador, 13);
        assert_eq!(d.tools.web.url(), "seven://ajuda");
        d.utility_key(Navegador, 0x88);
        assert!(d.tools.web.is_home());
        for k in b"aju" {
            d.utility_key(Navegador, *k);
        }
        assert_eq!(d.hints()[1].unwrap().target, Target::Tab(0));
        d.utility_press(Navegador, r, (430, 235));
        assert_eq!(d.tools.orbit.tabs.index(), Some(0));
        assert_eq!(d.tools.orbit.tabs.len(), 1);
        assert_eq!(d.tools.web.url(), "seven://ajuda");
    }
    #[test]
    fn volta_ao_endereco_sem_modificar_a_pagina() {
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        d.visit("seven://ajuda");
        d.utility_key(Navegador, 0x1f);
        assert!(d.tools.web.selected());
        for k in b"pri" {
            d.utility_key(Navegador, *k);
        }
        assert_eq!(d.hints()[1].unwrap().label, "Privacidade");
        d.utility_key(Navegador, 27);
        assert_eq!(d.tools.web.url(), "seven://ajuda");
        assert!(!d.tools.web.editing());
        assert!(d.hints().iter().all(Option::is_none));
    }
}
