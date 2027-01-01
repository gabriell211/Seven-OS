//! Aparência e informações locais de cada seção das Configurações.
#![forbid(unsafe_code)]
use super::*;
impl Desktop {
    fn people_view(&self, c: &mut Canvas, p: &Palette, l: Layout) {
        let count = self.visible_users();
        let first = l.person(0);
        let last = l.person(count - 1);
        let block = rect(first.x, first.y, first.w, last.bottom() - first.y);
        let accent = COLORS[self.look().accent as usize];
        boxy(c, p, block);
        for i in 0..count {
            let id = self.visible_user(i);
            let (name, role) = self.user.account(id);
            let r = l.person(i);
            let cy = r.y + r.h / 2;
            let selected = id == self.cfg.people.selected;
            if selected
                || (self.pointer && r.hit(self.position) && self.windows.top() == Some(Ajustes))
            {
                c.glass(r.inset(3), 9, accent, if selected { 60 } else { 29 });
            }
            if i > 0 {
                c.glass(rect(r.x + 55, r.y, r.w - 69, 1), 0, p.sub, 47);
            }
            let h = (r.h - 10).min(36);
            let avatar = rect(r.x + 12, cy - h / 2, h, h);
            let shade = COLORS[id % COLORS.len()];
            c.gradient(
                avatar,
                h / 2,
                mix(shade, WHITE, 76),
                mix(shade, 0x141e58, 103),
                256,
            );
            let mut buf = [0; 4];
            c.center(
                avatar,
                Bold,
                WHITE,
                name.chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .next()
                    .unwrap_or('?')
                    .encode_utf8(&mut buf),
            );
            let x = avatar.right() + 12;
            let wide = r.w > 440 && r.h >= 46;
            let current = id == self.user.current_user();
            let end = r.right() - if selected { 43 } else { 18 };
            let label = if current && wide {
                "Sessão atual"
            } else {
                role
            };
            c.text(
                x,
                cy - if wide { 18 } else { 9 },
                Bold,
                p.ink,
                browser_ui::fit(Bold, name, end - x - Small.width(label) - 14),
            );
            if wide {
                c.text(x, cy + 1, Small, p.sub, role);
            }
            if !wide || current {
                c.text(end - Small.width(label), cy - 9, Small, p.sub, label);
            }
            if selected {
                lines(
                    c,
                    r.right() - 22,
                    cy,
                    &[(-5, 0), (-1, 4), (6, -4)],
                    2,
                    p.ink,
                );
            }
        }
        let note = if !self.cfg.notice.is_empty() {
            self.cfg.notice
        } else if self.user.guest() {
            "Seus arquivos serão descartados ao sair."
        } else if self.user.admin() {
            "Selecione uma conta para gerenciar o acesso."
        } else {
            "Você pode alterar seu PIN."
        };
        c.text(
            first.x + 6,
            last.bottom() + 8,
            Small,
            p.sub,
            browser_ui::fit(Small, note, first.w - 12),
        );
        for i in 0..4 {
            if let Some((label, _)) = self.account_action(i) {
                let r = l.people_button(i);
                let active = i == 3;
                let bg = if active { 0x0967ce } else { p.tile };
                c.flat(r, r.h / 2, bg);
                if self.pointer && r.hit(self.position) {
                    c.glass(r, r.h / 2, accent, 59);
                }
                let font = if Bold.width(label) + 10 <= r.w {
                    Bold
                } else {
                    Small
                };
                c.center(r, font, if active { WHITE } else { p.ink }, label);
            }
        }
    }

