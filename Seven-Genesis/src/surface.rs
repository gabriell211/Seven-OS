//! Superfícies de janelas do Genesis. Todas as posições interativas vêm do
//! modelo usado para tratar os eventos PS/2.
#![forbid(unsafe_code)]
use super::*;
use crate::canvas::{mix, Canvas, Font::*};
use crate::icons::{paint, Icon};

#[path = "browser_ui.rs"]
mod browser_ui;
#[path = "control_center.rs"]
mod control_center;
#[path = "drive_art.rs"]
mod drive_art;
#[path = "format_ui.rs"]
mod format_ui;
#[path = "glacier.rs"]
mod glacier;
#[path = "overview.rs"]
mod overview;
#[path = "prism.rs"]
mod prism;
#[path = "setup_ui.rs"]
mod setup_ui;
#[path = "site_icon.rs"]
mod site_icon;
#[path = "welcome_ui.rs"]
mod welcome_ui;

#[derive(Copy, Clone)]
struct Palette {
    pane: u32,
    edge: u32,
    tile: u32,
    ink: u32,
    sub: u32,
    accent: u32,
    on: u32,
}
impl Palette {
    fn of(light: bool, contrast: bool) -> Self {
        match (light, contrast) {
            (true, false) => Self {
                pane: 0xf9faff,
                edge: 0xc4d1e3,
                tile: 0xeaf0fa,
                ink: 0x101935,
                sub: 0x485c78,
                accent: 0x3358cc,
                on: 0xffffff,
            },
            (false, false) => Self {
                pane: 0x111c35,
                edge: 0x41516d,
                tile: 0x1d2c48,
                ink: 0xf6f9ff,
                sub: 0xb4c6e3,
                accent: 0x67e4ef,
                on: 0x062039,
            },
            (true, true) => Self {
                pane: 0xffffff,
                edge: 0,
                tile: 0xf0f3f7,
                ink: 0,
                sub: 0,
                accent: 0x092286,
                on: 0xffffff,
            },
            (false, true) => Self {
                pane: 0,
                edge: 0xffffff,
                tile: 0x101010,
                ink: 0xffffff,
                sub: 0xffffff,
                accent: 0xffed62,
                on: 0,
            },
        }
    }
}
const WHITE: u32 = 0xffffff;
fn speaker(c: &mut Canvas, x: i32, y: i32, color: u32, volume: u8) {
    c.flat(rect(x - 9, y - 4, 6, 8), 1, color);
    for a in 0..6 {
        c.line((x - 5 + a, y - 3 - a), (x - 5 + a, y + 3 + a), 2, color);
    }
    if volume == 0 {
        lines(c, x, y, &[(5, -3), (11, 3)], 2, color);
        lines(c, x, y, &[(5, 3), (11, -3)], 2, color);
    } else {
        lines(c, x, y, &[(4, -4), (6, -1), (6, 1), (4, 4)], 2, color);
        if volume >= 35 {
            lines(
                c,
                x,
                y,
                &[(8, -7), (10, -4), (11, -1), (11, 1), (10, 4), (8, 7)],
                2,
                color,
            );
        }
    }
}
fn lines(c: &mut Canvas, x: i32, y: i32, points: &[(i32, i32)], thick: i32, color: u32) {
    for pair in points.windows(2) {
        c.line(
            (x + pair[0].0, y + pair[0].1),
            (x + pair[1].0, y + pair[1].1),
            thick,
            color,
        )
    }
}
fn sliders(c: &mut Canvas, x: i32, y: i32, width: i32, color: u32) {
    for (i, at) in [2, 5, 3].into_iter().enumerate() {
        let yy = y + i as i32 * width / 3;
        c.line((x, yy), (x + width, yy), 2, color);
        let size = if width == 16 { 6 } else { 8 };
        c.flat(
            rect(x + at * width / 7 - size / 2, yy - size / 2, size, size),
            size / 2,
            color,
        );
    }
}
fn magnifier(c: &mut Canvas, x: i32, y: i32, r: i32, weight: i32, color: u32) {
    for j in -r - 2..=r + 2 {
        for i in -r - 2..=r + 2 {
            let dist = ((i * i + j * j) * 256).isqrt();
            let a = (weight * 8 + 8 - (dist - 16 * r).abs()).clamp(0, 16);
            c.dot(x + i, y + j, color, a as u32 * 16)
        }
    }
    c.line(
        (x + 7 * r / 10, y + 7 * r / 10),
        (x + r + r / 2, y + r + r / 2),
        weight + 1,
        color,
    );
}
fn emblem(app: App) -> Icon {
    match app {
        Busca => Icon::Search,
        Arquivos => Icon::Files,
        Terminal => Icon::Terminal,
        Notas => Icon::Notes,
        Calculadora => Icon::Calc,
        Ajustes => Icon::Settings,
        Navegador => Icon::Browser,
        Lixeira => Icon::Trash,
        Site1 | Site2 | Site3 | Site4 => unreachable!("ícone de domínio"),
    }
}
fn document(i: usize) -> Icon {
    [Icon::Elf, Icon::Exe, Icon::Apk][i]
}

