//! Quadro e ações do navegador. Nenhum acesso externo ao abrir a janela.
#![forbid(unsafe_code)]
use super::*;
const WHITE: u32 = 0xf4f7ff;
const DIM: u32 = 0xcbd5ee;
// Marcadores de acesso rápido. Não há Browser, histórico ou tráfego para estes itens.
const QUICK: [(&str, &str, crate::orbit_icons::OrbitIcon); 4] = [
    (
        "Seven OS · GitHub",
        "https://github.com/gabriell211/Seven-OS",
        Github,
    ),
    ("Documentação", "seven://ajuda", Docs),
    ("Música", "https://music.youtube.com/", Music),
    ("Google Drive", "https://drive.google.com/", Drive),
];
fn entries(t: &crate::orbit_tabs::Tabs) -> usize {
    if t.is_empty() {
        QUICK.len()
    } else {
        t.len()
    }
}
fn entry<'a>(
    t: &'a crate::orbit_tabs::Tabs,
    b: &'a crate::browser::Browser,
    i: usize,
) -> (&'a str, crate::orbit_icons::OrbitIcon) {
    if t.is_empty() {
        return (QUICK[i].0, QUICK[i].2);
    }
    let url = t.page(b, i).map_or("", |page| page.url());
    let icon = QUICK
        .iter()
        .chain(DEST.iter())
        .find(|(_, u, _)| url == *u)
        .map_or(Orbit, |(_, _, icon)| *icon);
    (t.title(b, i), icon)
}

fn edge(c: &mut Canvas, r: Rect, radius: i32, tint: u32) {
    c.glass(r, radius, 0xc6d5fd, 93);
    c.glass(r.inset(1), radius - 1, tint, 218);
}
fn plus(c: &mut Canvas, x: i32, y: i32, d: i32, color: u32) {
    c.line((x - d, y), (x + d, y), 1, color);
    c.line((x, y - d), (x, y + d), 1, color);
}
fn star(c: &mut Canvas, x: i32, y: i32, color: u32) {
    lines(
        c,
        x,
        y,
        &[
            (0, -8),
            (3, -3),
            (8, -2),
            (4, 2),
            (5, 7),
            (0, 4),
            (-5, 7),
            (-4, 2),
            (-8, -2),
            (-3, -3),
            (0, -8),
        ],
        1,
        color,
    );
}
fn ring(c: &mut Canvas, x: i32, y: i32, d: i32, color: u32) {
    lines(
        c,
        x,
        y,
        &[
            (-d, -2),
            (-d + 2, -d + 1),
            (0, -d),
            (d - 2, -d + 1),
            (d, -2),
            (d, 2),
            (d - 2, d - 1),
            (0, d),
            (-d + 2, d - 1),
            (-d, 2),
            (-d, -2),
        ],
        1,
        color,
    );
}
#[path = "orbit_address.rs"]
mod orbit_address;
#[path = "orbit_install.rs"]
mod orbit_install;
#[path = "orbit_menu.rs"]
mod orbit_menu;