    pub(super) fn appearance(&self, c: &mut Canvas, p: &Palette, l: Layout) {
        let cfg = &self.cfg;
        let wide = l.0.w > 885;
        let draft = cfg.draft;
        let color = COLORS[draft.accent as usize];
        if cfg.gallery {
            for i in 0..4 {
                let area = l.block(20 + (i % 2) * 338, 95 + (i / 2) * 222, 325, 208);
                photo(c, area, i as u8, 10);
                let label = ["Lago", "Aurora", "Ondas", "Dunas"][i as usize];
                c.flat(rect(area.x + 9, area.bottom() - 33, 92, 25), 8, 0x111934);
                c.text(area.x + 18, area.bottom() - 29, Bold, WHITE, label);
            }
            return;
        }
        let sp = l.spaces();
        boxy(c, p, sp);
        let space = if cfg.target == 0 && wide {
            "Espaço pessoal"
        } else {
            spaces::TITLES[cfg.target]
        };
        if wide {
            let x = sp.x + 24;
            let y = sp.y + sp.h / 2;
            lines(
                c,
                x,
                y,
                &[(-9, -2), (0, -7), (9, -2), (0, 3), (-9, -2)],
                2,
                p.ink,
            );
            lines(c, x, y, &[(-9, 3), (0, 8), (9, 3)], 2, p.ink);
        }
        c.center(sp, Small, p.ink, space);
        if sp.w > Small.width(space) + 29 {
            lines(
                c,
                sp.right() - 18,
                sp.y + sp.h / 2,
                &[(-4, -2), (0, 2), (4, -2)],
                2,
                p.ink,
            );
        }
        let pic = l.block(20, 95, 361, 178);
        c.flat(pic, 17, p.edge);
        photo(c, pic.inset(1), draft.paper, 15);
        let left = l.block(30, 102, 61, 11);
        let right = l.block(317, 102, 56, 11);
        for pill in [left, right] {
            c.glass(pill, 6, 0x030d23, 189);
            c.flat(
                rect(pill.x + 8, pill.y + pill.h / 2 - 1, pill.w / 2, 2),
                1,
                0xc1d6ee,
            );
            circle(c, pill.right() - 6, pill.y + pill.h / 2, 2, WHITE);
        }
        let window = l.block(47, 129, 161, 111);
        let light = self.light_theme(draft.theme);
        let tint = if light { 0xeaf5ff } else { 0x0d1530 };
        let detail = if light { 0x8996ac } else { 0x606f8c };
        c.glass(window, 9, tint, 256 - draft.glass as u32 / 2);
        for n in 0..3 {
            circle(c, window.right() - 10 - n * 11, window.y + 9, 2, detail);
        }
        circle(c, window.x + 12, window.y + window.h * 3 / 10, 6, detail);
        c.flat(l.block(79, 157, 23, 4), 2, detail);
        c.flat(l.block(79, 166, 18, 3), 1, detail);
        for n in 0..4 {
            c.flat(
                l.block(59, 183 + 10 * n, 34, 4),
                2,
                if n == 0 { color } else { detail },
            );
        }
        c.flat(l.block(107, 151, 88, 36), 4, detail);
        for n in 0..3 {
            c.flat(l.block(107 + n * 31, 193, 26, 30), 4, detail);
        }
        let tiny = l.block(127, if draft.raised { 105 } else { 251 }, 144, 16);
        c.glass(tiny, 5, tint, 255 - draft.glass as u32);
        let size = (tiny.h - 4).clamp(5, 12);
        let dock = core::iter::once(Icon::Launcher).chain(ws::VISUAL.into_iter().map(emblem));
        for (i, icon) in dock.enumerate() {
            let x = tiny.x + tiny.w * (2 * i as i32 + 1) / 18;
            crate::icons::preview(c, icon, x - size / 2, tiny.y + (tiny.h - size) / 2, size);
        }
        c.flat(l.block(399, 100, 1, 168), 0, p.edge);
        let text = |c: &mut Canvas, x, y, name: &str| {
            let r = l.block(x, y, 50, 22);
            c.text(r.x, r.y, if wide { Body } else { Bold }, p.ink, name);
        };
        text(c, 420, 97, "Tema");
        text(c, 420, 178, "Cor de destaque");
        boxy(c, p, l.block(420, 124, 267, 36));
        let chosen = if draft.theme == 0 {
            usize::from(!self.user.light)
        } else {
            (draft.theme - 1) as usize
        };
        for (i, label) in ["Claro", "Escuro", "Auto"].into_iter().enumerate() {
            let r = l.theme(i).inset(1);
            if chosen == i {
                c.gradient(r, 16, BLUE, 0x0051d2, 256);
            }
            c.center(r, Small, if chosen == i { WHITE } else { p.ink }, label);
        }
        for (i, col) in COLORS.into_iter().enumerate() {
            let r = l.accent(i);
            let (x, y, rad) = (r.cx(), r.y + r.h / 2, (r.w - 6) / 2);
            if color == col {
                circle(c, x, y, rad + 1, p.ink);
            }
            c.gradient(
                rect(x - rad + 1, y - rad + 1, 2 * rad - 2, 2 * rad - 2),
                rad,
                mix(col, WHITE, 46),
                mix(col, 0, 38),
                256,
            );
            if color == col {
                check(c, x, y);
            }
        }
        let heading = l.block(20, 287, 270, 28);
        c.text(
            heading.x,
            heading.y,
            if wide { Title } else { Bold },
            p.ink,
            "Papel de parede",
        );
        let more = l.block(591, 287, 102, 29);
        c.center(
            more.offset(-6, 0),
            Small,
            if self.light() { 0x145bd6 } else { 0x8fd2ff },
            "Ver todos",
        );
        lines(
            c,
            more.right() - 8,
            more.y + more.h / 2,
            &[(-3, -4), (1, 0), (-3, 4)],
            2,
            p.sub,
        );
        for i in 0..4 {
            let r = l.paper(i);
            let on = i == draft.paper as usize;
            c.flat(r, 13, if on { BLUE } else { p.edge });
            photo(c, r.inset(if on { 2 } else { 1 }), i as u8, 11);
            if on {
                let (x, y) = (r.right() - 17, r.bottom() - 17);
                circle(c, x, y, 11, WHITE);
                circle(c, x, y, 9, BLUE);
                check(c, x, y);
            }
        }
        boxy(c, p, l.block(20, 431, 667, 83));
        c.flat(l.block(22, 472, 662, 1), 0, p.edge);
        for (i, (name, icon)) in [
            ("Transparência", Icon::Transparency),
            ("Posição do dock", Icon::DockPosition),
        ]
        .into_iter()
        .enumerate()
        {
            let y = l.block(23, 452 + 41 * i as i32, 604, 1).y;
            if l.0.h > 400 {
                paint(c, icon, heading.x + 17, y - 14, 28);
            }
            c.text(
                heading.x + if l.0.h > 400 { 69 } else { 15 },
                y - 9,
                Small,
                p.ink,
                name,
            );
        }
        slider(c, l.slider(false), draft.glass, color);
        let percent = Line::format(format_args!("{}%", draft.glass));
        c.center(l.block(613, 433, 66, 39), Small, p.ink, percent.text());
        let dir = l.block(557, 479, 118, 29);
        boxy(c, p, dir);
        c.center(
            dir.offset(-7, 0),
            Small,
            p.ink,
            if draft.raised { "Superior" } else { "Inferior" },
        );
        lines(
            c,
            dir.right() - 13,
            dir.y + dir.h / 2,
            &[(-4, -2), (0, 2), (4, -2)],
            2,
            p.ink,
        );
        let apply = l.block(20, 522, 340, 36);
        let mid = apply.y + apply.h / 2;
        c.flat(rect(apply.x + 2, mid - 9, 18, 18), 4, p.sub);
        c.flat(
            rect(apply.x + 3, mid - 8, 16, 16),
            3,
            if cfg.all { BLUE } else { p.pane },
        );
        if cfg.all {
            check(c, apply.x + 11, mid);
        }
        c.text(
            apply.x + 32,
            mid - 9,
            Small,
            p.ink,
            "Aplicar a todos os espaços",
        );
        let save = l.block(517, 524, 171, 32);
        c.gradient(save, 10, BLUE, 0x0043cf, 256);
        let label = if cfg.saved {
            self.user.settings_status()
        } else if wide {
            "Salvar alterações"
        } else {
            "Salvar"
        };
        c.center(save, Bold, WHITE, label);
        if cfg.popup {
            for i in 0..self.count {
                let r = l.choice(i);
                c.flat(r, 5, if i == cfg.target { p.tile } else { p.pane });
                c.center(r, Small, p.ink, spaces::TITLES[i]);
            }
        }
    }