impl Desktop {
    pub(super) fn scene(&self, c: &mut Canvas, sys: &System) {
        let (w, h) = self.bounds();
        let dark = !self.light();
        let mut p = Palette::of(!dark, self.user.contrast);
        if !self.user.contrast && self.look().accent > 0 {
            p.accent = settings::COLORS[self.look().accent as usize];
            p.on = WHITE;
        }
        if self.logout {
            c.glass(rect(0, 0, w, h), 0, 0x00091c, 175);
            let r = rect(w / 2 - 240, h / 2 - 111, 480, 222);
            glacier::panel(c, r);
            glacier::center(
                c,
                rect(r.x, r.y + 23, r.w, 40),
                "Encerrar sessão?",
                27,
                WHITE,
                true,
            );
            for (i, text) in [
                "Os aplicativos serão fechados.",
                "Alterações não salvas serão perdidas.",
            ]
            .iter()
            .enumerate()
            {
                glacier::center(
                    c,
                    rect(r.x, r.y + 73 + 26 * i as i32, r.w, 25),
                    text,
                    18,
                    WHITE,
                    false,
                );
            }
            for leave in [false, true] {
                let b = self.exit_button(leave);
                c.flat(b, 22, if leave { 0x9d2844 } else { 0x27416a });
                c.center(
                    b,
                    Bold,
                    WHITE,
                    if leave {
                        "Encerrar sessão"
                    } else {
                        "Cancelar"
                    },
                );
            }
            return;
        }
        if let Some(wizard) = self.welcome {
            self.welcome_page(c, wizard, &p);
            return;
        }
        if let Some(media) = self.setup.media {
            let p = Palette::of(false, self.setup.contrast);
            if self.setup.contrast {
                c.glass(rect(0, 0, w, h), 0, 0x000623, 203);
            }
            let r = self.setup.panel(w, h);
            if !self.setup_page(c, r, media, &p) {
                self.installation(c, &p);
            }
            self.media_footer(c, r);
            if let Some(focus) = self.setup.focused(r) {
                let border = focus.inset(-3);
                for (x, y) in [(border.x, border.y), (border.x, border.bottom() - 2)] {
                    c.flat(rect(x + 8, y, border.w - 16, 2), 1, p.accent);
                }
                for x in [border.x, border.right() - 2] {
                    c.flat(rect(x, border.y + 8, 2, border.h - 16), 1, p.accent);
                }
            }
            return;
        }
        if self.setup.phase != crate::installer::Phase::Off {
            self.installation(c, &p);
            return;
        }
        let opacity = if self.user.contrast { 256 } else { 212 };
        let at = self.position;
        let hover = if self.pointer {
            self.menu(at.0, at.1)
        } else {
            None
        };
        let files = sys.board.lines();
        self.bar(c, &p);
        if self.overview {
            self.spaces_panel(c, &p);
        } else {
            if self.desktop_files_visible() {
                for (i, url) in self.user.sites().iter().enumerate() {
                    let Ok(site) = crate::http::parse_url(url) else {
                        continue;
                    };
                    let r = self.site_target(i);
                    if self.pointer && r.hit(at) && (self.hidden || self.windows.at(at).is_none()) {
                        c.glass(r, 15, 0xe7f9ff, 37);
                    }
                    site_icon::paint_site(c, url, r.cx() - 24, r.y + 1, 48);
                    let mut name = site.host;
                    while Small.width(name) > 112 {
                        name = &name[1..];
                    }
                    let w = Small.width(name) + 16;
                    let label = rect(r.cx() - w / 2, r.y + 53, w, 23);
                    c.glass(
                        label,
                        8,
                        0x060f29,
                        if self.user.contrast { 256 } else { 179 },
                    );
                    c.center(label, Small, WHITE, name);
                }
            }
            for (idx, (name, size)) in files.items.into_iter().enumerate() {
                if size == "Sem arquivo" || !self.desktop_files_visible() {
                    continue;
                }
                let r = self.target(idx);
                if self.pointer && r.hit(at) && (self.hidden || self.windows.at(at).is_none()) {
                    c.glass(r, 15, 0xe7f9ff, 37);
                }
                c.shadow(rect(r.cx() - 30, r.y + 10, 60, 68), 14);
                paint(c, document(idx), r.cx() - 36, r.y + 2, 72);
                let label = rect(
                    r.cx() - Bold.width(name) / 2 - 8,
                    r.y + 89,
                    Bold.width(name) + 16,
                    24,
                );
                c.glass(
                    label,
                    8,
                    0x060f29,
                    if self.user.contrast { 256 } else { 137 },
                );
                c.center(label, Bold, WHITE, name);
            }
            if files.count > 1 {
                let label = Line::format(format_args!("{} / {}", files.page, files.count));
                let r = rect(w / 2 - 68, 10, 136, 28);
                c.glass(r, 14, p.pane, opacity);
                c.text(r.x + 18, r.y + 5, Bold, p.ink, label.text());
                c.text(r.x + 68, r.y + 5, Small, p.sub, "Espaço");
            }
            for a in self.windows.stack {
                if !self.hidden && self.windows.get(a).visible {
                    self.window(c, &p, sys, a);
                }
            }
        }
        if self.calendar && self.has_clock() {
            self.clock_popover(c, &p);
        }
        let dock = rect(w / 2 - 292, self.dock_y(), 584, 58);
        c.shadow(dock, 19);
        c.glass(
            dock,
            19,
            if dark { 0xbbd4ff } else { WHITE },
            if self.user.contrast { 256 } else { 85 },
        );
        c.glass(
            dock.inset(1),
            18,
            p.pane,
            if self.user.contrast {
                256
            } else if dark {
                self.glass(174)
            } else {
                self.glass(187)
            },
        );
        self.dock_ends(c, &p, dock);
        for (i, site) in self.tools.sites.iter().enumerate() {
            let Some(s) = site else { continue };
            let q = self.site_tile(i);
            if q.w == 0 {
                continue;
            }
            let app = ws::SITES[i];
            let is_hot = hover == Some(app);
            let tile = q.inset(-5);
            c.shadow(tile, 13);
            c.flat(tile, 13, p.edge);
            c.flat(tile.inset(1), 12, if is_hot { p.tile } else { p.pane });
            site_icon::paint_site(c, &s.origin, q.x, q.y, 32);
            let len = if !self.hidden && self.windows.top() == Some(app) {
                16
            } else {
                6
            };
            c.flat(rect(q.cx() - len / 2, q.bottom() + 7, len, 4), 2, p.accent);
            if is_hot {
                let name = browser_ui::fit(Small, site::host(&s.origin), 184);
                let width = Small.width(name) + 20;
                let tooltip = rect(
                    (q.cx() - width / 2).clamp(4, w - width - 4),
                    if self.look().raised {
                        dock.bottom() + 10
                    } else {
                        dock.y - 36
                    },
                    width,
                    27,
                );
                c.flat(tooltip, 9, p.pane);
                c.center(tooltip, Small, p.ink, name);
            }
        }
        for a in DOCK {
            let r = self.tile(a);
            let hot = hover == Some(a) && r.hit(at) && self.showing.is_none();
            let y = r.y - if hot { 4 } else { 0 };
            c.glass(rect(r.x + 2, y + 3, 35, 37), 12, 0x050923, 43);
            c.glass(rect(r.x + 4, y + 4, 30, 34), 11, 0x03051a, 39);
            let icon = if a == Lixeira && self.shell.trash_count() > 0 {
                Icon::TrashFull
            } else {
                emblem(a)
            };
            paint(c, icon, r.x, y, 38);
            if self.windows.get(a).running {
                let size = if !self.hidden && self.windows.top() == Some(a) {
                    16
                } else {
                    6
                };
                c.flat(
                    rect(r.cx() - size / 2, r.bottom() + 3, size, 4),
                    2,
                    p.accent,
                );
            }
            if hot {
                let lab = rect(
                    r.cx() - Bold.width(a.name()) / 2 - 10,
                    if self.look().raised {
                        dock.bottom() + 10
                    } else {
                        dock.y - 39
                    },
                    Bold.width(a.name()) + 20,
                    28,
                );
                c.flat(lab, 10, p.pane);
                c.center(lab, Bold, p.ink, a.name());
            }
        }
        if let Some(panel) = &self.showing {
            c.glass(rect(0, 0, w, h), 0, 0x040920, 100);
            let r = rect(w / 2 - 260, h / 2 - 102, 520, 204);
            c.shadow(r, 21);
            c.flat(r, 21, p.edge);
            c.flat(r.inset(1), 20, p.pane);
            let title = panel
                .title
                .as_ref()
                .map_or(files.items[panel.file].0, Line::text);
            let font = if Title.width(title) > r.w - 32 {
                Mono
            } else {
                Title
            };
            c.center(rect(r.x, r.y + 15, r.w, 35), font, p.ink, title);
            let msg = if panel.status.is_some() {
                panel.line.text()
            } else {
                match panel.line.text() {
                    "Tempo de execucao esgotado" => "O programa excedeu o tempo de execução.",
                    "Instrucao invalida" => "O programa executou uma instrução inválida.",
                    "Acesso invalido a memoria" => {
                        "O programa acessou uma região de memória inválida."
                    }
                    "Execucao nativa indisponivel" => {
                        "A execução nativa não está disponível neste PC."
                    }
                    _ => "Este arquivo ainda não é compatível.",
                }
            };
            let font = if Body.width(msg) > r.w - 32 {
                Mono
            } else {
                Body
            };
            c.center(rect(r.x, r.y + 62, r.w, 32), font, p.ink, msg);
            if let Some(status) = panel.status.filter(|_| panel.title.is_none()) {
                c.center(
                    rect(r.x, r.y + 99, r.w, 24),
                    Small,
                    p.sub,
                    Line::format(format_args!("Retorno {status}")).text(),
                );
            }
            c.flat(self.ok(), 12, p.accent);
            c.center(
                self.ok(),
                Bold,
                p.on,
                if panel.title.is_some() {
                    "OK"
                } else {
                    "Fechar"
                },
            );
        }
    }

