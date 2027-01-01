//! O assistente usa o mesmo estado, paleta e papel de parede da sessão.
#![forbid(unsafe_code)]
use super::super::welcome::{self as flow, Step::*, Wizard};
use super::*;

use flow::{Field, Form, Menu};

// Orbe de vidro calculado em ponto fixo. O reflexo pertence ao avatar.
fn orb(c: &mut Canvas, form: Form, wizard: Wizard) {
    let r = form.orb();
    let radius = r.w / 2;
    let (cx, cy) = (r.cx(), r.y + radius);
    let base_y = form.back().y - ((form.0.h - 354) / 6).max(12);
    for y in -24_i32..=24 {
        for x in -radius - 5..=radius + 5 {
            let s = x * 256 / radius;
            let t = y * 256 / 14;
            let dist = (s * s + t * t).isqrt();
            let hue = mix(0x00efff, 0xb248ff, (s + 128).clamp(0, 256) as u32);
            let rim = (16 - (dist - 249).abs()).max(0) * 4;
            let core = (228 - s.abs() - t.abs()).clamp(0, 156);
            let alpha = (rim + core).min(256);
            c.dot(cx + x, base_y + y, hue, alpha as u32);
            c.dot(
                cx + x,
                base_y + y,
                WHITE,
                (146 - 3 * s.abs() - 8 * t.abs()).max(0) as u32,
            );
        }
    }
    for y in -radius..=radius {
        for x in -radius..=radius {
            let r2 = x * x + y * y;
            if r2 > (radius + 1) * (radius + 1) {
                continue;
            }
            let edge = ((radius * 8 + 4) - (r2 * 64).isqrt()).clamp(0, 8);
            if edge == 0 {
                continue;
            }
            let u = x * 256 / radius;
            let v = y * 256 / radius;
            let d = (u * u + v * v).isqrt();
            let strength = |n: i32| n.clamp(0, 256) as u32;
            let mut color = mix(0x02efce, 0x044ce9, strength(178 + u / 2 + v));
            color = mix(color, 0x7900ec, strength(u + v - 9));
            color = mix(color, 0x1dc9ff, strength(-u - 101 + v / 3));
            color = mix(color, 0x091086, strength(134 - d / 3 + v / 5));
            let arc = (d - 238).abs();
            let ice = strength((40 - arc) * 4 + (-v - u) / 4 - 72);
            let fold = strength((26 - arc) * 3 + (v + u) / 4 - 51);
            color = mix(color, 0x6afffb, ice);
            color = mix(color, 0xd4a6ff, fold);
            let outline = strength((d - 245) * 22);
            color = mix(color, 0xdbf9ff, outline);
            let refraction = (u + v + 312 - (v - u).pow(2) / 750).abs();
            let glint = 224 - refraction * 8 - (v - u).abs();
            color = mix(color, WHITE, strength(glint));
            c.dot(cx + x, cy + y, color, (edge * 32) as u32);
        }
    }
    if wizard.pending.complete() {
        let mut buf = [0; 4];
        let initial = wizard.pending.initial().encode_utf8(&mut buf);
        let size = radius * 86 / 100;
        glacier::heading(
            c,
            cx - glacier::width(initial, size) / 2,
            cy - size * 11 / 20,
            initial,
            size,
            WHITE,
        );
    }
}

fn field_icon(c: &mut Canvas, f: Field, x: i32, y: i32) {
    match f {
        Field::Language => glacier::globe(c, x, y),
        Field::Keyboard => {
            c.flat(rect(x - 15, y - 10, 30, 20), 4, WHITE);
            c.flat(rect(x - 13, y - 8, 26, 16), 3, 0x11234b);
            for j in 0..2 {
                for i in 0..5 {
                    c.flat(rect(x - 10 + i * 5, y - 5 + j * 4, 2, 2), 1, WHITE);
                }
            }
            c.flat(rect(x - 6, y + 4, 12, 2), 1, WHITE);
        }
        Field::Name => {
            c.flat(rect(x - 6, y - 11, 12, 12), 6, WHITE);
            c.flat(rect(x - 4, y - 9, 8, 8), 4, 0x11234b);
            lines(
                c,
                x,
                y,
                &[
                    (-10, 10),
                    (-10, 7),
                    (-7, 4),
                    (-3, 3),
                    (3, 3),
                    (7, 4),
                    (10, 7),
                    (10, 10),
                    (-10, 10),
                ],
                2,
                WHITE,
            );
        }
    }
}

