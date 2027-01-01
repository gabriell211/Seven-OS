//! Painel nativo. Os retângulos vêm do mesmo Layout usado para o mouse.
#![forbid(unsafe_code)]
use super::*;
#[path = "appearance.rs"]
mod appearance;
use settings::{Layout, COLORS, NAMES};
const NAV: [Icon; 10] = [
    Icon::Home,
    Icon::System,
    Icon::Network,
    Icon::Devices,
    Icon::Style,
    Icon::Spaces,
    Icon::Apps,
    Icon::Access,
    Icon::Security,
    Icon::Updates,
];
const BLUE: u32 = 0x087aff;
fn boxy(c: &mut Canvas, p: &Palette, r: Rect) {
    c.glass(r, 11, p.sub, 100);
    c.flat(r.inset(1), 10, mix(p.pane, p.tile, 105));
}
fn check(c: &mut Canvas, x: i32, y: i32) {
    lines(c, x, y, &[(-5, 0), (-2, 3), (5, -4)], 2, WHITE);
}
fn circle(c: &mut Canvas, x: i32, y: i32, r: i32, col: u32) {
    c.flat(rect(x - r, y - r, 2 * r, 2 * r), r, col);
}
fn switch(c: &mut Canvas, r: Rect, on: bool) {
    let x = r.right() - 49;
    let y = r.y + r.h / 2;
    c.flat(
        rect(x, y - 10, 39, 20),
        10,
        if on { BLUE } else { 0x4b5871 },
    );
    circle(c, x + if on { 29 } else { 10 }, y, 8, WHITE);
}
fn slider(c: &mut Canvas, r: Rect, amount: u8, col: u32) {
    let x = r.x + r.w * amount as i32 / 100;
    let y = r.y + r.h / 2;
    c.flat(rect(r.x, y - 4, r.w, 8), 4, 0x475270);
    if x > r.x {
        c.flat(rect(r.x, y - 4, x - r.x, 8), 4, col);
    }
    circle(c, x, y, 8, WHITE);
}
fn photo(c: &mut Canvas, r: Rect, variant: u8, rad: i32) {
    for y in 0..r.h {
        let dy = (rad - y.min(r.h - 1 - y)).max(0);
        let skip = rad - (rad * rad - dy * dy).isqrt();
        for x in skip..r.w - skip {
            let (u, v, w, h) = (x as usize, y as usize, r.w as usize, r.h as usize);
            let color = if variant == 0 {
                wallpaper::lake(u, v, w, h)
            } else {
                static COVERS: &[u8; 288 * 162 * 9] =
                    include_bytes!(concat!(env!("OUT_DIR"), "/previews.rgb"));
                let a = (((variant as usize - 1) * 162 + v * 162 / h) * 288 + u * 288 / w) * 3;
                u32::from_be_bytes([0, COVERS[a], COVERS[a + 1], COVERS[a + 2]])
            };
            c.dot(r.x + x, r.y + y, color, 256)
        }
    }
}
fn hero(c: &mut Canvas, p: &Palette, l: Layout, owner: &str) {
    let r = l.block(20, 92, 665, 187);
    c.flat(r, 17, p.edge);
    c.gradient(r.inset(1), 16, 0x113572, 0x0a1935, 256);
    for y in 2..r.h - 2 {
        let v = y * 188 / r.h;
        for x in 2..r.w - 2 {
            let u = x * 665 / r.w;
            let side = x.min(r.w - 1 - x);
            let edge = y.min(r.h - 1 - y);
            if side < 16 && edge < 16 && (16 - side).pow(2) + (16 - edge).pow(2) > 196 {
                continue;
            }
            let beam = (v - 140 + u * u / 2370).abs();
            let light = (155 - beam * 3).clamp(0, 155) * (u.min(350)) / 350;
            let shadow = ((v - 114).abs() + u / 6).min(130);
            let base = mix(0x0c1835, 0x2152a4, shadow as u32);
            let floor = if v > 168 {
                (36 - (v - 172).abs() * 2).max(0) * u / 130
            } else {
                0
            };
            let shade = mix(base, 0x5392ff, light as u32);
            c.dot(
                r.x + x,
                r.y + y,
                mix(shade, 0x8ec2ff, floor.min(180) as u32),
                256,
            );
        }
    }
    // Perspectiva do monitor. A cena usa o mesmo recurso RGB da mesa.
    let b = |x, y, w, h| l.block(20 + x, 92 + y, w, h);
    c.glass(b(358, 164, 278, 17), 10, 0x00051a, 117);
    c.gradient(b(448, 133, 28, 36), 3, 0x060b1a, 0x4e699c, 256);
    c.gradient(b(408, 167, 101, 6), 3, 0x9cbeda, 0x081224, 256);
    let monitor = b(358, 14, 183, 136);
    for x in 0..monitor.w {
        let y0 = (monitor.w - x) * monitor.h / monitor.w / 5;
        let h = monitor.h - y0;
        for j in 0..h {
            let color = if x == 0 || j == 0 || x == monitor.w - 1 || j == h - 1 {
                0x91b6ea
            } else if x < 5 || j < 4 || x >= monitor.w - 5 || j >= h - 7 {
                0x030718
            } else {
                wallpaper::lake(x as usize, j as usize, monitor.w as usize, h as usize)
            };
            c.dot(monitor.x + x, monitor.y + y0 + j, color, 256);
        }
    }
    let tower = b(552, 21, 83, 150);
    c.flat(tower, 9, 0x8398c9);
    c.gradient(tower.inset(1), 8, 0x576d9c, 0x050c19, 256);
    let face = b(552, 21, 48, 150);
    c.gradient(face.inset(1), 6, 0x1a2745, 0x040716, 256);
    c.gradient(b(606, 27, 26, 138), 5, 0x1e3256, 0x04091b, 256);
    for y in (face.y + face.h / 2..face.bottom() - 7).step_by(4) {
        for x in (face.x + 4..face.right() - 3).step_by(4) {
            c.dot(x + (y / 4) % 2, y, 0x435788, 133);
        }
    }
    let x = face.cx();
    let y = face.y + face.h / 3;
    paint(c, Icon::Brand, x - 10, y - 10, 20);
    let wide = r.w > 552;
    let text = Line::format(format_args!("PC de {owner}"));
    let available = r.w / 2 - 28;
    let title = if wide && Big.width(text.text()) < available {
        Big
    } else {
        Title
    };
    c.text(
        r.x + if wide { 36 } else { 15 },
        r.y + r.h / 5,
        title,
        WHITE,
        browser_ui::fit(title, text.text(), available),
    );
    let y = r.y + r.h * 49 / 100;
    let x = r.x + if wide { 48 } else { 22 };
    circle(c, x, y, 10, 0x40d59e);
    check(c, x, y);
    c.text(
        x + 17,
        y - 9,
        if wide { Body } else { Small },
        WHITE,
        "Sessão local",
    );
    let about = l.block(56, 211, 155, 32);
    c.glass(about, 8, WHITE, 44);
    c.center(
        about.offset(-7, 0),
        Small,
        WHITE,
        if about.w > 130 {
            "Sobre o sistema"
        } else {
            "Sistema"
        },
    );
    lines(
        c,
        about.right() - 14,
        about.y + about.h / 2,
        &[(-2, -4), (2, 0), (-2, 4)],
        2,
        WHITE,
    );
}
impl Desktop {
    pub(super) fn control_center(&self, c: &mut Canvas, base: &Palette, r: Rect, sys: &System) {
        let l = Layout(r);
        let cfg = &self.cfg;
        let wide = r.w >= 880;
        let side = l.side();
        let light = self.light();
        let panel = if self.user.contrast {
            base.pane
        } else if light {
            0xf7f9ff
        } else {
            0x0b132c
        };
        let aside = if self.user.contrast {
            base.pane
        } else if light {
            0xe4ebfa
        } else {
            0x182649
        };
        let p = &Palette {
            pane: panel,
            ..*base
        };
        c.flat(r.inset(1), 18, panel);
        c.flat(rect(r.x + 1, r.y + 1, side - 1, r.h - 2), 18, aside);
        c.flat(rect(r.x + side - 19, r.y + 1, 19, r.h - 2), 0, aside);
        c.glass(rect(r.x + side, r.y + 1, 1, r.h - 2), 0, p.edge, 105);
        let header_y = r.y + if r.h < 430 { 7 } else { 27 };
        if light {
            paint(c, Icon::Settings, r.x + 16, header_y - 1, 32);
        } else {
            paint(
                c,
                Icon::GearWhite,
                r.x + if wide { 24 } else { 11 },
                header_y,
                28,
            );
        }
        c.text(
            r.x + if wide { 64 } else { 46 },
            header_y + 3,
            if wide { Title } else { Bold },
            p.ink,
            "Configurações",
        );
        let search = l.search();
        boxy(c, p, search);
        if cfg.writing {
            c.flat(search, 11, BLUE);
            c.flat(search.inset(2), 9, p.tile);
        }
        magnifier(c, search.x + 17, search.y + 14, 5, 2, p.ink);
        let mut text = if cfg.query.string().is_empty() {
            if cfg.writing {
                "|"
            } else {
                "Buscar ajustes"
            }
        } else {
            cfg.query.string()
        };
        while Small.width(text) > search.w - 39 {
            if let Some(first) = text.chars().next() {
                text = &text[first.len_utf8()..];
            } else {
                break;
            }
        }
        c.text(search.x + 34, search.y + 7, Small, p.ink, text);
        if cfg.writing && !cfg.query.string().is_empty() {
            c.flat(
                rect(search.x + 35 + Small.width(text), search.y + 8, 1, 15),
                0,
                p.ink,
            );
        }
        let acc = l.account();
        if acc.h > 38 {
            let cy = acc.y + acc.h / 2;
            let height = 40.min(acc.h - 3);
            let avatar = rect(acc.x + 3, cy - height / 2, height, height);
            c.gradient(avatar, height / 2, 0x779bff, 0x3429eb, 256);
            let mut buf = [0; 4];
            c.center(
                avatar,
                Title,
                WHITE,
                self.user.profile_initial().encode_utf8(&mut buf),
            );
            c.text(
                acc.x + 52,
                cy - 20,
                Bold,
                p.ink,
                browser_ui::fit(Bold, self.user.profile_name(), acc.w - 72),
            );
            c.text(acc.x + 52, cy - 1, Small, p.sub, "Perfil local");
            if wide {
                lines(
                    c,
                    acc.right() - 8,
                    cy,
                    &[(-3, -5), (2, 0), (-3, 5)],
                    2,
                    p.ink,
                );
            }
        }
        let first = l.line(0);
        c.glass(rect(search.x, first.y - 9, search.w, 1), 0, p.sub, 66);
        let selected = if matches!(cfg.page, 13..=16) {
            3
        } else {
            cfg.page
        };
        for (i, id) in cfg.entries().enumerate() {
            let row = l.line(i);
            let cy = row.y + row.h / 2;
            if id == selected
                || (self.pointer && row.hit(self.position) && self.windows.top() == Some(Ajustes))
            {
                c.glass(
                    row.inset(1),
                    9,
                    if light { 0x448aff } else { 0x628cef },
                    if id == selected { 129 } else { 56 },
                );
            }
            let mut x = row.x + 9;
            if row.h >= 28 {
                paint(c, NAV[id], x + 3, cy - 14, 28);
                x += if wide { 49 } else { 38 };
            }
            let name = if id == 8 && side < 246 {
                "Privacidade"
            } else if id == 2 && side < 202 {
                "Rede"
            } else {
                NAMES[id]
            };
            c.text(
                x,
                cy - 9,
                if selected == id && side >= 250 && id != 8 {
                    Bold
                } else {
                    Small
                },
                p.ink,
                name,
            );
        }
        if cfg.entries().next().is_none() {
            c.text(first.x + 9, first.y + 7, Small, p.sub, "Nenhum ajuste");
        }
        let title = if cfg.page == 16 {
            self.office.devices[self.office.selected].name()
        } else if cfg.page == 14 {
            "Impressoras e scanners"
        } else if cfg.page == 15 {
            "Scanner"
        } else if cfg.page == 13 {
            "Relatório do sistema"
        } else if cfg.page == 12 {
            "Usuários"
        } else if cfg.page == 11 {
            self.folder_title()
        } else if cfg.page == 10 {
            "Perfil local"
        } else if cfg.gallery {
            "Papéis de parede"
        } else {
            NAMES[cfg.page]
        };
        let origin = l.block(24, 43, 600, 38);
        let font = if wide && (cfg.page != 4 || Big.width(title) < l.block(0, 0, 174, 1).w) {
            Big
        } else {
            Title
        };
        c.text(
            origin.x,
            origin.y
                + (origin.h
                    - if wide && (cfg.page != 4 || Big.width(title) < l.block(0, 0, 174, 1).w) {
                        36
                    } else {
                        24
                    })
                    / 2,
            font,
            p.ink,
            title,
        );
        match cfg.page {
            0 => self.overview_settings(c, p, l),
            4 => self.appearance(c, p, l),
            _ => self.details(c, p, l, sys),
        }
    }