    fn window(&self, c: &mut Canvas, p: &Palette, sys: &System, a: App) {
        let r = self.windows.area(a);
        let top = self.windows.top() == Some(a);
        let active = self.pointer && self.windows.at(self.position) == Some(a);
        let key = if top { p.ink } else { p.sub };
        c.shadow(r, 19);
        c.flat(
            r,
            19,
            if top {
                mix(p.edge, p.accent, 56)
            } else {
                p.edge
            },
        );
        if a.site_index().is_some() {
            self.draw_site(c, p, r, active, a);
        } else if a == Navegador {
            self.draw_browser(c, p, r, active);
        } else if a == Ajustes {
            self.control_center(c, p, r, sys);
        } else {
            c.flat(r.inset(1), 18, p.pane);
            c.flat(rect(r.x + 1, r.y + 44, r.w - 2, 1), 0, p.edge);
            paint(c, emblem(a), r.x + 15, r.y + 12, 20);
            c.text(r.x + 44, r.y + 13, Bold, key, a.name());
        }
        for op in ws::CONTROLS {
            let area = op.hit_area(a, r);
            let hot = active && area.hit(self.position);
            let col = if hot && op == Control::Close {
                WHITE
            } else {
                key
            };
            if hot {
                c.flat(
                    area,
                    8,
                    if op == Control::Close {
                        0xdb3858
                    } else {
                        p.tile
                    },
                );
            }
            let (x, y) = (area.cx(), area.y + 14);
            match op {
                Control::Minimize => c.line((x - 5, y + 3), (x + 5, y + 3), 2, col),
                Control::Maximize => lines(
                    c,
                    x,
                    y,
                    &[(-5, -5), (5, -5), (5, 5), (-5, 5), (-5, -5)],
                    2,
                    col,
                ),
                Control::Close => {
                    c.line((x - 4, y - 4), (x + 4, y + 4), 2, col);
                    c.line((x - 4, y + 4), (x + 4, y - 4), 2, col);
                }
            }
        }
        match a {
            Terminal => {
                let (scroll, input) = self.shell.contents();
                let count = ((r.h - 111) / 22).clamp(1, 12) as usize;
                for (i, s) in scroll.rev().take(count).enumerate() {
                    c.text(
                        r.x + 21,
                        r.bottom() - 87 - i as i32 * 22,
                        Mono,
                        if s.starts_with("seven >") {
                            p.accent
                        } else {
                            p.ink
                        },
                        s,
                    );
                }
                c.flat(rect(r.x + 12, r.bottom() - 54, r.w - 24, 40), 11, p.tile);
                c.text(r.x + 21, r.bottom() - 44, Mono, p.accent, "seven >");
                c.text(r.x + 93, r.bottom() - 44, Mono, p.ink, input);
                if top {
                    c.flat(
                        rect(r.x + 94 + Mono.width(input), r.bottom() - 43, 2, 18),
                        0,
                        p.accent,
                    );
                }
            }
            Navegador | Site1 | Site2 | Site3 | Site4 => (),
            Lixeira => self.draw_trash(c, p, r, active),
            Notas => self.notes(c, p, r, top),
            Calculadora => {
                let val = self.calc.display();
                let size = if Big.width(val.text()) > r.w - 44 {
                    Title
                } else {
                    Big
                };
                c.text(
                    r.x + 21,
                    r.y + 53,
                    Small,
                    p.sub,
                    self.calc.expression().text(),
                );
                c.text(
                    r.right() - 21 - size.width(val.text()),
                    r.y + 68,
                    size,
                    p.ink,
                    val.text(),
                );
                for (idx, b) in ws::BUTTONS.into_iter().enumerate() {
                    let cell = ws::button(r, idx);
                    let special = idx % 4 == 3 || idx == 18;
                    let mut color = if special { p.accent } else { p.tile };
                    if active && cell.hit(self.position) {
                        color = mix(color, p.ink, 36);
                    }
                    c.flat(cell, 11, color);
                    let mut buf = [0; 4];
                    let label = match b {
                        b'S' => "+/-",
                        b'<' => "Apagar",
                        b'*' => "×",
                        b'/' => "÷",
                        b'%' => "Resto",
                        _ => char::from(b).encode_utf8(&mut buf),
                    };
                    c.center(
                        cell,
                        if label.len() > 3 { Small } else { Title },
                        if special { p.on } else { p.ink },
                        label,
                    );
                }
            }
            Arquivos => {
                let files = sys.board.lines();
                c.text(
                    r.x + 22,
                    r.y + 56,
                    Small,
                    p.sub,
                    "Aplicativos    /    Abra com dois cliques",
                );
                for (i, (name, len)) in files.items.iter().enumerate() {
                    let row = ws::file_row(r, i);

                    c.flat(
                        row,
                        12,
                        if active && row.hit(self.position) {
                            mix(p.tile, p.accent, 35)
                        } else {
                            p.tile
                        },
                    );
                    paint(c, document(i), row.x + 14, row.y + 6, 36);
                    c.text(row.x + 64, row.y + 17, Body, p.ink, name);
                    c.text(
                        row.right() - Small.width(len) - 16,
                        row.y + 19,
                        Small,
                        p.sub,
                        len,
                    );
                }
                c.text(
                    r.x + 23,
                    r.bottom() - 45,
                    Small,
                    p.sub,
                    Line::format(format_args!("{} / {}", files.page, files.count)).text(),
                );
                if files.count > 1 {
                    let b = ws::page_button(r);
                    c.flat(b, 12, p.accent);
                    c.center(b, Bold, p.on, "Próxima página");
                }
            }
            Busca => {
                let q = self.search.string();
                let area = rect(r.x + 18, r.y + 55, r.w - 36, 39);
                c.flat(area, 12, p.tile);
                magnifier(c, area.x + 19, area.y + 18, 7, 2, p.accent);
                c.text(
                    area.x + 41,
                    area.y + 9,
                    Body,
                    if q.is_empty() { p.sub } else { p.ink },
                    if q.is_empty() {
                        "Buscar apps e arquivos"
                    } else {
                        q
                    },
                );
                let results = self.results(sys);
                let files = sys.board.lines();
                if results[0].is_none() {
                    c.text(r.x + 28, r.y + 132, Body, p.sub, "Nenhum resultado");
                }
                for (i, item) in results.into_iter().flatten().enumerate() {
                    let row = ws::search_row(r, i);
                    let (label, kind) = match item {
                        Item::Site(i) => (
                            browser_ui::fit(Bold, site::host(&self.user.sites()[i]), 220),
                            "Aplicativo",
                        ),
                        Item::Application(app) => (app.name(), "Aplicativo"),
                        Item::File(id) => (files.items[id].0, "Arquivo"),
                    };
                    if i == 0 || active && row.hit(self.position) {
                        c.flat(row, 10, mix(p.tile, p.accent, 29));
                    }
                    match item {
                        Item::Site(i) => {
                            let width = if row.h >= 36 { 32 } else { 20 };
                            site_icon::paint_site(
                                c,
                                &self.user.sites()[i],
                                row.x + 29 - width / 2,
                                row.y + (row.h - width) / 2,
                                width,
                            );
                        }
                        Item::Application(a) => {
                            let width = if row.h >= 36 { 32 } else { 20 };
                            paint(
                                c,
                                emblem(a),
                                row.x + 29 - width / 2,
                                row.y + (row.h - width) / 2,
                                width,
                            );
                        }
                        Item::File(i) => {
                            paint(c, document(i), row.x + 17, row.y + (row.h - 28) / 2, 24)
                        }
                    }
                    c.text(row.x + 57, row.y + (row.h - 17) / 2, Bold, p.ink, label);
                    c.text(
                        row.right() - Small.width(kind) - 15,
                        row.y + (row.h - 17) / 2,
                        Small,
                        p.sub,
                        kind,
                    );
                }
            }
            Ajustes => {}
        }
    }