impl Desktop {
    fn field_frame(&self, c: &mut Canvas, b: Rect, focus: bool, active: u32, edge: u32) {
        let hot = |b: Rect| self.pointer && b.hit(self.position);
        if focus && !self.user.contrast {
            for i in (1..=6).rev() {
                c.glass(b.inset(-i), 10 + i, active, ((7 - i) * 4) as u32);
            }
        }
        c.flat(
            b,
            11,
            if focus {
                active
            } else if hot(b) {
                WHITE
            } else {
                edge
            },
        );
        c.flat(
            b.inset(if focus { 2 } else { 1 }),
            10,
            if self.user.contrast { 0 } else { 0x0d1e42 },
        );
    }

    // Somente os comprimentos chegam ao compositor. Cada posição é um
    // círculo cheio ou vazio, inclusive durante uma tentativa de entrada.
    fn pin_fields(&self, c: &mut Canvas, form: Form, wizard: Wizard, active: u32, edge: u32) {
        let unlock = wizard.step == Unlock;
        let first = form.pin(0);
        let compact = form.0.h < 480;
        let base = form.0.y + form.0.h * 108 / 512;
        let ink = if self.user.contrast { WHITE } else { 0xc5d7f3 };
        let subtitle = if unlock {
            "Digite o PIN para iniciar sua sessão."
        } else {
            "Use quatro dígitos para entrar."
        };
        c.text(first.x, base, Body, ink, subtitle);
        let count = if unlock { 1 } else { 2 };
        for i in 0..count {
            let b = form.pin(i);
            let label = if unlock {
                "Seu PIN"
            } else if i == 0 {
                "Crie um PIN"
            } else {
                "Confirme o PIN"
            };
            glacier::text(
                c,
                b.x,
                b.y - if compact { 25 } else { 30 },
                label,
                if compact { 17 } else { 19 },
                WHITE,
            );
            let focus = wizard.pin_field == i && wizard.menu.is_none();
            self.field_frame(c, b, focus, active, edge);
            let inside = if self.user.contrast { 0 } else { 0x0d1e42 };
            let color = if focus { active } else { ink };
            let (x, cy) = (b.x + 29, b.y + b.h / 2);
            // Cadeado de traço arredondado alinhado aos ícones do perfil.
            c.flat(rect(x - 6, cy - 12, 12, 16), 6, color);
            c.flat(rect(x - 4, cy - 10, 8, 14), 4, inside);
            c.flat(rect(x - 10, cy - 3, 20, 14), 4, color);
            c.flat(rect(x - 8, cy - 1, 16, 10), 2, inside);
            c.flat(rect(x - 2, cy + 2, 4, 4), 2, color);
            c.flat(rect(x - 1, cy + 4, 2, 3), 1, color);
            let gap = if b.w < 360 { 34 } else { 40 };
            for n in 0..4 {
                let px = b.cx() + (2 * n as i32 - 3) * gap / 2;
                let marker = rect(px - 7, cy - 7, 14, 14);
                if n < wizard.pin_lengths[i] {
                    c.flat(marker, 7, color);
                } else {
                    c.flat(marker, 7, if self.user.contrast { WHITE } else { edge });
                    c.flat(marker.inset(2), 5, inside);
                }
            }
        }
        let button = form.next();
        let hot = |b: Rect| self.pointer && b.hit(self.position);
        let back = form.back();
        if unlock {
            if self.user.can_switch() && !self.shell.fs.prepared {
                let switch = form.field(Field::Name);
                c.glass(switch, 12, WHITE, if hot(switch) { 54 } else { 26 });
                c.center(switch, Bold, WHITE, "Trocar usuário   ·   Tab");
            }
            let area = rect(
                form.0.x + 12,
                back.y,
                form.divider() - form.0.x - 24,
                back.h,
            );
            let mut name = wizard.pending.text();
            while !name.is_empty() && glacier::width(name, 12) > area.w {
                name = &name[..name.char_indices().next_back().unwrap().0];
            }
            glacier::center(c, area, name, 19, WHITE, true);
        } else {
            if hot(back) {
                c.glass(back, 19, WHITE, 25);
            }
            glacier::arrow(c, back.x + 20, back.y + back.h / 2, -1, WHITE);
            glacier::center(c, back.offset(16, 0), "Voltar", 18, WHITE, false);
        }
        if !wizard.pin_notice.is_empty() {
            let last = form.pin(count - 1);
            let notice = rect(last.x, last.bottom() + 4, last.w, 30);
            glacier::center(
                c,
                notice,
                wizard.pin_notice,
                15,
                if self.user.contrast {
                    0xffed62
                } else {
                    0xffc599
                },
                false,
            );
        }
        let ready = wizard.pin_lengths[..count].iter().all(|&n| n == 4);
        glacier::next(
            c,
            button,
            if unlock { "Entrar" } else { "Continuar" },
            hot(button),
            ready,
        );
    }