fn click_item(m: Menu, i: usize) -> &'static str {
    match m {
        Menu::Style => [
            "Planeta e anéis",
            "Fundo discreto",
            "Remover atalho personalizado",
            "Reduzir movimento",
            "Ensinar pesquisa por voz",
            "Apagar pesquisas de voz pessoais",
        ][i],
        Menu::Profile => ["Meus espaços", "Privacidade e histórico"][i],
        Menu::Tools => [
            "Instalar página como app",
            "Abas abertas",
            "Recarregar página",
            "Privacidade",
            "Ajuda",
        ][i],
        _ => "",
    }
}
impl Desktop {
    pub(in crate::desktop) fn orbit_drag(&self, r: Rect, p: (i32, i32)) -> bool {
        let l = self.tools.orbit.layout(r);
        {
            let count = entries(&self.tools.orbit.tabs);
            !l.button(0).hit(p)
                && !l.top_add(count).hit(p)
                && !(0..count).any(|i| l.top_tab(i, count).hit(p))
        }
    }
    fn visit(&mut self, s: &str) {
        if crate::browser::home_address(s) {
            self.web_action(3);
            return;
        }
        self.tools.web.go(s);
        self.browser_ready();
    }
    pub(super) fn change_tab(&mut self, mode: u8, i: usize) {
        let t = &mut self.tools;
        t.orbit.panel = Menu::None;
        t.orbit.choice = 0;
        if (mode == 1 && Some(i) == t.orbit.tabs.index()) || (mode == 0 && t.orbit.tabs.len() == 6)
        {
            if mode == 0 {
                t.orbit.notice("Você já tem seis abas abertas.");
            }
            return;
        }
        #[cfg(not(test))]
        if (mode != 2 || Some(i) == t.orbit.tabs.index())
            && self.owner.is_none()
            && self.network.as_mut().is_some_and(|n| n.cancel())
        {
            t.web
                .show_error("Carregamento interrompido. Recarregue a página.");
        }
        t.orbit.search = false;
        t.orbit.adding = false;
        t.orbit.teaching = false;
        let tabs = &mut t.orbit.tabs;
        let action = match mode {
            0 => tabs.new_tab(&mut t.web, &mut t.scroll, &mut t.verified_tls),
            1 => tabs.select(&mut t.web, &mut t.scroll, &mut t.verified_tls, i),
            3 => {
                tabs.home(&mut t.web, &mut t.scroll, &mut t.verified_tls);
                Ok(())
            }
            _ => tabs.close(&mut t.web, &mut t.scroll, &mut t.verified_tls, i),
        };
        crate::log!(
            "ORBIT abas={} ativa={}",
            tabs.len(),
            tabs.index().map_or(0, |i| i + 1)
        );
        if let Err(msg) = action {
            t.orbit.notice(msg)
        }
    }
    fn popup_press(&mut self, l: OrbitLayout, p: (i32, i32)) {
        if self.tools.orbit.panel == Menu::Install {
            self.install_press(l, p);
            return;
        }
        if self.tools.orbit.panel == Menu::More {
            self.more_press(l, p);
            return;
        }
        let m = core::mem::take(&mut self.tools.orbit.panel);
        let Some(i) = (0..8).find(|&i| l.item(i).hit(p)) else {
            return;
        };
        self.pick_item(m, i);
    }
    fn pick_item(&mut self, m: Menu, i: usize) {
        match m {
            Menu::Apps => self.remove_site(i),
            Menu::Security if i == 0 => self.visit("seven://privacidade"),
            Menu::Tabs if i < self.tools.orbit.tabs.len() => self.change_tab(1, i),
            Menu::Downloads => {
                let t = &mut self.tools;
                if i == 0 {
                    match t.orbit.downloads.save(&t.web) {
                        Ok(()) => {
                            t.orbit.panel = Menu::Downloads;
                            crate::log!("ORBIT download salvo");
                        }
                        Err(e) => t.orbit.notice(e),
                    }
                } else if i == t.orbit.downloads.len() + 1 && !t.orbit.downloads.is_empty() {
                    t.orbit.downloads.clear();
                    crate::log!("ORBIT downloads limpos");
                    if t.web.url().starts_with(crate::orbit_download::PREFIX) {
                        self.web_action(2);
                    }
                } else if t.orbit.downloads.open(i - 1, &mut t.web) {
                    self.browser_ready();
                }
            }
            Menu::Favorites => {
                if let Some(u) = self.tools.orbit.favorites.get(i).cloned() {
                    self.visit(&u);
                }
            }
            Menu::History => {
                let link = self.tools.web.recent().nth(i).map(String::from);
                if let Some(s) = link {
                    self.visit(&s);
                }
            }
            Menu::Profile if i == 0 => self.toggle_spaces(),
            Menu::Profile if i == 1 => self.visit("seven://privacidade"),
            Menu::Tools => match i {
                0 => self.offer_install(),
                1 => self.tools.orbit.panel = Menu::Tabs,
                2 => self.web_action(2),
                3 => self.visit("seven://privacidade"),
                4 => self.visit("seven://ajuda"),
                _ => (),
            },
            Menu::Style => match i {
                0 | 1 => self.tools.orbit.plain = i == 1,
                2 => self.tools.orbit.custom = None,
                4 => {
                    if !self.tools.web.is_home() {
                        self.web_action(3);
                    }
                    self.tools.orbit.teaching = true;
                    self.tools.orbit.search = true;
                    self.tools.web.focus();
                    self.tools.web.key(8);
                }
                5 => {
                    self.tools.orbit.vocabulary.clear();
                    self.tools
                        .orbit
                        .notice("Pesquisas de voz pessoais apagadas.");
                }
                3 => {
                    self.motion.reduced = !self.motion.reduced;
                    if self.motion.reduced {
                        self.motion.cancel();
                        crate::log!("PARTICULAS reduzidas");
                    } else if self.motion_allowed() {
                        self.motion.play(ticks());
                    }
                }
                _ => (),
            },
            _ => (),
        }
    }
    pub(super) fn orbit_press(&mut self, l: OrbitLayout, p: (i32, i32)) -> bool {
        let hit = |r: Rect| r.hit(p);
        if self.tools.orbit.panel != Menu::None {
            self.popup_press(l, p);
            return true;
        }
        if self.show_install_icon(l) && hit(l.install_icon()) {
            self.offer_install();
            return true;
        }
        if self.address_press(l, p) {
            return true;
        }
        self.tools.orbit.search = false;
        self.tools.orbit.adding = false;
        self.tools.orbit.teaching = false;
        self.tools.web.blur();
        {
            let tabs = &self.tools.orbit.tabs;
            let n = entries(tabs);
            if n < 6 && hit(l.top_add(n)) {
                self.change_tab(0, 0);
                return true;
            }
            if let Some(i) = (0..n).find(|&i| hit(l.top_tab(i, n))) {
                if tabs.is_empty() {
                    self.visit(QUICK[i].1);
                    return true;
                }
                let tab = l.top_tab(i, n);
                let close = (Some(i) == tabs.index() || tab.w >= 118) && p.0 >= tab.right() - 25;
                self.change_tab(if close { 2 } else { 1 }, i);
                return true;
            }
        }
        if hit(l.home_button()) {
            self.web_action(3);
            return true;
        }
        if p.1 < l.r.y + l.header() {
            if let Some(i) = (0..8).find(|&i| hit(l.button(i))) {
                match i {
                    0 => self.more_activate(6),
                    4 => self.tools.orbit.panel = Menu::Tabs,
                    1..=3 => self.web_action(i - 1),
                    5 => self.tools.orbit.panel = Menu::Profile,
                    6 => self.more_open(None),
                    _ => self.tools.orbit.toggle(self.tools.web.url()),
                }
            } else if hit(l.address()) {
                if p.0 < l.address().x + 31 {
                    self.tools.orbit.panel = Menu::Security;
                } else {
                    self.tools.web.focus();
                }
            }
            return true;
        }
        if !self.tools.web.is_home() {
            return false;
        }
        let (cx, cy) = l.logo_center();
        let radius = if l.compact { 48 } else { 70 };
        if hit(rect(cx - radius, cy - radius, radius * 2, radius * 2)) {
            if self.motion_allowed() {
                self.motion.play(ticks());
            }
            return true;
        }
        let search = l.search();
        if hit(search) {
            if p.0 > search.right() - 38 {
                self.listen(None);
            } else {
                self.tools.web.focus();
                self.tools.web.key(8);
                self.tools.orbit.search = true;
            }
        } else if hit(l.customize()) {
            self.tools.orbit.panel = Menu::Style;
        } else if let Some(i) = (0..5).find(|&i| hit(l.shortcut(i))) {
            if i < 4 {
                self.visit(DEST[i].1);
            } else if let Some(url) = self.tools.orbit.custom.clone() {
                self.visit(&url);
            } else {
                self.tools.web.focus();
                self.tools.web.key(8);
                self.tools.orbit.adding = true;
                self.tools.orbit.search = true;
            }
        }
        true
    }
    pub(super) fn orbit_frame(&self, c: &mut Canvas, p: &Palette, l: OrbitLayout, on: bool) {
        let r = l.r;
        let v = l.body;
        let t = &self.tools;
        let b = &t.web;
        let o = &t.orbit;
        let hot = |q: Rect| on && self.pointer && q.hit(self.position);
        let ink = if self.light() { 0x122342 } else { WHITE };
        let sub = if self.light() { 0x394766 } else { DIM };
        let edge_color = if self.light() { 0x92a6c5 } else { 0x46557d };
        let dark = !self.light();
        let home = b.is_home();
        c.flat(r, 19, if dark { 0x7084a9 } else { 0x839bc3 });
        c.gradient(
            r.inset(1),
            18,
            if dark { 0x111e3e } else { 0xe7efff },
            if dark { 0x142443 } else { 0xc6dcff },
            248,
        );
        let nav = if dark { 0x0b142d } else { 0xe3edff };
        let left = 1;
        let header = rect(v.x + left, v.y + 1, v.w - 1 - left, l.header() - 1);
        c.flat(header, 18, nav);
        c.flat(
            rect(header.x, header.y + 24, header.w, header.h - 24),
            0,
            nav,
        );
        c.flat(
            rect(v.x + 1, v.y + l.header() - 1, v.w - 3, 1),
            0,
            edge_color,
        );
        {
            logo(c, Orbit, r.x + 52, r.y + 14, 24);
            c.flat(rect(r.x + 84, r.y + 17, 1, 18), 0, edge_color);
            {
                let n = entries(&o.tabs);
                for i in 0..n {
                    let q = l.top_tab(i, n);
                    let selected = Some(i) == o.tabs.index();
                    let close = selected || (!o.tabs.is_empty() && hot(q) && q.w >= 118);
                    if selected {
                        c.gradient(
                            q,
                            11,
                            if dark { 0x304975 } else { 0xffffff },
                            if dark { 0x203659 } else { 0xf8fbff },
                            256,
                        );
                        c.flat(
                            rect(q.cx() - 12, q.bottom() - 2, 24, 2),
                            1,
                            if dark { 0x8cc8ff } else { 0x2b6ce7 },
                        );
                    } else if hot(q) {
                        c.glass(q, 10, 0x90b5fe, 48);
                    } else if i + 1 < n && Some(i + 1) != o.tabs.index() {
                        c.glass(rect(q.right() + 1, q.y + 8, 1, 18), 0, edge_color, 155);
                    }
                    let (title, icon) = entry(&o.tabs, b, i);
                    let y = q.y + 17;
                    logo(c, icon, q.x + 9, y - 10, 20);
                    let available = q.w - 36 - if close { 26 } else { 7 };
                    let clipped = Small.width(title) > available;
                    if available >= 26 {
                        let label = fit(Small, title, available - if clipped { 12 } else { 0 });
                        c.text(q.x + 36, y - 8, Small, ink, label);
                        if clipped {
                            c.text(q.x + 36 + Small.width(label), y - 8, Small, sub, "...");
                        }
                    }
                    if close {
                        let x = q.right() - 14;
                        if hot(rect(x - 10, y - 10, 20, 20)) {
                            c.glass(rect(x - 10, y - 10, 20, 20), 8, 0x859dda, 96);
                        }
                        c.line((x - 3, y - 3), (x + 3, y + 3), 1, ink);
                        c.line((x + 3, y - 3), (x - 3, y + 3), 1, ink);
                    }
                }
                if n < 6 {
                    let add = l.top_add(n);
                    if hot(add) {
                        c.glass(add, 10, 0x91b5ee, 65);
                    }
                    plus(c, add.cx(), add.y + 17, 7, ink);
                }
            }
        }
        let house = l.home_button();
        if hot(house) || home {
            c.glass(
                house,
                9,
                if dark { 0x669bff } else { 0x4c83e8 },
                if hot(house) { 88 } else { 52 },
            );
        }
        orbit_menu::icon(
            c,
            1,
            house.cx(),
            house.y + house.h / 2,
            if home {
                if dark {
                    0xa9d3ff
                } else {
                    0x134cae
                }
            } else {
                ink
            },
        );
        for i in 0..7 {
            let q = l.button(i);
            let x = q.cx();
            let y = q.y + 16;
            let color = if (i == 1 && !b.can_back()) || (i == 2 && !b.can_forward()) {
                sub
            } else {
                ink
            };
            if hot(q) {
                c.glass(q, 8, 0x769dfc, 61);
            }
            match i {
                0 => orbit_menu::icon(c, 6, x, y - 2, ink),
                1 | 2 => {
                    let d = if i == 1 { 1 } else { -1 };
                    lines(
                        c,
                        x,
                        y,
                        &[(0, -6), (-6 * d, 0), (0, 6), (-6 * d, 0), (7 * d, 0)],
                        1,
                        color,
                    );
                }
                3 => {
                    lines(
                        c,
                        x,
                        y,
                        &[
                            (6, 3),
                            (3, 6),
                            (-3, 6),
                            (-7, 2),
                            (-7, -2),
                            (-4, -6),
                            (2, -7),
                            (6, -3),
                            (6, -7),
                            (6, -2),
                            (1, -2),
                        ],
                        1,
                        color,
                    );
                }
                4 => {
                    ring(c, x, y, 9, color);
                    lines(c, x, y, &[(-4, -1), (0, 3), (4, -1)], 1, color);
                }
                5 => {
                    c.gradient(q, 15, 0x7196ff, 0x373ee7, 256);
                    let mut buf = [0; 4];
                    c.center(
                        q,
                        Bold,
                        WHITE,
                        self.user.profile_initial().encode_utf8(&mut buf),
                    );
                }
                _ => {
                    for j in -1i32..=1 {
                        c.flat(rect(x - 1, y + j * 6 - 1, 3, 3), 1, ink);
                    }
                }
            }
        }
        c.flat(rect(r.right() - 139, r.y + 17, 1, 22), 0, edge_color);
        let a = l.address();
        c.flat(a, 15, if b.editing() { p.accent } else { edge_color });
        c.flat(a.inset(1), 14, if dark { 0x1a2746 } else { 0xffffff });
        let symbol = match t.verified_tls {
            Some(true) => 0x39d9af,
            Some(false) => 0xffac4c,
            _ => sub,
        };
        lines(
            c,
            a.x + 19,
            a.y + 15,
            &[
                (-6, -4),
                (0, -7),
                (6, -4),
                (6, 1),
                (3, 5),
                (0, 7),
                (-4, 4),
                (-6, 1),
                (-6, -4),
            ],
            1,
            symbol,
        );
        let editing = b.editing() && !o.search;
        let badge = if editing {
            ""
        } else {
            match t.verified_tls {
                Some(true) => "HTTPS",
                Some(false) => "HTTP",
                _ => "",
            }
        };
        let d = if badge.is_empty() {
            0
        } else {
            Small.width(badge) + 7
        };
        c.text(a.x + 32, a.y + 7, Small, symbol, badge);
        let install = self.show_install_icon(l);
        if install {
            let q = l.install_icon();
            if hot(q) {
                c.glass(q, 10, 0x91b5ee, 65);
            }
            orbit_menu::icon(c, 7, q.cx(), q.y + 16, ink);
        }
        let max = a.w - 75 - d - if install { 31 } else { 0 };
        let empty = home || b.url() == "orbit://nova";
        let (url, first) = if editing {
            orbit_address::visible(b.address(), b.cursor(), max)
        } else if empty {
            (
                fit(
                    Small,
                    if max >= 230 {
                        "Pesquisar ou digitar endereço"
                    } else {
                        "Pesquisar"
                    },
                    max,
                ),
                0,
            )
        } else {
            (fit(Small, b.url(), max), 0)
        };
        let x = a.x + 38 + d;
        if editing && b.selected() {
            c.flat(rect(x - 3, a.y + 4, Small.width(url) + 6, 23), 5, 0x375fb9);
        }
        c.text(
            x,
            a.y + 7,
            Small,
            if editing && b.selected() {
                WHITE
            } else if !editing && empty {
                sub
            } else {
                ink
            },
            url,
        );
        if editing && !b.selected() {
            c.flat(
                rect(
                    x + Small.width(&b.address()[first..b.cursor()]) + 1,
                    a.y + 7,
                    1,
                    17,
                ),
                0,
                ink,
            );
        }
        let selected = o.favorites.iter().any(|url| url == b.url());
        star(
            c,
            a.right() - 20,
            a.y + 15,
            if selected { 0xffbe38 } else { sub },
        );
        if home {
            self.orbit_home(c, l, on);
        } else {
            c.flat(
                rect(
                    v.x + left,
                    v.y + l.header(),
                    v.w - 1 - left,
                    v.h - l.header() - 19,
                ),
                0,
                p.pane,
            );
            // O fundo segue o raio interno da moldura nas duas extremidades.
            for dy in 0..19 {
                let mut inset = 0;
                while (18 - inset) * (18 - inset) + dy * dy > 324 {
                    inset += 1;
                }
                c.flat(
                    rect(
                        v.x + 1 + inset,
                        v.bottom() - 20 + dy,
                        v.w - 2 - 2 * inset,
                        1,
                    ),
                    0,
                    p.pane,
                );
            }
        }
    }

