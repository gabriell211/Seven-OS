//! Janelas do Seven Orbit e recuperação de arquivos da sessão.
//! A área de cada controle é compartilhada entre desenho e interação.
#![forbid(unsafe_code)]
use super::*;
use crate::browser::Kind;
use crate::orbit::{Layout as OrbitLayout, Panel as Menu, DEST};
use crate::orbit_icons::{paint as logo, OrbitIcon::*};
use alloc::string::String;
#[path = "orbit_window.rs"]
mod orbit_window;

pub(super) fn fit(font: crate::canvas::Font, mut s: &str, width: i32) -> &str {
    while !s.is_empty() && font.width(s) > width {
        s = &s[..s.char_indices().next_back().unwrap().0];
    }
    s
}
fn line_area(r: Rect, y: usize) -> Rect {
    let width = (r.w - 40).min(660);
    rect(r.cx() - width / 2, r.y + 111 + y as i32 * 34, width, 33)
}
fn capacity(r: Rect) -> usize {
    ((r.h - 161) / 34).max(1) as usize
}
fn scroll(r: Rect, more: bool) -> Rect {
    rect(
        r.right() - if more { 108 } else { 212 },
        r.bottom() - 41,
        94,
        30,
    )
}
fn trash_area(r: Rect) -> Rect {
    rect(r.x + 22, r.y + 68, r.w - 44, r.h - 174)
}
fn trash_line(r: Rect, i: usize) -> Rect {
    let v = trash_area(r);
    let step = (v.h / 4).min(65);
    rect(v.x, v.y + step * i as i32, v.w, step - 4)
}
fn action(r: Rect, right: bool) -> Rect {
    rect(
        r.right() - if right { 153 } else { 291 },
        r.bottom() - 57,
        131,
        37,
    )
}
fn pill(c: &mut Canvas, r: Rect, color: u32, text: u32, label: &str) {
    c.flat(r, 11, color);
    c.center(r, Bold, text, label);
}
fn active(p: &Palette, h: bool) -> u32 {
    if h {
        mix(p.tile, p.accent, 44)
    } else {
        p.tile
    }
}

