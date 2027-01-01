//! A mídia de instalação fica sempre à frente do fundo sem compor a sessão.
#![forbid(unsafe_code)]
use super::*;
use crate::installer::{action, choice, compact_buttons, power, Media, Phase};

impl Desktop {
    fn opening_page(&self, c: &mut Canvas, r: Rect) {
        use glacier as g;
        let (w, h) = self.bounds();
        let size = (h * 440 / 1000).min(336);
        let final_y = h * 318 / 1000;
        if let Some((_, frame)) = self.setup.opening {
            let t = ((frame as i32 - 720) * 1024 / 280).clamp(0, 1024);
            let eased = t * t / 1024 * (3072 - 2 * t) / 1024;
            let cy = h * 46 / 100 + (final_y - h * 46 / 100) * eased / 1024;
            prism::brand(c, w / 2, cy, size, frame);
            return;
        }
        prism::brand(c, w / 2, final_y, size, 1000);
        let heading = (h * 94 / 1000).min(68);
        g::center(
            c,
            rect(0, h * 580 / 1000 - heading * 6 / 10, w, heading * 12 / 10),
            "Seven OS",
            heading,
            WHITE,
            true,
        );
        g::legibility(c, w, h);
        let install = choice(r, 0);
        let repair = choice(r, 1);
        g::next(
            c,
            install,
            "Instalar o Seven OS",
            self.pointer && install.hit(self.position),
            true,
        );
        if self.pointer && repair.hit(self.position) {
            c.glass(repair, repair.h / 2, 0x4785d0, 128);
        }
        let cy = repair.y + repair.h / 2;
        let x = repair.cx() - 101;
        lines(
            c,
            x,
            cy,
            &[
                (-10, 12),
                (-12, 10),
                (-12, 8),
                (-2, -2),
                (-2, -7),
                (1, -11),
                (6, -12),
                (2, -8),
                (3, -4),
                (7, -3),
                (11, -7),
                (10, -2),
                (7, 1),
                (2, 2),
                (-8, 12),
                (-10, 12),
            ],
            2,
            WHITE,
        );
        g::center(
            c,
            rect(repair.x + 31, repair.y, repair.w - 31, repair.h),
            "Reparar o sistema",
            20,
            WHITE,
            false,
        );
    }

    pub(super) fn media_footer(&self, c: &mut Canvas, r: Rect) {
        use crate::installer::{foot, item, popup, Popover::*, TOOLS};
        if !self.setup.has_footer(r) || self.setup.opening.is_some() {
            return;
        }
        for tool in TOOLS {
            let b = foot(r, tool);
            if self.pointer && b.hit(self.position) || self.setup.popover == Some(tool) {
                c.glass(b, 18, 0x5399ed, 99);
            }
            let y = b.y + 20;
            match tool {
                Power => glacier::power(c, b.cx(), y),
                Access => glacier::access(c, b.cx(), y),
                Language => {
                    glacier::globe(c, b.x + 29, y);
                    glacier::text(c, b.x + 55, y - 10, "Português (Brasil)", 17, WHITE);
                    lines(c, b.right() - 21, y, &[(-6, -3), (0, 3), (6, -3)], 2, WHITE);
                }
            }
        }
        let Some(tool) = self.setup.popover else {
            return;
        };
        let pop = popup(r, tool);
        c.gradient(pop, 18, 0xbacfea, 0x6386bb, 256);
        c.gradient(pop.inset(1), 17, 0x132b51, 0x0c1b39, 256);
        let labels = match tool {
            Power => ["Reiniciar", "Desligar"],
            Language => ["Português (Brasil)", "Teclado brasileiro ABNT2"],
            Access => ["Alto contraste", "Ponteiro maior"],
        };
        for (i, label) in labels.iter().enumerate() {
            let b = item(r, tool, i as i32);
            if self.pointer && b.hit(self.position) && (tool != Language || i == 0) {
                c.glass(b, 12, 0x559cfa, 85);
            }
            c.text(
                b.x + 14,
                b.y + 13,
                Body,
                if tool == Language && i == 1 {
                    0xb8d4f3
                } else {
                    WHITE
                },
                label,
            );
            match tool {
                Language if i == 0 => lines(
                    c,
                    b.right() - 23,
                    b.y + 22,
                    &[(-7, 0), (-2, 5), (7, -5)],
                    2,
                    0x90faff,
                ),
                Power if i == 1 => glacier::power(c, b.right() - 23, b.y + 23),
                Access => {
                    let on = if i == 0 {
                        self.setup.contrast
                    } else {
                        self.setup.large_pointer
                    };
                    c.flat(
                        rect(b.right() - 53, b.y + 13, 40, 21),
                        11,
                        if on { 0x1575ff } else { 0x526587 },
                    );
                    c.flat(
                        rect(b.right() - 51 + if on { 19 } else { 0 }, b.y + 15, 17, 17),
                        9,
                        WHITE,
                    );
                }
                _ => (),
            }
        }
    }