    // A animação ocupa apenas o céu. Com sobreposições ou brilho reduzido,
    // a composição completa preserva o ponteiro, os controles e as camadas.
    pub fn render_motion(&self, screen: &mut [u32], pitch: usize) -> bool {
        if !self.motion_allowed() || self.look().brightness != 100 {
            return false;
        }
        let l = self.tools.orbit.layout(self.windows.area(Navegador));
        let (cx, cy) = l.logo_center();
        let v = l.body;
        let area = rect(cx - 205, cy - 70, 411, 141);
        if l.compact || area.x < v.x || area.right() >= v.right() {
            return false;
        }
        let (mx, my) = self.position;
        let cursor = self.pointer && area.inset(-23).hit((mx, my));
        if cursor && !(area.hit((mx, my)) && area.hit((mx + 17, my + 20))) {
            return false;
        }
        let mut c = Canvas::new(screen, pitch, self.size.0, self.size.1);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let color = if self.tools.orbit.plain {
                    0x01091b
                } else {
                    crate::wallpaper::sky(
                        (x - v.x) as usize,
                        (y - v.y - l.header()) as usize,
                        v.w as usize,
                        (v.h - l.header() - 1) as usize,
                    )
                };
                c.dot(x, y, color, 256);
            }
        }
        self.motion.draw(&mut c, cx, cy, false);
        if cursor {
            paint(&mut c, Icon::Cursor, mx, my, 18);
        }
        true
    }

    fn orbit_home(&self, c: &mut Canvas, l: OrbitLayout, on: bool) {
        let t = &self.tools;
        let v = l.body;
        let o = &t.orbit;
        let height = v.h - l.header() - 1;
        for y in 0..height {
            let mut inset = 0;
            while y > height - 19
                && (18 - inset) * (18 - inset) + (y - height + 19) * (y - height + 19) > 324
            {
                inset += 1;
            }
            for x in inset..v.w - inset - 1 {
                let color = if o.plain || self.user.contrast {
                    0x01091b
                } else {
                    crate::wallpaper::sky(x as usize, y as usize, v.w as usize, height as usize)
                };
                c.dot(v.x + x, v.y + l.header() + y, color, 256);
            }
        }
        let (cx, cy) = l.logo_center();
        self.motion.draw(c, cx, cy, l.compact);
        let hour = self
            .clock
            .hour()
            .get(..2)
            .and_then(|h| h.parse::<u8>().ok());
        let greeting = match hour {
            Some(5..=11) => "Bom dia",
            Some(12..=17) => "Boa tarde",
            Some(_) => "Boa noite",
            None => "Olá",
        };
        let title = Line::format(format_args!("{greeting}, {}!", self.user.first_name()));
        let font = if Big.width(title.text()) > v.w - 24 {
            Title
        } else {
            Big
        };
        c.center(
            rect(v.x, l.search().y - 53, v.w, 50),
            font,
            WHITE,
            fit(font, title.text(), v.w - 24),
        );
        if let Some(voice) = self.voice.as_ref() {
            voice.paint(c, l, self.position);
        } else {
            let a = l.search();
            edge(c, a, 22, 0x192442);
            let x = a.x + 27;
            let y = a.y + 21;
            ring(c, x, y, 6, WHITE);
            c.line((x + 4, y + 5), (x + 10, y + 11), 2, WHITE);
            let typing = o.search && !t.web.address().is_empty();
            let text = if typing {
                let mut text = &t.web.address()[..t.web.cursor()];
                while !text.is_empty() && Body.width(text) > a.w - 103 {
                    text = &text[text.chars().next().unwrap().len_utf8()..];
                }
                &t.web.address()[t.web.cursor() - text.len()..]
            } else if o.teaching {
                "Digite a pesquisa e pressione Enter para falar"
            } else if o.adding {
                "Digite o endereço do novo atalho"
            } else {
                "Pesquisar ou digitar endereço"
            };
            c.text(
                a.x + 53,
                a.y + 12,
                Body,
                if o.search { WHITE } else { DIM },
                fit(Body, text, a.w - 99),
            );
            if o.search {
                let cursor = if typing {
                    a.x + 54
                        + Body.width(&text[..text.len() - (t.web.address().len() - t.web.cursor())])
                } else {
                    a.x + 50
                };
                c.flat(rect(cursor, a.y + 13, 1, 19), 0, WHITE);
            }
            let mic = a.right() - 27;
            lines(
                c,
                mic,
                y,
                &[
                    (-3, -6),
                    (-1, -8),
                    (1, -8),
                    (3, -6),
                    (3, 2),
                    (1, 4),
                    (-1, 4),
                    (-3, 2),
                    (-3, -6),
                ],
                1,
                WHITE,
            );
            lines(
                c,
                mic,
                y,
                &[(-6, 1), (-5, 5), (0, 8), (5, 5), (6, 1)],
                1,
                WHITE,
            );
            c.line((mic, y + 8), (mic, y + 11), 1, WHITE);
        }
        for i in 0..5 {
            let q = l.shortcut(i);
            edge(
                c,
                q,
                13,
                if on && self.pointer && q.hit(self.position) {
                    0x3c507f
                } else {
                    0x14213e
                },
            );
            let name = if let Some(&(label, _, icon)) = DEST.get(i).filter(|_| i < 4) {
                logo(c, icon, q.cx() - 16, q.y + 11, 32);
                label
            } else if o.custom.is_some() {
                logo(c, Orbit, q.cx() - 16, q.y + 11, 32);
                "Meu site"
            } else {
                plus(c, q.cx(), q.y + 27, 9, WHITE);
                "Adicionar"
            };
            for (dx, dy) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
                c.center(
                    rect(q.x - 9 + dx, q.bottom() + 3 + dy, q.w + 18, 19),
                    Small,
                    0x03112c,
                    name,
                );
            }
            c.center(
                rect(q.x - 9, q.bottom() + 3, q.w + 18, 19),
                Small,
                WHITE,
                name,
            );
        }
        let q = l.customize();
        edge(c, q, 17, 0x0b1630);
        for i in 0..3 {
            let y = q.y + 12 + i * 5;
            c.line((q.x + 15, y), (q.x + 30, y), 1, DIM);
            c.flat(rect(q.x + 17 + (i % 2) * 7, y - 2, 4, 4), 2, WHITE);
        }
        c.text(q.x + 39, q.y + 9, Small, WHITE, "Personalizar");
    }
    pub(super) fn orbit_popup(&self, c: &mut Canvas, p: &Palette, l: OrbitLayout, on: bool) {
        let t = &self.tools;
        let m = t.orbit.panel;
        if m == Menu::None {
            return;
        }
        if m == Menu::Install {
            self.draw_install(c, p, l, on);
            return;
        }
        if m == Menu::More {
            self.draw_more(c, p, l, on);
            return;
        }
        let r = l.popup();
        c.shadow(r, 15);
        c.flat(r, 15, p.edge);
        c.flat(r.inset(1), 14, p.pane);
        let (title, n, empty) = match m {
            Menu::Apps => ("Desinstalar um app", self.user.sites().len(), ""),
            Menu::Message => ("Seven Orbit", 0, t.orbit.message),
            Menu::Favorites => (
                "Favoritos",
                t.orbit.favorites.len(),
                "Use a estrela para guardar uma página.",
            ),
            Menu::Downloads => (
                "Downloads da sessão",
                1 + t.orbit.downloads.len() + usize::from(!t.orbit.downloads.is_empty()),
                "",
            ),
            Menu::Tabs => ("Abas abertas", t.orbit.tabs.len(), "Nenhuma aba aberta"),
            Menu::Security => (
                match t.verified_tls {
                    Some(true) => "HTTPS verificado",
                    Some(false) => "HTTP sem proteção",
                    None if t.web.url().starts_with(crate::orbit_download::PREFIX) => "Cópia local",
                    None if crate::http::parse_url(t.web.url()).is_ok() => "Conexão não verificada",
                    None => "Página local",
                },
                1,
                "",
            ),
            Menu::History => (
                "Histórico da aba",
                t.web.recent().count(),
                "Nenhuma página anterior.",
            ),
            Menu::Style => ("Personalizar", 6, ""),
            Menu::More => return,
            Menu::Profile => (fit(Title, self.user.profile_name(), r.w - 65), 2, ""),
            Menu::Tools | Menu::Install => return,
            Menu::None => return,
        };
        c.text(r.x + 20, r.y + 14, Title, p.ink, title);
        c.text(r.right() - 34, r.y + 18, Bold, p.sub, "×");
        if n == 0 {
            c.text(
                r.x + 19,
                r.y + 62,
                Small,
                p.sub,
                fit(Small, empty, r.w - 38),
            );
        }
        for i in 0..n {
            let q = l.item(i);
            let label = match m {
                Menu::Downloads if i == 0 => "Salvar esta página para ler offline",
                Menu::Downloads => t.orbit.downloads.url(i - 1).unwrap_or("Limpar downloads"),
                Menu::Apps => self.user.sites()[i].as_str(),
                Menu::Security => "Privacidade e histórico",
                Menu::Tabs => t.orbit.tabs.title(&t.web, i),
                Menu::History => t.web.recent().nth(i).unwrap_or_default(),
                Menu::Favorites => t.orbit.favorites[i].as_str(),
                Menu::Style if i == 3 && self.motion.reduced => "Ativar animação da marca",
                _ => click_item(m, i),
            };
            if on && self.pointer && q.hit(self.position) {
                c.flat(q, 7, p.tile);
            }
            c.text(q.x + 8, q.y + 7, Small, p.ink, fit(Small, label, q.w - 12));
        }
    }
}