    fn notes(&self, c: &mut Canvas, p: &Palette, r: Rect, top: bool) {
        let text = self.user.note.string();
        let page = rect(r.x + 22, r.y + 62, r.w - 44, r.h - 132);
        if text.is_empty() {
            c.text(page.x + 4, page.y, Body, p.sub, "Escreva sua nota aqui");
        }
        // Guardar só os inícios das linhas visíveis. Deslocamentos permanecem
        // em fronteiras UTF-8 mesmo ao apagar a última letra acentuada.
        let limit = ((page.h / 23) as usize).clamp(1, 96);
        let mut start = [0usize; 96];
        let (mut n, mut width) = (0usize, 0);
        for (offset, ch) in text.char_indices() {
            let step = Body.width(ch.encode_utf8(&mut [0; 4]));
            if ch == '\n' || width + step > page.w - 3 {
                n += 1;
                start[n % limit] = offset + usize::from(ch == '\n');
                width = 0;
            }
            if ch != '\n' {
                width += step;
            }
        }
        for (row, idx) in ((n + 1).saturating_sub(limit)..=n).enumerate() {
            let from = start[idx % limit];
            let to = if idx == n {
                text.len()
            } else {
                start[(idx + 1) % limit]
            };
            let line = text[from..to].trim_end_matches('\n');
            let y = page.y + row as i32 * 23;
            c.text(page.x, y, Body, p.ink, line);
            if top && idx == n {
                c.flat(rect(page.x + Body.width(line), y + 2, 2, 18), 1, p.accent);
            }
        }
        c.flat(rect(r.x + 20, r.bottom() - 66, r.w - 40, 1), 0, p.edge);
        c.text(
            r.x + 22,
            r.bottom() - 44,
            Small,
            p.sub,
            if text.len() == 960 {
                "Limite da nota atingido"
            } else {
                self.user.status()
            },
        );
        if self.user.writable() {
            let b = ws::save_button(r);
            c.flat(b, 10, if self.user.dirty { p.accent } else { p.tile });
            c.center(
                b,
                Bold,
                if self.user.dirty { p.on } else { p.sub },
                if self.user.dirty { "Salvar" } else { "Salvo" },
            );
        }
    }