impl Desktop {
    pub(in crate::desktop) fn browser_ready(&mut self) {
        let t = &mut self.tools;
        let b = &mut t.web;
        if let Err(message) = t.orbit.tabs.navigated(b) {
            *b = Default::default();
            t.orbit.search = false;
            t.orbit.notice(message);
            return;
        }
        if let Some(path) = b.pending_file() {
            let data = self.shell.read_local(path);
            b.supply_file(data);
        }
        t.orbit.downloads.restore(b);
        t.orbit.search = false;
        t.orbit.adding = false;
        t.orbit.teaching = false;
        t.scroll = 0;
        t.verified_tls = None;
        // Não registre o endereço, o nome do arquivo ou o texto da página.
        let mode = if b.url().starts_with("seven://") || b.url().starts_with("orbit://") {
            "interno"
        } else if b.url().starts_with("arquivo:") || b.url().starts_with("file:") {
            "arquivo"
        } else {
            "externo"
        };
        crate::log!(
            "NAVEGADOR origem={mode} linhas={} voltar={} avancar={}",
            b.page().rows().len(),
            b.can_back(),
            b.can_forward()
        );
        #[cfg(not(test))]
        self.web_request();
    }
    fn close_current(&mut self) {
        if let Some(i) = self.tools.orbit.tabs.index() {
            self.change_tab(2, i);
        }
    }
    fn web_action(&mut self, i: usize) {
        if i == 3 || (i >= 4 && self.tools.web.home_link(i - 4)) {
            self.change_tab(3, 0);
            return;
        }
        let b = &mut self.tools.web;
        b.blur();
        if match i {
            0 => b.back(),
            1 => b.forward(),
            2 => b.reload(),
            n => b.follow(n - 4),
        } {
            self.browser_ready();
        }
    }
    fn trash_decide(&mut self, restore: bool) {
        if self.shell.trash_count() == 0 {
            return;
        }
        let t = &mut self.tools.trash;
        if !restore && !t.confirm {
            t.confirm = true;
            t.notice = "";
            return;
        }
        t.confirm = false;
        let result = if restore {
            self.shell.restore_file(t.index)
        } else {
            self.shell.purge_file(t.index)
        };
        t.notice = match result {
            Ok(()) if restore => "Arquivo restaurado na pasta original.",
            Ok(()) => "Arquivo excluído definitivamente.",
            Err(reason) => reason,
        };
        let count = self.shell.trash_count();
        t.index = t.index.min(count.saturating_sub(1));
        crate::log!(
            "LIXEIRA restaurar={restore} sucesso={} itens={count}",
            result.is_ok()
        );
    }
    pub(in crate::desktop) fn utility_key(&mut self, a: App, key: u8) -> bool {
        if a == Lixeira {
            let t = &mut self.tools.trash;
            if t.confirm {
                if matches!(key, 10 | 13 | 27) {
                    t.confirm = false;
                }
                return true;
            }
            match key {
                b'1'..=b'8' if ((key - b'1') as usize) < self.shell.trash_count() => {
                    t.index = (key - b'1') as usize;
                    t.notice = "";
                }
                10 | 13 => self.trash_decide(true),
                _ => return false,
            }
            return true;
        }
        if self.tools.orbit.panel == Menu::Install {
            match key {
                10 | 13 => self.decide_install(true),
                27 => self.decide_install(false),
                _ => (),
            }
            return true;
        }
        if key == 0x8d {
            self.tools.orbit.panel = Menu::None;
            self.web_action(2);
            return true;
        }
        if (0x90..=0x98).contains(&key) {
            let n = self.tools.orbit.tabs.len();
            let i = if key == 0x98 {
                n.saturating_sub(1)
            } else {
                usize::from(key - 0x90)
            };
            if i < n {
                self.change_tab(1, i);
            }
            return true;
        }
        if key == 0x88 {
            self.web_action(3);
            return true;
        }
        if self.more_key(key) {
            return true;
        }
        if self.address_key(key) {
            return true;
        }
        if matches!(key, 5..=6) {
            self.tools.orbit.panel = Menu::None;
            {
                let tabs = &self.tools.orbit.tabs;
                if let Some(next) = tabs.cycle(key == 6) {
                    self.tools.orbit.teaching = false;
                    self.change_tab(1, next);
                }
            }
            return true;
        }
        if self.tools.orbit.panel != Menu::None {
            if key == 27 || matches!(key, 0x1d..=0x1f) {
                self.tools.orbit.panel = Menu::None;
            }
            if !matches!(key, 0x1d..=0x1f) {
                return true;
            }
        }
        if matches!(key, 27 | 0x1d..=0x1f) {
            self.tools.orbit.teaching = false;
            self.tools.orbit.adding = false;
            self.tools.orbit.search = false;
        }
        match key {
            0x02 | 0x03 => {
                self.web_action(usize::from(key - 2));
                return true;
            }
            0x1d => {
                self.change_tab(0, 0);
                return true;
            }
            0x1e => {
                self.close_current();
                return true;
            }
            0x1f => {
                self.tools.web.focus();
                self.tools.orbit.search = false;
                return true;
            }
            _ => {}
        }
        if key == 27 {
            self.tools.orbit.search = false;
            self.tools.orbit.adding = false;
        }
        if self.tools.orbit.teaching && matches!(key, 10 | 13) {
            let label = String::from(self.tools.web.address().trim());
            self.tools.orbit.teaching = false;
            self.tools.orbit.search = false;
            self.tools.web.blur();
            if !crate::browser::valid_phrase(&label) {
                self.tools.orbit.notice("Digite uma pesquisa mais curta.");
            } else {
                self.listen(Some(label));
            }
            return true;
        }
        if self.tools.orbit.adding && matches!(key, 10 | 13) {
            let candidate = self.tools.web.address();
            if crate::http::parse_url(candidate).is_ok() {
                self.tools.orbit.custom = Some(String::from(candidate));
            } else {
                self.tools
                    .orbit
                    .notice("Use um endereço HTTP ou HTTPS completo.");
            }
            self.tools.web.blur();
            self.tools.orbit.adding = false;
            self.tools.orbit.search = false;
            return true;
        }
        let b = &mut self.tools.web;
        if !b.editing() {
            match key {
                8 => {
                    self.web_action(0);
                    return true;
                }
                10 | 13 => {
                    b.focus();
                    return true;
                }
                32..=126 | 160..=255 => b.focus(),
                _ => return false,
            }
        }
        if matches!(key, 10 | 13) && crate::browser::home_address(b.address()) {
            self.web_action(3);
            return true;
        }
        let handled = b.key(key);
        if matches!(key, 10 | 13) {
            if handled {
                self.browser_ready();
            } else {
                self.tools
                    .orbit
                    .notice("Confira o endereço ou reduza a pesquisa.");
            }
            return true;
        }
        if !handled && key >= 32 {
            self.tools
                .orbit
                .notice("O endereço chegou ao limite de 128 bytes.");
            return true;
        }
        handled
    }
    pub(in crate::desktop) fn utility_press(&mut self, a: App, r: Rect, p: (i32, i32)) {
        let hit = |area: Rect| area.hit(p);
        if a == Lixeira {
            let count = self.shell.trash_count();
            let t = &mut self.tools.trash;
            if hit(action(r, true)) {
                self.trash_decide(false);
            } else if t.confirm {
                t.confirm = false;
            } else if hit(action(r, false)) {
                self.trash_decide(true);
            } else if let Some(i) =
                (0..count).find(|&i| hit(trash_line(r, i % 4)) && i / 4 == t.index / 4)
            {
                t.index = i;
                t.notice = "";
            } else if count > 4 && hit(rect(r.x + 22, r.bottom() - 57, 137, 37)) {
                t.index = if t.index < 4 { 4 } else { 0 };
                t.notice = "";
            }
            return;
        }
        let layout = self.tools.orbit.layout(r);
        if self.orbit_press(layout, p) {
            return;
        }
        let t = &mut self.tools;
        if let Some(link) = document_click(&t.web, &mut t.scroll, layout.reading(), p) {
            self.web_action(4 + link);
        }
    }
    pub(in crate::desktop) fn site_press(&mut self, a: App, r: Rect, p: (i32, i32)) {
        let Some(i) = a.site_index() else { return };
        let Some(s) = self.tools.sites[i].as_mut() else {
            return;
        };
        if let Some(link) = document_click(&s.page, &mut s.offset, site_area(r), p) {
            if s.page.follow(link) {
                self.fetch_site(i);
            }
        }
    }
    pub(super) fn draw_site(&self, c: &mut Canvas, p: &Palette, r: Rect, on: bool, app: App) {
        let Some(s) = app.site_index().and_then(|i| self.tools.sites[i].as_ref()) else {
            return;
        };
        c.flat(r.inset(1), 18, p.pane);
        c.flat(rect(r.x + 1, r.y + 44, r.w - 2, 1), 0, p.edge);
        let origin = site::host(s.page.url());
        let external = !s.inside();
        let badge = Line::format(format_args!(
            "{}{}",
            if external {
                "Externo · "
            } else if s.trust == Some(false) {
                "HTTP · "
            } else {
                ""
            },
            origin
        ));
        let label = fit(Small, badge.text(), r.w / 3);
        let x = r.right() - 143 - Small.width(label);
        site_icon::paint_site(c, &s.origin, r.x + 15, r.y + 12, 20);
        let title = if s.page.has_document() && !s.page.page().title().is_empty() {
            s.page.page().title()
        } else {
            site::host(&s.origin)
        };
        c.text(
            r.x + 44,
            r.y + 13,
            Bold,
            p.ink,
            fit(Bold, title, x - r.x - 66),
        );
        let tone = if (external || s.trust == Some(false)) && !self.user.contrast {
            if self.light() {
                0x894400
            } else {
                0xffc581
            }
        } else {
            p.sub
        };
        c.flat(
            rect(x - 9, r.y + 10, Small.width(label) + 18, 24),
            9,
            p.tile,
        );
        c.text(x, r.y + 14, Small, tone, label);
        draw_document(
            c,
            p,
            site_area(r),
            &s.page,
            s.offset,
            on && self.pointer,
            self.position,
        );
    }
    pub(super) fn draw_browser(&self, c: &mut Canvas, p: &Palette, r: Rect, on: bool) {
        let b = &self.tools.web;
        let l = self.tools.orbit.layout(r);
        self.orbit_frame(c, p, l, on);
        let r = l.reading();
        if !b.is_home() {
            let x = line_area(r, 0).x + 10;
            c.text(
                x,
                r.y + 81,
                Small,
                p.sub,
                fit(Small, b.page().title(), r.w - 50),
            );
            draw_document(
                c,
                p,
                r,
                b,
                self.tools.scroll,
                on && self.pointer,
                self.position,
            );
        }
        self.draw_hints(c, p, l, on);
        self.orbit_popup(c, p, l, on);
    }
    pub(super) fn draw_trash(&self, c: &mut Canvas, p: &Palette, r: Rect, on: bool) {
        let t = &self.tools.trash;
        let count = self.shell.trash_count();
        let hot = |v: Rect| on && v.hit(self.position);
        if count == 0 {
            let y = r.y + (r.h - 135) / 2;
            paint(c, Icon::Trash, r.cx() - 40, y, 80);
            c.center(
                rect(r.x, y + 91, r.w, 32),
                Title,
                p.ink,
                "A Lixeira está vazia",
            );
            c.center(
                rect(r.x, y + 129, r.w, 24),
                Body,
                p.sub,
                "Arquivos removidos neste espaço ficam aqui até o fim da sessão.",
            );
            c.center(
                rect(r.x, r.bottom() - 46, r.w, 24),
                Bold,
                p.accent,
                t.notice,
            );
            return;
        }
        if t.confirm {
            let y = r.y + (r.h - 208) / 2;
            paint(c, Icon::TrashFull, r.cx() - 32, y, 64);
            c.center(
                rect(r.x, y + 76, r.w, 32),
                Title,
                p.ink,
                "Excluir o arquivo definitivamente?",
            );
            if let Some((name, _)) = self.shell.trash_item(t.index) {
                c.center(rect(r.x, y + 116, r.w, 23), Body, p.ink, name);
            }
            c.center(
                rect(r.x, y + 148, r.w, 22),
                Small,
                p.sub,
                "Esta ação não pode ser desfeita.",
            );
            pill(c, action(r, false), p.tile, p.ink, "Cancelar");
            pill(c, action(r, true), 0xb42343, WHITE, "Excluir");
            return;
        }
        for i in 0..4 {
            let index = i + t.index / 4 * 4;
            let Some((name, body)) = self.shell.trash_item(index) else {
                break;
            };
            let v = trash_line(r, i);
            let selected = index == t.index;
            c.flat(v, 11, if selected { p.accent } else { p.edge });
            c.flat(
                v.inset(1),
                10,
                if selected {
                    mix(p.tile, p.accent, 32)
                } else {
                    active(p, hot(v))
                },
            );
            c.center(
                rect(v.x + 3, v.y, 34, v.h),
                Bold,
                p.sub,
                Line::format(format_args!("{}", index + 1)).text(),
            );
            c.text(v.x + 42, v.y + (v.h - 18) / 2, Bold, p.ink, name);
            let preview = body.lines().next().unwrap_or("Arquivo vazio");
            c.text(
                v.x + 216,
                v.y + (v.h - 18) / 2,
                Small,
                p.sub,
                fit(Small, preview, v.w - 237),
            );
        }
        c.text(
            r.x + 24,
            r.bottom() - 92,
            Small,
            if t.notice.is_empty() { p.sub } else { p.ink },
            if t.notice.is_empty() {
                "Selecione um arquivo para restaurá-lo ou excluí-lo desta sessão."
            } else {
                t.notice
            },
        );
        if count > 4 {
            pill(
                c,
                rect(r.x + 22, r.bottom() - 57, 137, 37),
                p.tile,
                p.ink,
                if t.index < 4 {
                    "Mais arquivos"
                } else {
                    "Voltar"
                },
            );
        }
        pill(c, action(r, false), p.accent, p.on, "Restaurar");
        pill(c, action(r, true), p.tile, p.ink, "Excluir");
    }
}