    fn overview_settings(&self, c: &mut Canvas, p: &Palette, l: Layout) {
        hero(c, p, l, self.user.first_name());
        let wide = l.0.w >= 880;
        let quick = l.block(24, 294, 500, 36);
        c.text(
            quick.x,
            quick.y,
            if wide { Title } else { Bold },
            p.ink,
            "Acesso rápido",
        );
        for (i, (name, icon)) in [("Wi-Fi", Icon::Network), ("Bluetooth", Icon::Bluetooth)]
            .into_iter()
            .enumerate()
        {
            let row = l.block(
                if i == 0 { 20 } else { 353 },
                334,
                if i == 0 { 320 } else { 332 },
                61,
            );
            boxy(c, p, row);
            let y = row.y + row.h / 2;
            paint(c, icon, row.x + 12, y - 14, 28);
            c.text(row.x + 49, y - 18, Bold, p.ink, name);
            c.text(row.x + 49, y, Small, p.sub, "Indisponível");
            switch(c, row, false);
        }
        for (i, name) in ["Brilho", "Volume"].into_iter().enumerate() {
            let row = l.block(
                if i == 0 { 20 } else { 353 },
                406,
                if i == 0 { 320 } else { 332 },
                67,
            );
            boxy(c, p, row);
            let y = row.y + row.h / 3;
            let x = row.x + 23;
            if i == 0 {
                circle(c, x, y, 5, p.ink);
                circle(c, x, y, 3, p.tile);
                for (dx, dy) in [(9, 0), (6, 6), (0, 9), (-6, 6)] {
                    for s in [-1, 1] {
                        c.line((x + s * dx, y + s * dy), (x + s * dx, y + s * dy), 2, p.ink);
                    }
                }
            } else if self.output.is_some() {
                speaker(c, x, y, p.ink, self.volume());
            } else {
                speaker(c, x, y, p.sub, 0);
            }
            c.text(x + 20, y - 9, Bold, p.ink, name);
            let amount = if i == 0 {
                self.look().brightness
            } else {
                self.volume()
            };
            let level = Line::format(format_args!("{amount}%"));
            let value = if i == 0 || self.output.is_some() {
                level.text()
            } else {
                "Sem saída"
            };
            c.text(
                row.right() - Small.width(value) - 17,
                y - 9,
                Small,
                p.sub,
                value,
            );
            if i == 0 {
                slider(c, l.slider(true), self.look().brightness, BLUE);
            } else if self.output.is_some() {
                slider(c, l.volume(), amount, BLUE);
            } else {
                c.flat(
                    rect(row.x + 18, row.y + row.h * 2 / 3, row.w - 36, 7),
                    4,
                    p.edge,
                );
            }
        }
        let r = l.block(20, 485, 665, 60);
        boxy(c, p, r);
        paint(c, Icon::Disk, r.x + 16, r.y + (r.h - 32) / 2, 32);
        let y = r.y + r.h / 3;
        c.text(r.x + 58, y - 9, Bold, p.ink, "Armazenamento");
        let value = Line::format(format_args!(
            "Notas   {} de {} bytes",
            self.user.note.string().len(),
            self.user.note_limit()
        ));
        let text = value.text();
        c.text(
            r.right() - Small.width(text) - 24,
            y - 9,
            Small,
            p.sub,
            text,
        );
        let base = rect(r.x + 58, r.y + r.h * 2 / 3, r.w - 83, 8);
        lines(c, r.right() - 13, y, &[(-2, -4), (2, 0), (-2, 4)], 2, p.sub);
        c.flat(base, 4, p.edge);
        let used = self.user.note.string().len() as i32;
        if used != 0 {
            c.flat(
                rect(
                    base.x,
                    base.y,
                    (used * base.w / self.user.note_limit() as i32).max(4),
                    8,
                ),
                4,
                BLUE,
            );
        }
    }
}