    fn profile_page(&self, c: &mut Canvas, wizard: Wizard) {
        let (w, h) = self.bounds();
        let form = Form::new(w, h);
        let r = form.0;
        let hot = |b: Rect| self.pointer && b.hit(self.position);
        let edge = if self.user.contrast { WHITE } else { 0x8199bf };
        let active = if self.user.contrast {
            0xffed62
        } else {
            0x4ffaff
        };
        if self.user.contrast {
            c.flat(r, 24, WHITE);
            c.flat(r.inset(2), 22, 0);
        } else {
            glacier::panel(c, r);
        }
        c.glass(rect(form.divider(), r.y + 44, 1, r.h - 88), 0, edge, 128);
        if self.user.blocked {
            let area = form.orb();
            drive_art::drive(c, area.cx(), area.y + area.h / 2, area.w * 4 / 5);
            let field = form.field(Field::Name);
            let line = |y| rect(field.x, r.y + y * r.h / 512, field.w, 48);
            glacier::center(c, line(85), "Entrada indisponível", 36, WHITE, true);
            let ink = if self.user.contrast { WHITE } else { 0xc5d7f3 };
            for (i, text) in [
                "Não foi possível abrir o perfil.",
                "Confira se o disco está íntegro.",
                "O primeiro acesso exige um disco",
                "com permissão de gravação.",
            ]
            .iter()
            .enumerate()
            {
                glacier::center(c, line(164 + i as i32 * 37), text, 18, ink, false);
            }
            glacier::center(
                c,
                line(358),
                "A sessão continua bloqueada.",
                18,
                active,
                true,
            );
            return;
        }
        orb(c, form, wizard);
        let first = form.field(Field::Language);
        let title = match wizard.step {
            Pin => "PIN de acesso",
            Unlock => "Desbloquear",
            _ => "Primeiro acesso",
        };
        let mut title_size = if r.h >= 485 { 42 } else { 34 };
        while title_size > 22 && glacier::width(title, title_size) > first.w {
            title_size -= 1;
        }
        glacier::heading(c, first.x, r.y + r.h * 37 / 512, title, title_size, WHITE);
        if matches!(wizard.step, Pin | Unlock) {
            self.pin_fields(c, form, wizard, active, edge);
            return;
        }
        for (f, label, value) in [
            (Field::Language, "Idioma", "Português (Brasil)"),
            (
                Field::Keyboard,
                "Teclado",
                if self.user.br {
                    "Português (Brasil ABNT2)"
                } else {
                    "Estados Unidos"
                },
            ),
            (Field::Name, "Seu nome", wizard.pending.text()),
        ] {
            let b = form.field(f);
            let focus = wizard.field == f && wizard.menu != Some(Menu::Power);
            glacier::text(
                c,
                b.x,
                b.y - if r.h >= 480 { 30 } else { 25 },
                label,
                if r.h >= 480 { 19 } else { 17 },
                WHITE,
            );
            self.field_frame(c, b, focus, active, edge);
            let cy = b.y + b.h / 2;
            field_icon(c, f, b.x + 28, cy);
            if f != Field::Name {
                let font = if b.w < 335 { Small } else { Body };
                c.text(
                    b.x + 52,
                    cy - if b.w < 335 { 8 } else { 10 },
                    font,
                    WHITE,
                    value,
                );
                lines(
                    c,
                    b.right() - 27,
                    cy,
                    &[(-7, -3), (0, 4), (7, -3)],
                    2,
                    WHITE,
                );
                continue;
            }
            let origin = b.x + 52;
            let start = flow::visible_start(value, wizard.caret, b.w - 72);
            if value.is_empty() {
                c.text(origin, cy - 10, Body, 0xafbfd5, "Nome ou apelido");
            } else {
                c.text(
                    origin,
                    cy - 10,
                    Body,
                    WHITE,
                    browser_ui::fit(Body, &value[start..], b.w - 72),
                );
            }
            if focus {
                c.flat(
                    rect(
                        origin + Body.width(&value[start..wizard.caret]),
                        cy - 11,
                        2,
                        22,
                    ),
                    1,
                    active,
                );
            }
            if wizard.failed {
                let message = if wizard.pending.complete() {
                    "Até 24 caracteres. Use letras ou números."
                } else {
                    "Digite um nome ou apelido."
                };
                c.text(
                    b.x,
                    b.bottom() + 6,
                    Small,
                    0xffba94,
                    browser_ui::fit(Small, message, b.w),
                );
            }
        }
        let a = form.next();
        let back = form.back();
        if hot(back) {
            c.glass(back, 19, WHITE, 25);
        }
        glacier::arrow(c, back.x + 20, back.y + back.h / 2, -1, WHITE);
        glacier::center(c, back.offset(16, 0), "Voltar", 18, WHITE, false);
        glacier::next(c, a, "Continuar", hot(a), wizard.pending.complete());
    }