// Mesmas métricas para desenho, paginação e clique nos dois tipos de janela.
fn site_area(r: Rect) -> Rect {
    rect(r.x, r.y - 60, r.w, r.h + 60)
}
fn document_click(
    b: &crate::browser::Browser,
    offset: &mut usize,
    r: Rect,
    pos: (i32, i32),
) -> Option<usize> {
    let rows = b.page().rows();
    let n = capacity(r);
    let start = (*offset).min(rows.len().saturating_sub(n));
    if rows.len() > n {
        if scroll(r, false).hit(pos) {
            *offset = start.saturating_sub(n);
            return None;
        }
        if scroll(r, true).hit(pos) {
            *offset = (start + n).min(rows.len() - n);
            return None;
        }
    }
    for (i, row) in rows.iter().skip(start).take(n).enumerate() {
        if let Kind::Link(link) = row.kind {
            if line_area(r, i).hit(pos) {
                return Some(link);
            }
        }
    }
    None
}
fn draw_document(
    c: &mut Canvas,
    p: &Palette,
    r: Rect,
    b: &crate::browser::Browser,
    offset: usize,
    on: bool,
    pos: (i32, i32),
) {
    let hot = |area: Rect| on && area.hit(pos);
    let rows = b.page().rows();
    let n = capacity(r);
    let start = offset.min(rows.len().saturating_sub(n));
    for (i, row) in rows.iter().skip(start).take(n).enumerate() {
        let v = line_area(r, i);
        let (font, ink) = match row.kind {
            Kind::Heading => (Title, p.ink),
            Kind::Text => (Body, p.ink),
            Kind::Link(_) => {
                if hot(v) {
                    c.flat(v, 9, p.tile);
                }
                lines(
                    c,
                    v.right() - 19,
                    v.y + 16,
                    &[(-2, -5), (3, 0), (-2, 5)],
                    2,
                    p.accent,
                );
                (Bold, p.accent)
            }
        };
        let font = if font.width(row.text()) <= v.w - 49 {
            font
        } else {
            Small
        };
        c.text(
            v.x + 10,
            v.y + 6,
            font,
            ink,
            fit(font, row.text(), v.w - 47),
        );
    }
    if rows.len() > n {
        pill(
            c,
            scroll(r, false),
            p.tile,
            if start > 0 { p.ink } else { p.sub },
            "Anterior",
        );
        pill(
            c,
            scroll(r, true),
            p.tile,
            if start + n < rows.len() { p.ink } else { p.sub },
            "Próxima",
        );
    }
}
