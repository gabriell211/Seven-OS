//! Destino preparado, autorização e progresso medido em setores.
#![forbid(unsafe_code)]
use super::*;
use crate::installer::{action, back, cancel, check, Phase::*, Progress};

use glacier as g;

fn caution(c: &mut Canvas, cx: i32, cy: i32, size: i32) {
    // Sinal de vidro âmbar. Bordas arredondadas e recorte por linha.
    let height = size * 86 / 100;
    let corner = (size / 9).max(3);
    for y in 0..height {
        let t = 256 * y / height;
        // Distância à borda do triângulo arredondado, em 1/16 de pixel.
        let u = 16 * (y - corner);
        let v = 16 * (y - (height - corner - 1)).max(0);
        let x0 = (height - 2 * corner - 1) * 16 * 577 / 1000;
        for x in -size / 2..=size / 2 {
            let px = x.abs() * 16;
            let edge = if u * 866 + px * 500 < 0 {
                (u * u + px * px).isqrt()
            } else if px > x0 && (px - x0) * 500 + 866 * (y - height + corner + 1) * 16 > 0 {
                ((px - x0).pow(2) + v.pow(2)).isqrt()
            } else {
                ((px * 866 - u * 500) / 1000).max(16 * (y - height + corner + 1))
            };
            let alpha = (16 * corner + 8 - edge).clamp(0, 16) * 16;
            if alpha == 0 {
                continue;
            }
            let d = (corner * 16 - edge).max(0) / 16;
            let base = mix(0xffb700, 0x974004, t as u32);
            let v = mix(base, 0xffd852, ((size * 2 - 6 * x.abs()).max(0)) as u32);
            let shade = if d < 2 {
                0xffed9a
            } else {
                mix(v, 0xffba09, (120 - d * 13).max(0) as u32)
            };
            c.dot(cx + x, cy + y - height / 2, shade, alpha as u32);
        }
    }
    let k = (size / 10).max(3);
    c.flat(rect(cx - k / 2, cy - size / 6, k, size / 3), k / 2, WHITE);
    c.flat(rect(cx - k / 2, cy + size / 5, k, k), k / 2, WHITE);
}

fn disk(c: &mut Canvas, r: Rect, setup: &crate::installer::Installer, mouse: Option<(i32, i32)>) {
    let accent = 0x4df8f4;
    let pale = 0xc4d8fc;
    let small = r.w < 740;
    let two = setup.ports[1].is_some();
    let x = r.x + 40;
    g::heading(
        c,
        x,
        r.y + if two { 26 } else { 39 },
        "Onde instalar o Seven OS?",
        if small { 32 } else { 39 },
        WHITE,
    );
    g::text(
        c,
        x + 1,
        r.y + if two { 82 } else { 102 },
        "Selecione o disco de destino.",
        22,
        pale,
    );
    for i in 0..=usize::from(two) {
        let tile = setup.tile(r, i);
        let active = setup.phase == Selected && setup.index == i;
        let hover = mouse.is_some_and(|pos| tile.hit(pos));
        c.flat(
            tile,
            18,
            if active {
                accent
            } else if hover {
                0xc3eaff
            } else {
                0x7598c9
            },
        );
        c.gradient(
            tile.inset(if active { 2 } else { 1 }),
            16,
            if active { 0x074461 } else { 0x182e58 },
            if active { 0x072843 } else { 0x0e2245 },
            256,
        );
        let y = tile.y + tile.h / 2;
        let pad = if small { 123 } else { 214 };
        drive_art::device(c, tile.x + pad / 2, y, if small { 108 } else { 186 });
        g::heading(
            c,
            tile.x + pad,
            y - 32,
            if i == 0 { "Disco 0" } else { "Disco 1" },
            26,
            WHITE,
        );
        let device = if let Some((slot, function)) = setup.ports[i].filter(|_| two) {
            alloc::format!("VirtIO  ·  PCI {slot:02x}.{function}")
        } else {
            alloc::string::String::from("Disco virtual VirtIO")
        };
        g::text(
            c,
            tile.x + pad,
            y + 6,
            &device,
            if small { 16 } else { 19 },
            pale,
        );
        let capacity = if setup.gpt { "500 MiB" } else { "8 MiB" };
        let px = if small { 22 } else { 28 };
        g::heading(
            c,
            tile.right() - 94 - g::width(capacity, px),
            y - px * 11 / 20,
            capacity,
            px,
            WHITE,
        );
        let cx = tile.right() - 44;
        let cell = rect(cx - 16, y - 16, 32, 32);
        c.flat(cell, 16, if active { accent } else { pale });
        if active {
            lines(c, cx, y, &[(-7, 0), (-2, 5), (8, -6)], 3, 0x062348);
        } else {
            c.flat(cell.inset(2), 14, 0x0e2245);
        }
    }
    let warning = if two {
        r.bottom() - 106
    } else {
        r.bottom() - 145
    };
    caution(c, x + 13, warning, 26);
    let message = if setup.phase == Selected {
        alloc::format!("A instalação vai formatar o Disco {}.", setup.index)
    } else {
        alloc::string::String::from("Confira o destino antes de formatar.")
    };
    g::text(
        c,
        x + 39,
        warning - 11,
        &message,
        if small { 17 } else { 20 },
        WHITE,
    );
    if !two {
        g::text(
            c,
            x + 39,
            warning + 21,
            "Se houver dados de outro sistema, a instalação será interrompida.",
            if small { 14 } else { 17 },
            pale,
        );
    }
}