    fn welcome_controls(&self, c: &mut Canvas, wizard: Wizard) {
        let (w, h) = self.bounds();
        let hot = |b: Rect| self.pointer && b.hit(self.position);
        if h >= 568 {
            for power in [false, true] {
                let b = flow::footer(w, h, power);
                if hot(b) || !power && self.user.contrast {
                    c.glass(b, 20, 0x39c2ff, 116);
                }
                if power {
                    glacier::power(c, b.cx(), b.y + 20);
                } else {
                    glacier::access(c, b.cx(), b.y + 20);
                }
            }
        }
        if let Some(m) = wizard.menu {
            let top = flow::item(w, h, m, 0);
            let box_area = rect(top.x, top.y, top.w, 38 * m.rows() as i32).inset(-5);
            c.flat(box_area, 14, 0x8299bd);
            c.flat(box_area.inset(1), 13, 0x0c1932);
            for i in 0..m.rows() {
                let b = flow::item(w, h, m, i);
                if hot(b) || !self.pointer && wizard.option == i {
                    c.flat(b, 9, 0x244480);
                }
                let label = match m {
                    Menu::Language => "Português (Brasil)",
                    Menu::Keyboard => ["Português (Brasil ABNT2)", "Estados Unidos"][i],
                    Menu::Power => ["Reiniciar", "Desligar"][i],
                };
                if m == Menu::Language || m == Menu::Keyboard && usize::from(!self.user.br) == i {
                    lines(
                        c,
                        b.right() - 25,
                        b.y + 19,
                        &[(-7, 0), (-2, 5), (7, -5)],
                        2,
                        0x4af5f7,
                    );
                }
                c.text(b.x + 14, b.y + 9, Body, WHITE, label);
            }
        }
    }
}

fn emblem(c: &mut Canvas, cx: i32, y: i32) {
    paint(c, Icon::Brand, cx - 48, y - 3, 96);
}

fn preview(c: &mut Canvas, area: Rect, variant: usize) {
    let rect0 = rect(area.x + 10, area.y + 10, area.w - 20, 94);
    for y in 0..rect0.h {
        let edge = (y.min(rect0.h - 1 - y)).min(10);
        let margin = 10 - (100 - (10 - edge) * (10 - edge)).isqrt();
        for x in margin..rect0.w - margin {
            let col =
                crate::wallpaper::lake(x as usize, y as usize, rect0.w as usize, rect0.h as usize);
            let light = variant == 1 || variant == 2 && x > rect0.w / 2;
            c.dot(
                rect0.x + x,
                rect0.y + y,
                if light { mix(col, 0xc5e7ff, 85) } else { col },
                256,
            );
        }
    }
    for n in 0..2 {
        let light = variant == 1 || variant == 2 && n == 1;
        let bg = if light { 0xf7faff } else { 0x0e1730 };
        let ink = if light { 0xa3b4d6 } else { 0x45608c };
        let x = rect0.x + 14 + n * 52;
        let y = rect0.y + 13 + n * 11;
        c.flat(rect(x, y, 61, 48), 6, bg);
        c.flat(rect(x + 6, y + 7, 21, 4), 2, ink);
        c.flat(
            rect(x + 6, y + 17, 49, 10),
            3,
            if light { 0x5a92ff } else { 0x285ab7 },
        );
        for i in 0..2 {
            c.flat(rect(x + 6 + i * 25, y + 30, 23, 12), 2, ink);
        }
    }
    c.glass(
        rect(rect0.cx() - 27, rect0.bottom() - 15, 54, 11),
        5,
        0x08122b,
        185,
    );
    for (i, ink) in [0x66ccff, 0x3958ff, 0xc478ff, 0xff9148, 0xdeeaff]
        .into_iter()
        .enumerate()
    {
        c.flat(
            rect(rect0.cx() - 22 + 9 * i as i32, rect0.bottom() - 13, 7, 7),
            2,
            ink,
        );
    }
}

