//! Menu do navegador. Desenho e clique usam os mesmos retângulos.
#![forbid(unsafe_code)]
use super::*;

const ACTIONS: [(&str, &str); 11] = [
    ("Nova aba", "Ctrl+T"),
    ("Início", "Alt+Home"),
    ("Histórico", "Ctrl+H"),
    ("Downloads", "Ctrl+J"),
    ("Favoritos", "Ctrl+Shift+O"),
    ("Personalizar", ""),
    ("Mais ferramentas", ""),
    ("Instalar página como app", ""),
    ("Privacidade", ""),
    ("Ajuda", ""),
    ("Fechar aba", "Ctrl+W"),
];

fn branch(i: usize) -> Menu {
    match i {
        2 => Menu::History,
        3 => Menu::Downloads,
        4 => Menu::Favorites,
        5 => Menu::Style,
        6 => Menu::Tools,
        _ => Menu::None,
    }
}

pub(super) fn icon(c: &mut Canvas, i: usize, x: i32, y: i32, color: u32) {
    match i {
        0 => plus(c, x, y, 7, color),
        1 => lines(
            c,
            x,
            y,
            &[
                (-8, 0),
                (0, -7),
                (8, 0),
                (6, 0),
                (6, 7),
                (2, 7),
                (2, 2),
                (-2, 2),
                (-2, 7),
                (-6, 7),
                (-6, 0),
            ],
            1,
            color,
        ),
        2 => {
            ring(c, x, y, 7, color);
            lines(c, x, y, &[(0, -4), (0, 0), (4, 3)], 1, color);
        }
        3 => {
            lines(
                c,
                x,
                y,
                &[(0, -8), (0, 3), (-4, -1), (0, 3), (4, -1)],
                1,
                color,
            );
            lines(c, x, y, &[(-7, 4), (-7, 7), (7, 7), (7, 4)], 1, color);
        }
        4 => star(c, x, y, color),
        5 => {
            for j in 0..3 {
                c.line((x - 7, y + 5 * j - 5), (x + 7, y + 5 * j - 5), 1, color);
                c.flat(rect(x - 5 + 6 * (j % 2), y + 5 * j - 7, 4, 5), 2, color);
            }
        }
        6 => {
            lines(
                c,
                x,
                y,
                &[
                    (2, -8),
                    (-2, -6),
                    (-3, -2),
                    (-8, 4),
                    (-8, 6),
                    (-6, 8),
                    (-4, 8),
                    (2, 3),
                    (6, 2),
                    (8, -2),
                    (4, 0),
                    (1, -3),
                    (2, -8),
                ],
                1,
                color,
            );
        }
        7 => {
            lines(
                c,
                x,
                y,
                &[(-2, -6), (-8, -6), (-8, 5), (8, 5), (8, -1)],
                1,
                color,
            );
            lines(
                c,
                x,
                y,
                &[(3, -8), (3, 1), (-1, -3), (3, 1), (7, -3)],
                1,
                color,
            );
            c.line((x - 4, y + 8), (x + 4, y + 8), 1, color);
        }
        8 => lines(
            c,
            x,
            y,
            &[
                (0, -8),
                (6, -5),
                (6, 1),
                (4, 5),
                (0, 8),
                (-4, 5),
                (-6, 1),
                (-6, -5),
                (0, -8),
            ],
            1,
            color,
        ),
        9 => {
            ring(c, x, y, 8, color);
            lines(
                c,
                x,
                y,
                &[(-2, -3), (-1, -4), (1, -4), (2, -3), (2, -1), (0, 1)],
                1,
                color,
            );
            c.flat(rect(x - 1, y + 3, 2, 2), 1, color);
        }
        _ => {
            c.line((x - 5, y - 5), (x + 5, y + 5), 1, color);
            c.line((x - 5, y + 5), (x + 5, y - 5), 1, color);
        }
    }
}

fn card(c: &mut Canvas, r: Rect, p: &Palette) {
    c.shadow(r, 14);
    c.flat(r, 14, p.edge);
    c.flat(r.inset(1), 13, p.pane);
}

fn subrow(r: Rect, i: usize) -> Rect {
    rect(r.x + 7, r.y + 44 + 32 * i as i32, r.w - 14, 31)
}
fn cycle(i: Option<usize>, n: usize, up: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(if up {
        (i.unwrap_or(0) + n - 1) % n
    } else {
        (i.unwrap_or(n - 1) + 1) % n
    })
}