fn confirmation(c: &mut Canvas, r: Rect, setup: &crate::installer::Installer, hover: bool) {
    let enabled = setup.phase == Confirm;
    let cy = r.y + 71;
    caution(c, r.cx(), cy, 86);
    g::center(
        c,
        rect(r.x, r.y + 117, r.w, 54),
        &alloc::format!("Formatar o Disco {}?", setup.index),
        40,
        WHITE,
        true,
    );
    let pill = rect(r.cx() - 165, r.y + 186, 330, 53);
    c.flat(pill, 27, 0x7792bd);
    c.gradient(pill.inset(1), 26, 0x273e66, 0x102647, 256);
    drive_art::drive(c, pill.x + 47, pill.y + 27, 58);
    g::text(
        c,
        pill.x + 86,
        pill.y + 15,
        if setup.gpt {
            "VirtIO   ·   500 MiB"
        } else {
            "VirtIO   ·   8 MiB"
        },
        21,
        WHITE,
    );
    g::center(
        c,
        rect(r.x + 10, r.y + 259, r.w - 20, 32),
        "O Seven OS vai criar as partições no disco selecionado.",
        20,
        WHITE,
        false,
    );
    g::center(
        c,
        rect(r.x + 10, r.y + 289, r.w - 20, 30),
        "Esta ação não pode ser desfeita.",
        19,
        0xd7e7ff,
        false,
    );
    let b = check(r);
    if hover {
        c.glass(b, 12, 0x80e8ff, 24);
    }
    let t = "Conferi o disco e autorizo a formatação.";
    let x = b.cx() - 226;
    let y = b.y + 21;
    let sq = rect(x, y - 13, 26, 26);
    c.flat(sq, 6, if enabled { 0x6bf4ff } else { WHITE });
    if enabled {
        lines(c, x, y, &[(6, -1), (11, 5), (21, -6)], 3, 0x052748);
    } else {
        c.flat(sq.inset(2), 4, 0x0c2147);
    }
    g::text(c, x + 43, y - 11, t, 20, WHITE);
}