    pub(super) fn media_button(&self, canvas: &mut Canvas, r: Rect, p: &Palette, text: &str) {
        let hover = self.pointer && r.hit(self.position);
        canvas.flat(r, 12, if hover { p.accent } else { p.edge });
        canvas.flat(r.inset(1), 11, p.tile);
        if hover {
            canvas.glass(r, 12, p.accent, 26);
        }
        canvas.center(r, Bold, if hover { p.accent } else { p.ink }, text);
    }
    fn media_power(&self, canvas: &mut Canvas, r: Rect, p: &Palette) {
        self.media_button(canvas, power(r, true), p, "Reiniciar");
        self.media_button(canvas, power(r, false), p, "Desligar");
    }

    pub(super) fn setup_page(&self, c: &mut Canvas, r: Rect, media: Media, p: &Palette) -> bool {
        let phase = self.setup.phase;
        if !matches!(phase, Phase::Menu | Phase::Recovery | Phase::Unavailable) {
            return false;
        }
        let (w, h) = self.bounds();

        if media.compact {
            c.flat(rect(0, h / 2 - 92, w, 184), 0, p.pane);
            c.center(rect(0, h / 2 - 72, w, 35), Title, p.ink, "Seven Genesis");
            c.center(
                rect(0, h / 2 - 29, w, 28),
                Small,
                p.sub,
                "Use uma tela de pelo menos 640 × 480.",
            );
            self.media_power(c, compact_buttons(r), p);
            return true;
        }
        if phase == Phase::Menu {
            self.opening_page(c, r);
            return true;
        }
        glacier::header(c, w, h);
        glacier::panel(c, r);
        paint(c, Icon::Brand, r.x + 30, r.y + 29, 32);
        let (title, desc) = match phase {
            Phase::Recovery => (
                "Recuperação",
                "Diagnóstico dos volumes, sem alterar o disco.",
            ),
            Phase::Unavailable if self.setup.ambiguous => (
                "Dois discos de sistema",
                "Não foi possível identificar a instalação de origem.",
            ),
            Phase::Unavailable if !media.valid => (
                "Mídia indisponível",
                "Não foi possível validar a imagem de instalação.",
            ),
            Phase::Unavailable => (
                "Nenhum destino disponível",
                "Nenhum disco preparado para instalação foi encontrado.",
            ),
            _ => ("Seven Genesis", "Português (Brasil)    ·    Teclado ABNT2"),
        };
        c.text(r.x + 76, r.y + 22, Title, p.ink, title);
        c.text(r.x + 77, r.y + 51, Small, p.sub, desc);
        if phase == Phase::Recovery {
            let rows = [
                (
                    "Imagem de instalação",
                    media.valid,
                    "Verificada",
                    "Inválida ou ausente",
                ),
                (
                    "Disco de destino",
                    media.ready,
                    "Disponível",
                    "Indisponível",
                ),
                ("Seven OS", media.recovered, "Localizado", "Não localizado"),
            ];
            for (idx, (label, ok, active, inactive)) in rows.into_iter().enumerate() {
                let row = rect(r.x + 28, r.y + 95 + 53 * idx as i32, r.w - 56, 46);
                c.flat(row, 11, p.tile);
                c.text(row.x + 16, row.y + 14, Bold, p.ink, label);
                let status = if ok { active } else { inactive };
                let color = if ok { p.accent } else { p.sub };
                c.text(
                    row.right() - Small.width(status) - 30,
                    row.y + 14,
                    Small,
                    color,
                    status,
                );
                c.flat(rect(row.right() - 21, row.y + 19, 8, 8), 4, color);
            }
        } else {
            let info = rect(r.x + 28, r.y + 101, r.w - 56, 126);
            c.flat(info, 16, p.tile);
            paint(c, Icon::Disk, info.x + 19, info.y + 22, 32);
            c.text(
                info.x + 69,
                info.y + 24,
                Bold,
                p.ink,
                "Nenhum dado foi gravado.",
            );
            let (a, b) = if self.setup.ambiguous {
                (
                    "Desligue a máquina virtual. Deixe apenas o",
                    "disco de sistema desejado e inicie novamente.",
                )
            } else if media.valid {
                (
                    "Conecte um disco virtual preparado para o",
                    "Seven OS e reinicie a máquina virtual.",
                )
            } else {
                (
                    "Verifique a mídia de instalação e reinicie",
                    "a máquina com uma imagem válida.",
                )
            };
            c.text(info.x + 69, info.y + 55, Body, p.sub, a);
            c.text(info.x + 69, info.y + 80, Body, p.sub, b);
        }
        if self.setup.gpt && media.ready && media.valid && phase == Phase::Recovery {
            self.media_button(c, crate::installer::cancel(r), p, "Retomar instalação");
        }
        self.media_button(c, action(r), p, "Voltar");
        true
    }
}