impl Desktop {
    fn sub_count(&self, m: Menu) -> usize {
        let t = &self.tools;
        match m {
            Menu::Style => 6,
            Menu::Tools => 5,
            Menu::Favorites => t.orbit.favorites.len(),
            Menu::History => t.web.recent().count(),
            Menu::Downloads => {
                1 + t.orbit.downloads.len() + usize::from(!t.orbit.downloads.is_empty())
            }
            _ => 0,
        }
    }
    pub(super) fn more_open(&mut self, selected: Option<usize>) {
        let o = &mut self.tools.orbit;
        o.panel = Menu::More;
        o.command = selected;
        o.submenu = Menu::None;
        o.subitem = None;
    }
    pub(super) fn more_activate(&mut self, i: usize) {
        self.more_open(Some(i));
        let m = branch(i);
        if m != Menu::None {
            self.tools.orbit.submenu = m;
            self.tools.orbit.subitem = (!self.pointer && self.sub_count(m) > 0).then_some(0);
            return;
        }
        self.tools.orbit.panel = Menu::None;
        match i {
            0 => self.change_tab(0, 0),
            1 => self.web_action(3),
            7 => self.offer_install(),
            8 => self.visit("seven://privacidade"),
            9 => self.visit("seven://ajuda"),
            10 => self.close_current(),
            _ => (),
        }
    }
    fn sub_activate(&mut self, m: Menu, i: usize) {
        self.tools.orbit.panel = Menu::None;
        self.pick_item(m, i);
        // Continuar na lista lateral se o usuário acabou de salvar uma página.
        if m == Menu::Downloads && self.tools.orbit.panel == Menu::Downloads {
            self.more_activate(3);
        }
    }