fn progress(c: &mut Canvas, w: i32, h: i32, state: Option<Progress>) {
    let item = state.unwrap_or(Progress {
        pass: 1,
        percent: 0,
    });
    // Cada passagem percorre o mesmo conjunto de setores. Nunca antecipar
    // 100 % à publicação e releitura do setor de inicialização.
    let pc = (u32::from(item.pass.saturating_sub(1)) * 100 + u32::from(item.percent)) / 3;
    let (cx, cy) = (w / 2, h / 3);
    let radius = (h * 234 / 1000).min(168);
    prism::progress(c, cx, cy, radius, pc.min(99));
    prism::brand(c, cx, cy, radius * 16 / 10, 1000);
    g::legibility(c, w, h);
    let units = |ratio| h * ratio / 1000;
    g::center(
        c,
        rect(0, units(598), w, units(78)),
        "Instalando o Seven OS",
        units(56),
        WHITE,
        true,
    );
    g::center(
        c,
        rect(0, units(677), w, units(98)),
        &alloc::format!("{pc}%"),
        units(90),
        WHITE,
        false,
    );
    g::center(
        c,
        rect(0, units(787), w, units(49)),
        item.label(),
        units(35),
        WHITE,
        false,
    );
    g::center(
        c,
        rect(0, units(905), w, units(53)),
        "Mantenha o computador ligado.",
        units(25).max(14),
        WHITE,
        false,
    );
}

impl Desktop {
    pub(super) fn format_page(&self, c: &mut Canvas, p: &Palette, r: Rect) {
        let (w, h) = self.bounds();
        let hover = |b: Rect| self.pointer && b.hit(self.position);
        let phase = self.setup.phase;
        if phase == Busy {
            return progress(c, w, h, self.setup.progress);
        }
        if r.y >= 53 {
            g::header(c, w, h);
        }
        g::panel(c, r);
        let mut enabled = true;
        let label = match phase {
            Destination | Selected => {
                enabled = phase == Selected;
                disk(c, r, &self.setup, self.pointer.then_some(self.position));
                "Revisar instalação"
            }
            Choose | Confirm => {
                enabled = phase == Confirm;
                confirmation(c, r, &self.setup, hover(check(r)));
                "Formatar e instalar"
            }
            Success => {
                let y = r.y + r.h / 3 - 26;
                prism::progress(c, r.cx(), y, 97, 100);
                prism::brand(c, r.cx(), y, 146, 1000);
                g::center(
                    c,
                    rect(r.x, r.y + 243, r.w, 54),
                    "Instalação concluída",
                    35,
                    WHITE,
                    true,
                );
                g::center(
                    c,
                    rect(r.x, r.y + 311, r.w, 36),
                    "Ejete a ISO antes de reiniciar pelo disco.",
                    20,
                    p.sub,
                    false,
                );
                "Reiniciar"
            }
            Refused => {
                caution(c, r.cx(), r.y + 110, 92);
                let (title, description, help) = if self.setup.conflict {
                    (
                        "Disco em uso",
                        "Os arquivos existentes foram preservados.",
                        "Use um disco virtual vazio preparado para o Genesis.",
                    )
                } else {
                    (
                        "Instalação interrompida",
                        "O disco ou a imagem não passou na verificação.",
                        "Confira a mídia e o destino antes de tentar novamente.",
                    )
                };
                g::center(c, rect(r.x, r.y + 192, r.w, 59), title, 34, WHITE, true);
                g::center(
                    c,
                    rect(r.x, r.y + 270, r.w, 32),
                    description,
                    20,
                    WHITE,
                    false,
                );
                g::center(c, rect(r.x, r.y + 312, r.w, 29), help, 18, p.sub, false);
                "Voltar"
            }
            _ => return,
        };
        let a = action(r);
        g::next(c, a, label, hover(a), enabled);
        if phase == Refused {
            return;
        }
        let left = cancel(r);
        let confirming = matches!(phase, Choose | Confirm);
        if confirming || phase == Success {
            let s = if confirming { "Cancelar" } else { "Desligar" };
            if hover(left) {
                c.glass(left, 20, 0x72caff, 45);
            }
            g::center(c, left, s, 18, WHITE, false);
        }
        if phase != Success {
            let b = if confirming { back(r) } else { left };
            let y = b.y + b.h / 2;
            let ink = if hover(b) { 0x67f5ff } else { WHITE };
            g::arrow(c, b.x + 19, y, -1, ink);
            g::text(c, b.x + 43, y - 11, "Voltar", 19, ink);
        }
    }
}