impl Desktop {
    pub(super) fn welcome_page(&self, c: &mut Canvas, wizard: Wizard, p: &Palette) {
        let (w, h) = self.bounds();
        let r = flow::card(w, h);
        let step = wizard.step;
        if h >= 568 && step != Hello {
            glacier::header(c, w, h);
        }
        if matches!(step, Region | Pin | Unlock) {
            self.profile_page(c, wizard);
            self.welcome_controls(c, wizard);
            return;
        }
        let theme = self.look().theme;
        let light = self.light();
        let (title, subtitle) = match step {
            Hello => ("Olá", "Vamos preparar seu Seven Genesis."),
            Region | Pin | Unlock => return,
            Access => (
                "Acessibilidade",
                "Escolha o contraste que facilita sua leitura.",
            ),
            Theme => (
                "Aparência",
                "Escolha como as janelas e os menus vão aparecer.",
            ),
            Review => (
                "Tudo pronto?",
                "Confira os ajustes antes de abrir sua área de trabalho.",
            ),
        };

        c.shadow(r, 32);
        c.flat(r, 32, p.edge);
        c.gradient(r.inset(1), 31, mix(p.pane, p.tile, 151), p.pane, 256);
        if step == Hello {
            let cx = r.cx();
            emblem(c, cx, r.y + 77);
            c.center(rect(r.x, r.y + 201, r.w, 50), Big, p.ink, title);
            c.center(rect(r.x, r.y + 254, r.w, 30), Body, p.sub, subtitle);
            c.center(
                rect(r.x, r.y + 289, r.w, 28),
                Small,
                p.sub,
                "Português (Brasil)    ·    ABNT2",
            );
        } else {
            let icon = match step {
                Access => Icon::Contrast,
                Theme => Icon::Light,
                _ => Icon::Brand,
            };
            paint(c, icon, r.cx() - 16, r.y + 34, 32);
            c.center(rect(r.x, r.y + 76, r.w, 36), Title, p.ink, title);
            c.center(rect(r.x, r.y + 116, r.w, 21), Body, p.sub, subtitle);
        }
        let surround = |c: &mut Canvas, b: Rect, selected: bool| {
            let hover = self.pointer && b.hit(self.position);
            c.flat(b, 17, if selected || hover { p.accent } else { p.edge });
            c.flat(
                b.inset(if selected { 2 } else { 1 }),
                15,
                if selected {
                    mix(p.tile, p.accent, 21)
                } else {
                    p.tile
                },
            );
        };
        match step {
            Access => {
                let options = [
                    ("Padrão", "Cores suaves e transparências"),
                    ("Alto contraste", "Bordas definidas e fundos sólidos"),
                ];
                let index = usize::from(self.user.contrast);
                for (i, (name, info)) in options.into_iter().enumerate() {
                    let b = flow::choice(r, i as i32);
                    let selected = i == index;
                    surround(c, b, selected);
                    c.text(b.x + 19, b.y + 11, Bold, p.ink, name);
                    c.text(b.x + 19, b.y + 33, Small, p.sub, info);
                    let x = b.right() - 42;
                    c.flat(
                        rect(x, b.y + 20, 22, 22),
                        11,
                        if selected { p.accent } else { p.edge },
                    );
                    if selected {
                        lines(c, x, b.y + 20, &[(5, 11), (9, 15), (17, 7)], 3, p.on);
                    } else {
                        c.flat(rect(x + 2, b.y + 22, 18, 18), 9, p.tile);
                    }
                }
            }
            Theme => {
                for (i, name) in ["Escuro", "Claro", "Automático"].into_iter().enumerate() {
                    let b = flow::theme(r, i as i32);
                    let selected = theme == flow::THEMES[i];
                    surround(c, b, selected);
                    preview(c, b, i);
                    c.center(
                        rect(b.x, b.y + 108, b.w, 30),
                        Bold,
                        if selected { p.accent } else { p.ink },
                        name,
                    );
                }
                if theme == 3 {
                    c.center(
                        rect(r.x, r.y + 314, r.w, 22),
                        Small,
                        p.sub,
                        "O tema claro fica ativo das 7h às 19h.",
                    );
                }
            }
            Review => {
                let entries = [
                    (
                        "Perfil local",
                        browser_ui::fit(Bold, wizard.pending.text(), 282),
                    ),
                    ("Idioma", "Português (Brasil)"),
                    (
                        "Teclado",
                        if self.user.br {
                            "Brasileiro ABNT2"
                        } else {
                            "Estados Unidos"
                        },
                    ),
                    (
                        "Contraste",
                        if self.user.contrast {
                            "Alto"
                        } else {
                            "Padrão"
                        },
                    ),
                    (
                        "Aparência",
                        match theme {
                            1 => "Claro",
                            3 => "Automático",
                            _ => "Escuro",
                        },
                    ),
                ];
                let b = rect(r.x + 66, r.y + 151, 472, 165);
                c.flat(b, 16, p.tile);
                for (i, (name, value)) in entries.into_iter().enumerate() {
                    let y = b.y + i as i32 * 33;
                    if i > 0 {
                        c.flat(rect(b.x + 18, y, b.w - 36, 1), 0, p.edge);
                    }
                    c.text(b.x + 19, y + 8, Small, p.sub, name);
                    c.text(
                        b.right() - 19 - Bold.width(value),
                        y + 8,
                        Bold,
                        p.ink,
                        value,
                    );
                }
                if !wizard.failed {
                    c.center(
                        rect(r.x, r.y + 321, r.w, 24),
                        Small,
                        p.sub,
                        "O nome fica salvo neste disco sem criptografia.",
                    );
                } else {
                    c.center(
                        rect(r.x, r.y + 321, r.w, 24),
                        Small,
                        p.ink,
                        "Não foi possível salvar. Confira o disco e tente novamente.",
                    );
                }
            }
            _ => (),
        }
        if step != Hello {
            let b = flow::back(r);
            c.flat(
                b,
                14,
                if self.pointer && b.hit(self.position) {
                    p.edge
                } else {
                    p.tile
                },
            );
            c.center(b, Bold, p.ink, "Voltar");
        }
        let b = flow::next(r);
        let hover = self.pointer && b.hit(self.position);
        let fill = if light && !self.user.contrast {
            0x215cf3
        } else {
            p.accent
        };
        c.flat(b, 14, if hover { mix(fill, p.on, 28) } else { fill });
        c.center(
            b,
            Bold,
            p.on,
            match step {
                Hello => "Começar",
                Review if wizard.failed => "Tentar de novo",
                Review => "Concluir",
                _ => "Continuar",
            },
        );
        for i in 0..6 {
            let cur = [Hello, Region, Pin, Access, Theme, Review][i as usize] == step;
            let width = if cur { 22 } else { 7 };
            c.flat(
                rect(r.cx() + (i - 2) * 21 - 10 - width / 2, b.y + 18, width, 7),
                4,
                if cur { p.accent } else { p.edge },
            );
        }
        self.welcome_controls(c, wizard);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inicial_acompanha_apelido_sem_invadir_as_margens() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768), (1280, 720)] {
            let form = Form::new(w, h);
            let (w, h) = (w as usize, h as usize);
            let mut desktop = Desktop::new(w, h, 1, Default::default());
            desktop.welcome();
            desktop.welcome_key(13);
            let pitch = w + 8;
            let mut scene = vec![0x55001133; pitch * h];
            crate::wallpaper::horizon(&mut scene, w, h, pitch);
            let draw = |d: &Desktop| {
                let mut image = scene.clone();
                let mut canvas = Canvas::new(&mut image, pitch, w, h);
                d.welcome_page(&mut canvas, d.welcome.unwrap(), &Palette::of(false, false));
                assert!(image
                    .chunks_exact(pitch)
                    .all(|line| line[w..].iter().all(|&n| n == 0x55001133)));
                image
            };
            let mut fill = |ch| {
                desktop.welcome_key(ch);
                let color = draw(&desktop);
                desktop.welcome_key(8);
                color
            };
            let a = fill(0xe1);
            let b = fill(b'G');
            let r = form.orb();
            let differences = (r.y..r.bottom())
                .map(|y| {
                    let i = y as usize * pitch + r.x as usize;
                    let end = i + r.w as usize;
                    a[i..end]
                        .iter()
                        .zip(&b[i..end])
                        .filter(|(l, r)| l != r)
                        .count()
                })
                .sum::<usize>();
            assert!(differences > 250);
        }
    }
}