    fn installation(&self, c: &mut Canvas, p: &Palette) {
        use crate::installer::{action, bounds, cancel, check, Phase::*};
        let (w, h) = self.bounds();
        if self.setup.media.is_some() {
            return self.format_page(c, p, self.setup.panel(w, h));
        }
        let r = bounds(w, h);
        let phase = self.setup.phase;
        c.glass(rect(0, 0, w, h), 0, 0x091129, 54);
        c.shadow(r, 24);
        c.flat(r, 24, p.edge);
        c.flat(r.inset(1), 23, p.pane);
        paint(c, Icon::Brand, r.x + 26, r.y + 24, 32);
        let gpt = self.setup.gpt || self.user.large_disk() || self.setup.progress.is_some();
        let (title, sub, detail) = match phase {
            Destination | Selected => return,
            Choose | Confirm => (
                "Instalar Seven Genesis",
                "O sistema vai usar o disco virtual preparado para esta VM.",
                "Português (Brasil)    ·    Teclado ABNT2",
            ),
            Busy => (
                "Instalando o sistema",
                "Aguarde a gravação e a conferência do disco.",
                "Mantenha a máquina virtual ligada até terminar.",
            ),
            Success => (
                "Instalação concluída",
                "O disco de inicialização foi gravado e conferido.",
                "Ejete a ISO e reinicie a máquina virtual pelo disco.",
            ),
            Refused if self.setup.conflict => (
                "Disco em uso",
                "O disco contém dados diferentes dos da instalação.",
                "Escolha um disco virtual vazio preparado para o Seven Genesis.",
            ),
            Refused => (
                "Instalação interrompida",
                "Não foi possível confirmar a imagem ou o destino.",
                "Confira a mídia antes de tentar de novo.",
            ),
            Menu | Recovery | Unavailable | Off => return,
        };
        c.text(r.x + 68, r.y + 28, Title, p.ink, title);
        c.text(r.x + 29, r.y + 77, Body, p.ink, sub);
        c.text(r.x + 29, r.y + 108, Small, p.sub, detail);
        let disk = rect(r.x + 28, r.y + 150, r.w - 56, 54);
        c.flat(disk, 12, p.tile);
        paint(c, Icon::Disk, disk.x + 16, disk.y + 11, 32);
        c.text(
            disk.x + 66,
            disk.y + 18,
            Bold,
            p.ink,
            if gpt {
                "Seven Genesis   ·   ZFS"
            } else {
                "Disco virtual de testes"
            },
        );
        c.text(
            disk.right() - 84,
            disk.y + 18,
            Bold,
            p.ink,
            if gpt { "500 MiB" } else { "8 MiB" },
        );
        if matches!(phase, Choose | Confirm) {
            let row = check(r);
            let cell = rect(row.x, row.y + 10, 22, 22);
            c.flat(cell, 6, p.accent);
            if phase == Choose {
                c.flat(cell.inset(2), 4, p.pane);
            } else {
                lines(c, cell.x, cell.y, &[(5, 11), (9, 15), (17, 6)], 3, p.on);
            }
            c.text(
                row.x + 34,
                row.y + 12,
                Small,
                p.ink,
                "Conferi o disco e autorizo a instalação nesta VM.",
            );
            c.flat(cancel(r), 12, p.tile);
            c.center(cancel(r), Bold, p.ink, "Cancelar");
        }
        if phase == Success && self.setup.media.is_some() {
            c.flat(cancel(r), 12, p.tile);
            c.center(cancel(r), Bold, p.ink, "Desligar");
        }
        if let Some(item) = self.setup.progress {
            let row = rect(disk.x, disk.bottom() + 34, disk.w, 26);
            c.text(row.x, row.y, Bold, p.ink, item.label());
            let count = alloc::format!("Etapa {} de 3   ·   {}%", item.pass, item.percent);
            c.text(
                row.right() - Small.width(&count),
                row.y,
                Small,
                p.sub,
                &count,
            );
            let bar = rect(row.x, row.bottom() + 9, row.w, 9);
            c.flat(bar, 5, p.tile);
            let fill = bar.w * i32::from(item.percent) / 100;
            if fill > 0 {
                c.flat(rect(bar.x, bar.y, fill, bar.h), 5, p.accent);
            }
        } else if phase == Busy {
            c.center(
                rect(r.x, r.y + 238, r.w, 38),
                Bold,
                p.accent,
                "Verificando os dados do sistema...",
            );
        } else {
            let b = action(r);
            let label = match phase {
                Choose | Confirm => "Instalar",
                Success if self.setup.media.is_some() => "Reiniciar",
                Refused if self.setup.media.is_some() => "Voltar",
                Success | Refused => "Continuar",
                _ => return,
            };
            c.flat(b, 12, if phase == Choose { p.tile } else { p.accent });
            c.center(b, Bold, if phase == Choose { p.sub } else { p.on }, label);
        }
    }
}