    fn device_icon(c: &mut Canvas, icon: Icon, x: i32, y: i32) {
        let tile = rect(x - 15, y - 15, 30, 30);
        match icon {
            Icon::Keyboard => paint(c, icon, x - 16, y - 16, 32),
            Icon::Desktop => paint(c, Icon::System, x - 14, y - 14, 28),
            Icon::System => {
                c.gradient(tile, 8, 0x63e7b1, 0x069789, 256);
                for d in [-5, 0, 5] {
                    c.flat(rect(x + d - 1, y - 10, 2, 20), 1, WHITE);
                    c.flat(rect(x - 10, y + d - 1, 20, 2), 1, WHITE);
                }
                c.flat(rect(x - 8, y - 8, 16, 16), 4, WHITE);
                c.flat(rect(x - 6, y - 6, 12, 12), 2, 0x139889);
                c.flat(rect(x - 3, y - 3, 6, 6), 1, WHITE);
            }
            Icon::Network => {
                c.gradient(tile, 8, 0x57b6ff, 0x1754e4, 256);
                c.flat(rect(x - 10, y - 8, 20, 14), 3, WHITE);
                c.flat(rect(x - 5, y + 4, 10, 5), 1, WHITE);
                c.flat(rect(x - 8, y - 6, 16, 10), 1, 0x195fdb);
                c.flat(rect(x - 3, y + 2, 6, 5), 1, 0x195fdb);
                for d in [-5, -2, 1, 4] {
                    c.flat(rect(x + d, y - 6, 2, 4), 1, WHITE);
                }
            }
            Icon::Devices => {
                c.gradient(tile, 8, 0xc187ff, 0x7238d8, 256);
                lines(c, x, y, &[(0, 9), (0, -8)], 2, WHITE);
                lines(c, x, y, &[(-3, -6), (0, -10), (3, -6)], 2, WHITE);
                lines(c, x, y, &[(0, 5), (-6, 0), (-6, -3)], 2, WHITE);
                lines(c, x, y, &[(0, 2), (6, -2), (6, -5)], 2, WHITE);
                circle(c, x - 6, y - 3, 2, WHITE);
                circle(c, x, y + 8, 3, WHITE);
                c.flat(rect(x + 4, y - 7, 5, 5), 1, WHITE);
            }
            Icon::Racing => {
                c.gradient(tile, 8, 0xff9861, 0xe93963, 256);
                c.flat(rect(x - 10, y - 6, 20, 11), 5, WHITE);
                for d in [-1, 1] {
                    lines(c, x, y, &[(d * 6, -1), (d * 8, 5)], 6, WHITE);
                }
                c.flat(rect(x - 8, y - 2, 6, 2), 1, 0xc73959);
                c.flat(rect(x - 6, y - 4, 2, 6), 1, 0xc73959);
                circle(c, x + 4, y, 2, 0xc73959);
                circle(c, x + 7, y - 3, 2, 0xc73959);
            }
            _ => {}
        }
    }