    pub(super) fn more_press(&mut self, l: OrbitLayout, p: (i32, i32)) {
        let o = &self.tools.orbit;
        let m = o.submenu;
        if m != Menu::None {
            let n = self.sub_count(m);
            let sub = l.submenu(o.command.unwrap_or(0), n);
            if sub.hit(p) {
                if let Some(i) = (0..n).find(|&i| subrow(sub, i).hit(p)) {
                    self.sub_activate(m, i);
                }
                return;
            }
        }
        if let Some(i) = (0..ACTIONS.len()).find(|&i| l.command(i).hit(p)) {
            self.more_activate(i);
        } else if !l.more().hit(p) {
            self.tools.orbit.panel = Menu::None;
        }
    }
    pub(in crate::desktop) fn more_key(&mut self, key: u8) -> bool {
        let o = &self.tools.orbit;
        if key == 0x80 {
            if o.panel == Menu::More {
                self.tools.orbit.panel = Menu::None;
            } else {
                self.more_open(Some(0));
            }
            return true;
        }
        if (0x81..=0x83).contains(&key) {
            self.more_activate((key - 0x81) as usize + 2);
            return true;
        }
        if o.panel != Menu::More {
            return false;
        }
        let m = o.submenu;
        match key {
            0x84 | 0x85 if m != Menu::None => {
                self.tools.orbit.subitem = cycle(o.subitem, self.sub_count(m), key == 0x84);
            }
            0x84 | 0x85 => {
                self.tools.orbit.command = cycle(o.command, ACTIONS.len(), key == 0x84);
            }
            27 | 0x86 if m != Menu::None => self.more_open(o.command),
            27 => self.tools.orbit.panel = Menu::None,
            10 | 13 | 32 if m != Menu::None => {
                if let Some(i) = o.subitem {
                    self.sub_activate(m, i);
                }
            }
            10 | 13 | 32 => self.more_activate(o.command.unwrap_or(0)),
            0x87 if m == Menu::None => {
                if let Some(i) = o.command.filter(|&i| branch(i) != Menu::None) {
                    self.more_activate(i);
                }
            }
            5..=6 | 0x1d..=0x1f => return false,
            _ => (),
        }
        true
    }
    pub(super) fn draw_more(&self, c: &mut Canvas, p: &Palette, l: OrbitLayout, on: bool) {
        let t = &self.tools;
        let o = &t.orbit;
        let r = l.more();
        let m = o.submenu;
        let hot = |a: Rect| on && self.pointer && a.hit(self.position);
        let highlight = mix(p.pane, p.accent, 44);
        card(c, r, p);
        for (i, &(name, shortcut)) in ACTIONS.iter().enumerate() {
            let q = l.command(i);
            if matches!(i, 2 | 5 | 8 | 10) {
                c.flat(rect(q.x + 7, q.y - 5, q.w - 14, 1), 0, p.edge);
            }
            let enabled = !(i == 10 && o.tabs.index().is_none() || i == 0 && o.tabs.len() == 6);
            let color = if enabled {
                p.ink
            } else {
                mix(p.pane, p.ink, 112)
            };
            if enabled && (hot(q) || (o.command == Some(i) && (!self.pointer || m != Menu::None))) {
                c.flat(q, 8, highlight);
            }
            icon(c, i, q.x + 18, q.y + q.h / 2, color);
            let label = if i == 7 { self.install_label() } else { name };
            c.text(r.x + 45, q.y + q.h / 2 - 8, Small, color, label);
            if branch(i) != Menu::None {
                lines(
                    c,
                    q.right() - 13,
                    q.y + q.h / 2,
                    &[(2, -4), (-2, 0), (2, 4)],
                    1,
                    p.sub,
                );
            }
            c.text(
                q.right() - 32 - Small.width(shortcut),
                q.y + q.h / 2 - 8,
                Small,
                p.sub,
                shortcut,
            );
        }
        if m == Menu::None {
            return;
        }
        let n = self.sub_count(m);
        let sub = l.submenu(o.command.unwrap_or(0), n);
        card(c, sub, p);
        let title = match m {
            Menu::Downloads => "Downloads da sessão",
            Menu::Favorites => "Favoritos",
            Menu::History => "Histórico da aba",
            Menu::Tools => "Mais ferramentas",
            _ => "Personalizar",
        };
        c.text(sub.x + 16, sub.y + 12, Bold, p.ink, title);
        c.flat(rect(sub.x + 14, sub.y + 37, sub.w - 28, 1), 0, p.edge);
        if n == 0 {
            let empty = if m == Menu::Favorites {
                "Use a estrela para salvar uma página."
            } else {
                "Nenhuma página anterior."
            };
            c.text(
                sub.x + 16,
                sub.y + 51,
                Small,
                p.sub,
                fit(Small, empty, sub.w - 32),
            );
        }
        for i in 0..n {
            let q = subrow(sub, i);
            let name = match m {
                Menu::Downloads if i == 0 => "Salvar esta página para ler offline",
                Menu::Downloads => o.downloads.url(i - 1).unwrap_or("Limpar downloads"),
                Menu::History => t.web.recent().nth(i).unwrap_or_default(),
                Menu::Favorites => &o.favorites[i],
                Menu::Tools if i == 0 => self.install_label(),
                Menu::Style if i == 3 && self.motion.reduced => "Ativar animação da marca",
                _ => click_item(m, i),
            };
            if hot(q) || (!self.pointer && o.subitem == Some(i)) {
                c.flat(q, 8, highlight);
            }
            c.text(q.x + 9, q.y + 7, Small, p.ink, fit(Small, name, q.w - 25));
            if m == Menu::Style && i == usize::from(o.plain) {
                lines(
                    c,
                    q.right() - 16,
                    q.y + 15,
                    &[(-4, 0), (-1, 3), (5, -4)],
                    2,
                    p.accent,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teclado_e_submenus_nao_abrem_a_pagina_por_engano() {
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        assert!(d.more_key(0x80));
        assert_eq!(d.tools.orbit.command, Some(0));
        d.more_key(0x84);
        assert_eq!(d.tools.orbit.command, Some(10));
        d.more_key(0x85);
        d.more_key(0x81);
        assert!(d.tools.orbit.submenu == Menu::History);
        d.more_key(27);
        assert!(d.tools.orbit.panel == Menu::More && d.tools.orbit.submenu == Menu::None);
        d.more_key(27);
        assert!(d.tools.orbit.panel == Menu::None);
        d.more_key(0x80);
        for _ in 0..5 {
            d.more_key(0x85);
        }
        d.more_key(0x87);
        d.more_key(0x85);
        d.more_key(13);
        assert!(d.tools.orbit.plain && d.tools.orbit.panel == Menu::None);
        assert_eq!(d.tools.web.url(), "orbit://inicio");
    }
}