    fn printer_icon(c: &mut Canvas, x: i32, y: i32, scanner: bool) {
        let body = rect(x - 17, y - 9, 34, 19);
        c.gradient(body, 5, 0x9daecb, 0x334768, 256);
        c.flat(rect(x - 14, y - 3, 28, 10), 3, 0x132443);
        if scanner {
            c.gradient(rect(x - 16, y - 8, 32, 12), 4, 0xe1f4ff, 0x6cafce, 256);
            c.flat(rect(x - 13, y, 26, 2), 1, 0x00fbef);
        } else {
            c.gradient(rect(x - 11, y - 16, 22, 10), 2, 0xffffff, 0xbad2fa, 256);
            c.flat(rect(x - 13, y - 7, 26, 2), 1, 0x324576);
            c.gradient(rect(x - 11, y + 2, 22, 13), 2, 0x99bedf, 0xffffff, 256);
            for k in 0..3 {
                c.flat(rect(x - 7, y + 5 + k * 3, 13 - 2 * k, 1), 0, 0x567db1);
            }
            c.flat(rect(x + 10, y - 1, 3, 2), 1, 0x73dcff);
        }
    }
    fn office_panel(&self, c: &mut Canvas, p: &Palette, l: Layout) {
        let d = &self.office;
        let ip = d.devices[d.selected].connection();
        let scan = self.cfg.page == 15;
        if scan {
            let paper = l.block(22, 95, 380, 392);
            boxy(c, p, paper);
            if let Some(im) = &d.preview {
                let scale =
                    ((paper.w - 22) * 1024 / im.w as i32).min((paper.h - 22) * 1024 / im.h as i32);
                let (w, h) = (im.w as i32 * scale / 1024, im.h as i32 * scale / 1024);
                for y in 0..h {
                    for x in 0..w {
                        let v = im.pixels
                            [y as usize * im.h / h as usize * im.w + x as usize * im.w / w as usize]
                            as u32;
                        c.dot(
                            paper.cx() - w / 2 + x,
                            paper.y + (paper.h - h) / 2 + y,
                            v * 0x010101,
                            256,
                        );
                    }
                }
            } else {
                c.center(paper, Body, p.sub, "Prévia");
            }
            for (i, msg) in [ip.text(), "Mesa · 75 ppp", "Cinza · Sem TLS", d.notice]
                .into_iter()
                .enumerate()
            {
                let r = l.block(418, 97 + i as i32 * 43, 260, 40);
                c.center(r, Small, p.ink, browser_ui::fit(Small, msg, r.w - 4));
            }
            for (i, msg) in [
                "Digitalizar",
                if d.waiting { "Interromper" } else { "Limpar" },
            ]
            .into_iter()
            .enumerate()
            {
                let r = l.block(425, 290 + i as i32 * 66, 246, 50);
                let active = i == 0 && !d.waiting;
                c.flat(r, 10, if active { p.accent } else { p.tile });
                c.center(r, Bold, if active { p.on } else { p.ink }, msg);
            }
        } else if self.cfg.page == 14 {
            let r = l.row(0);
            let y = r.y + r.h / 2;
            let a = if d.waiting {
                "Interromper"
            } else if d.editing {
                "Adicionar"
            } else {
                "+ Adicionar"
            };
            let button = rect(r.right() - 114, y - 16, 114, 32);
            c.flat(button, 10, p.accent);
            c.center(button, Bold, p.on, a);
            if d.editing {
                let f = rect(r.x, y - 17, r.w - 126, 34);
                c.flat(f, 10, p.accent);
                c.flat(f.inset(2), 8, p.pane);
                let v = d.address.string();
                c.text(
                    f.x + 12,
                    y - 9,
                    Body,
                    if v.is_empty() { p.sub } else { p.ink },
                    if v.is_empty() { "Endereço IPv4" } else { v },
                );
            } else {
                let label = Line::format(format_args!("Dispositivos ({})", d.list().count()));
                c.text(r.x, y - 9, Bold, p.ink, label.text());
            }
            let n = d.list().count();
            if n == 0 {
                let empty = l.block(22, 170, 660, 308);
                boxy(c, p, empty);
                Self::printer_icon(c, empty.cx(), empty.y + empty.h / 2 - 35, false);
                c.center(empty, Body, p.ink, "Nenhuma impressora ou scanner");
                c.center(
                    empty.offset(0, 26),
                    Small,
                    p.sub,
                    "Adicione um dispositivo pelo IP",
                );
            } else {
                let first = l.row(1);
                boxy(
                    c,
                    p,
                    rect(first.x, first.y, first.w, l.row(n).bottom() - first.y),
                );
            }
            for (index, id) in d.list().enumerate() {
                let dev = &d.devices[id];
                let row = l.row(index + 1);
                let cy = row.y + row.h / 2;
                if index > 0 {
                    c.glass(
                        rect(
                            row.x + 59,
                            (l.row(index).bottom() + row.y) / 2,
                            row.w - 78,
                            1,
                        ),
                        0,
                        p.sub,
                        55,
                    );
                }
                Self::printer_icon(c, row.x + 30, cy, !dev.prints());
                let label = dev.connection();
                c.text(row.x + 59, cy - 18, Bold, p.ink, dev.name());
                c.text(row.x + 59, cy + 1, Small, p.sub, label.text());
                if dev.prints() && d.primary == id {
                    let tag = rect(row.right() - 115, cy - 13, 74, 26);
                    c.glass(tag, 13, p.accent, 46);
                    c.center(tag, Small, p.ink, "Padrão");
                }
                lines(
                    c,
                    row.right() - 22,
                    cy,
                    &[(-2, -5), (3, 0), (-2, 5)],
                    2,
                    p.sub,
                );
            }
        } else {
            let dev = &d.devices[d.selected];
            let is_local = d.selected == 0;
            let rows = [
                ("Conexão", ip.text(), ""),
                (
                    "Impressora padrão",
                    if d.selected == d.primary {
                        "Selecionada"
                    } else {
                        "Definir como padrão"
                    },
                    "P",
                ),
                ("Papel", dev.paper(), "T"),
                ("Abrir scanner", "eSCL", "S"),
                (
                    "Última tarefa",
                    if dev.status.is_empty() {
                        "Nenhuma"
                    } else {
                        dev.status
                    },
                    "",
                ),
                (
                    if d.removing {
                        "Confirmar remoção"
                    } else {
                        "Remover da lista"
                    },
                    "",
                    if d.removing { "Enter" } else { "R" },
                ),
            ];
            for (i, (name, value, key)) in rows.into_iter().enumerate() {
                if (!dev.prints() && matches!(i, 1 | 2))
                    || (!dev.scans() && i == 3)
                    || (is_local && i == 5)
                {
                    continue;
                }
                let r = l.row(i);
                let y = r.y + r.h / 2;
                boxy(c, p, r);
                if i == 0 {
                    Self::printer_icon(c, r.x + 28, y, !dev.prints());
                    c.text(r.x + 56, y - 9, Bold, p.ink, value);
                    if !is_local {
                        let s = if r.w >= 450 {
                            "Alterar tipo   M"
                        } else {
                            "Tipo  M"
                        };
                        c.text(r.right() - 18 - Small.width(s), y - 9, Small, p.sub, s);
                    }
                    continue;
                }
                let edge = r.right() - 16 - Small.width(key);
                c.text(
                    r.x + 16,
                    y - 9,
                    Bold,
                    if i == 5 {
                        if self.light() {
                            0xb71a38
                        } else {
                            0xff97aa
                        }
                    } else {
                        p.ink
                    },
                    name,
                );
                c.text(edge, y - 9, Small, p.ink, key);
                let v = browser_ui::fit(Small, value, edge - r.x - Bold.width(name) - 42);
                c.text(edge - 14 - Small.width(v), y - 9, Small, p.sub, v);
            }
        }
        if !scan {
            let r = l.block(258, 502, 422, 43);
            let value = browser_ui::fit(Small, d.notice, r.w);
            c.text(
                r.right() - Small.width(value),
                r.y + r.h / 2 - 9,
                Small,
                p.sub,
                value,
            );
        }
        let back = l.block(22, 502, 290, 43);
        let cy = back.y + back.h / 2;
        lines(c, back.x + 12, cy, &[(3, -5), (-2, 0), (3, 5)], 2, p.ink);
        c.text(
            back.x + 26,
            cy - 9,
            Bold,
            p.ink,
            if self.cfg.page == 14 {
                "Dispositivos"
            } else {
                "Voltar"
            },
        );
    }
    fn system_report(&self, c: &mut Canvas, p: &Palette, l: Layout, sys: &System) {
        let hw = &self.hardware;
        let graphics = hw.graphics_name();
        let rows = [
            (Icon::System, "Gráficos PCI", graphics.text()),
            (
                Icon::Desktop,
                "Saída de vídeo",
                if self.hardware.radeon {
                    "Radeon RV100 · 2D"
                } else if sys.virtio {
                    "VirtIO GPU · 2D"
                } else {
                    "Firmware · 2D"
                },
            ),
            (
                Icon::Network,
                "Ethernet",
                hw.nic.unwrap_or("Sem driver ativo"),
            ),
            (
                Icon::Devices,
                "Controlador USB",
                hw.usb.unwrap_or("Sem driver ativo"),
            ),
            (
                Icon::Keyboard,
                "Teclado USB",
                if hw.keyboard {
                    "Detectado"
                } else {
                    "Não detectado"
                },
            ),
            (
                Icon::Racing,
                "Controle USB",
                if hw.gamepad {
                    "Detectado"
                } else {
                    "Não detectado"
                },
            ),
        ];
        for (i, (icon, key, value)) in rows.into_iter().enumerate() {
            let r = l.row(i);
            let cy = r.y + r.h / 2;
            if i % 2 == 0 {
                let last = l.row(i + 1);
                boxy(c, p, rect(r.x, r.y, r.w, last.bottom() - r.y));
                c.glass(
                    rect(r.x + 54, (r.bottom() + last.y) / 2, r.w - 70, 1),
                    0,
                    p.sub,
                    56,
                );
            }
            let start = if r.h >= 34 && r.w >= 402 {
                Self::device_icon(c, icon, r.x + 29, cy);
                r.x + 56
            } else {
                r.x + 12
            };
            let v = browser_ui::fit(Small, value, r.right() - start - Bold.width(key) - 28);
            c.text(start, cy - 9, Bold, p.ink, key);
            c.text(r.right() - Small.width(v) - 15, cy - 9, Small, p.sub, v);
        }
        let back = l.block(22, 502, 290, 43);
        let cy = back.y + back.h / 2;
        lines(c, back.x + 12, cy, &[(3, -5), (-2, 0), (3, 5)], 2, p.ink);
        c.text(back.x + 26, cy - 9, Bold, p.ink, "Dispositivos");
    }
    pub(super) fn details(&self, c: &mut Canvas, p: &Palette, l: Layout, sys: &System) {
        let page = self.cfg.page;
        if matches!(page, 14..=16) {
            return self.office_panel(c, p, l);
        }
        if page == 13 {
            return self.system_report(c, p, l, sys);
        }
        if page == 12 && self.people_list() {
            return self.people_view(c, p, l);
        }
        let (w, h) = self.bounds();
        let res = Line::format(format_args!("{w} × {h}"));
        let profile = Line::format(format_args!(
            "{} de {} bytes",
            self.user.note.string().len(),
            self.user.note_limit()
        ));
        let cfg = &self.cfg;
        let net = self.network_details();
        let folder = |i| {
            self.shell
                .fs
                .root_folders()
                .nth(cfg.start + i)
                .map_or(("", ""), |name| (name, "Abrir em Arquivos  >"))
        };
        let rows: [(&str, &str); 6] = match page {
            10 | 11 if cfg.editing => [
                if page == 10 {
                    ("Nome", cfg.rename.text())
                } else {
                    ("Pasta", cfg.folder.string())
                },
                ("Salvar", "Enter"),
                ("Cancelar", "Esc"),
                ("", ""),
                ("", ""),
                (cfg.notice, ""),
            ],
            12 => self.user_rows(),
            11 => [
                ("Nova pasta", "N"),
                ("Voltar ao perfil", "<"),
                folder(0),
                folder(1),
                folder(2),
                if self.shell.fs.root_folders().count() > 3 {
                    ("Mais pastas", ">")
                } else {
                    (self.folder_title(), cfg.notice)
                },
            ],
            1 => [
                ("Seven OS Genesis", "0.1.0"),
                ("Inicialização", sys.firmware),
                ("Relógio na barra", "R"),
                ("Vídeo", res.text()),
                ("Bloco de notas", profile.text()),
                ("Ajustes", self.user.settings_status()),
            ],
            2 => [
                ("Conexão", self.net_status()),
                ("IPv4", net[0].text()),
                ("Roteador", net[1].text()),
                ("DNS", net[2].text()),
                ("Ethernet", self.hardware.nic.unwrap_or("Sem driver ativo")),
                (
                    "Renovar DHCP",
                    if cfg.notice.is_empty() {
                        "D"
                    } else {
                        cfg.notice
                    },
                ),
            ],
            3 => [
                ("Teclado ABNT2", "B"),
                ("Mouse", self.hardware.mouse_name()),
                ("Impressoras e scanners", "P   >"),
                ("Armazenamento", self.user.status()),
                (
                    "Áudio",
                    if self.output.is_some() {
                        "AC97   Testar som"
                    } else {
                        "Sem saída"
                    },
                ),
                ("Relatório do sistema", "I   >"),
            ],
            7 => [
                ("Alto contraste", "C"),
                ("Relógio na barra", "R"),
                ("Tema claro", "T"),
                ("Busca", "F1"),
                ("Espaços", "F7"),
                ("Mostrar mesa", "F8"),
            ],
            8 => [
                ("Conta", "Perfil local"),
                ("Dados pessoais", "Sem criptografia"),
                ("Processos x86-64", "Isolamento experimental"),
                ("Rede", self.net_status()),
                ("", ""),
                ("", ""),
            ],
            9 => [
                ("Versão instalada", "Seven Genesis 0.1.0"),
                ("Busca por atualizações", "Indisponível"),
                ("", ""),
                ("", ""),
                ("", ""),
                ("", ""),
            ],
            10 if self.user.pin.is_some() => [
                ("Editar nome · N", self.user.profile_name()),
                ("Notas", self.user.status()),
                if self.user.has_homes() {
                    ("Gerenciar usuários", "G")
                } else {
                    ("Autenticação", "PIN de 4 dígitos")
                },
                ("Bloquear tela", "Super + L"),
                ("Encerrar sessão", "Ctrl + Alt + Del"),
                (self.folder_title(), "P"),
            ],
            10 => [
                ("Perfil local", self.user.profile_name()),
                ("Notas", self.user.status()),
                ("Autenticação", "Indisponível"),
                ("", ""),
                ("", ""),
                ("Pastas da sessão", "P"),
            ],
            _ => [("", ""); 6],
        };
        if page == 6 {
            for (i, a) in DOCK.into_iter().enumerate() {
                let r = l.app(i);
                boxy(c, p, r);
                let size = if r.w >= 230 { 32 } else { 20 };
                paint(c, emblem(a), r.x + 12, r.y + (r.h - size) / 2, size);
                c.text(r.x + size + 22, r.y + r.h / 2 - 9, Bold, p.ink, a.name());
                if r.w > 225 {
                    c.text(r.right() - 74, r.y + r.h / 2 - 9, Small, p.sub, "Abrir  >");
                }
            }
            return;
        }
        for (i, (name, value)) in rows.into_iter().enumerate() {
            let r = l.row(i);
            let y = r.y + r.h / 2;
            if page == 5 && i >= self.count {
                break;
            }
            if page == 5 {
                boxy(c, p, r);
                let (icon, label) = (Icon::Brand, spaces::TITLES[i]);
                paint(c, icon, r.x + 11, y - 16, 32);
                c.text(r.x + 57, y - 9, Bold, p.ink, label);
                c.text(
                    r.right() - 79,
                    y - 9,
                    Small,
                    p.sub,
                    if page == 5 && self.active == i {
                        "Atual"
                    } else {
                        "Abrir  >"
                    },
                );
            } else if !name.is_empty() {
                boxy(c, p, r);
                let flag = match (page, i) {
                    (7, 2) => Some((Icon::Light, self.light())),
                    (7, 0) => Some((Icon::Contrast, self.user.contrast)),
                    (1, 2) | (7, 1) => Some((Icon::Clock, !self.user.hide_clock)),
                    (3, 0) => Some((Icon::Keyboard, self.user.br)),
                    _ => None,
                };
                let x = if let Some((icon, on)) = flag {
                    paint(c, icon, r.x + 12, y - 16, 32);
                    switch(c, r, on);
                    r.x + 56
                } else {
                    r.x + 17
                };
                c.text(x, y - 9, Bold, p.ink, name);
                let value = if matches!(page, 2 | 10..=12) {
                    browser_ui::fit(Small, value, r.right() - x - Bold.width(name) - 32)
                } else {
                    value
                };
                c.text(
                    r.right() - Small.width(value) - if flag.is_some() { 72 } else { 17 },
                    y - 9,
                    Small,
                    p.sub,
                    value,
                );
            }
        }
    }
}
