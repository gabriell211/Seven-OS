//! Visão de espaços e controles da mesa. As capas são ilustrações, nunca
//! capturas de conteúdo privado de outra mesa.
#![forbid(unsafe_code)]
use super::*;

fn badge(c: &mut Canvas, x: i32, y: i32, i: usize) {
    let line = |c: &mut Canvas, pts: &[(i32, i32)]| lines(c, x, y, pts, 2, WHITE);
    match i {
        0 => {
            line(c, &[(-9, -1), (0, -9), (9, -1)]);
            line(
                c,
                &[
                    (-7, -2),
                    (-7, 7),
                    (-2, 7),
                    (-2, 1),
                    (2, 1),
                    (2, 7),
                    (7, 7),
                    (7, -2),
                ],
            );
        }
        1 => {
            line(c, &[(-4, -5), (-10, 0), (-4, 5)]);
            line(c, &[(4, -5), (10, 0), (4, 5)]);
        }
        2 => {
            line(
                c,
                &[
                    (-10, 4),
                    (-8, -5),
                    (-5, -7),
                    (5, -7),
                    (8, -5),
                    (10, 4),
                    (8, 6),
                    (4, 2),
                    (-4, 2),
                    (-8, 6),
                    (-10, 4),
                ],
            );
            line(c, &[(-6, -2), (-2, -2)]);
            line(c, &[(-4, -4), (-4, 0)]);
            c.flat(rect(x + 3, y - 2, 2, 2), 1, WHITE);
            c.flat(rect(x + 5, y - 4, 2, 2), 1, WHITE);
        }
        _ => {
            line(c, &[(-8, -6), (8, -6), (8, 5), (-8, 5), (-8, -6)]);
            line(c, &[(-4, 8), (4, 8)]);
        }
    }
}
fn art(c: &mut Canvas, r: Rect, index: usize) {
    let data = match index {
        1 => crate::icons::cover(Icon::Development),
        2 => crate::icons::cover(Icon::Racing),
        _ => &[],
    };
    let scale = (252 * 256 / r.w).min(112 * 256 / r.h);
    for y in 0..r.h {
        let v = (112 * 256 + (2 * y + 1 - r.h) * scale) / 512;
        let fade = (y - r.h + 46).max(0) as u32;
        let alpha = (fade * 6).min(227);
        let edge = y.min(r.h - 1 - y);
        let radius = 10;
        let skip = if edge < radius {
            radius - (radius * radius - (radius - edge - 1) * (radius - edge - 1)).isqrt()
        } else {
            0
        };
        for x in skip..r.w - skip {
            let color = if data.is_empty() {
                let half = |dx, dy| {
                    wallpaper::lake(
                        (2 * x + dx) as usize,
                        (2 * y + dy) as usize,
                        2 * r.w as usize,
                        2 * r.h as usize,
                    )
                };
                let lake = mix(
                    mix(half(0, 0), half(1, 0), 128),
                    mix(half(0, 1), half(1, 1), 128),
                    128,
                );
                match index {
                    3 => mix(lake, 0x008f85, 90),
                    4 => mix(lake, 0x873576, 100),
                    _ => lake,
                }
            } else {
                let u = (252 * 256 + (2 * x + 1 - r.w) * scale) / 512;
                let i = ((v * 252 + u) * 4) as usize;
                u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]])
            };
            let dx = (radius - x.min(r.w - 1 - x)).max(0);
            let dy = (radius - edge).max(0);
            let mask = if dx == 0 || dy == 0 {
                256
            } else {
                let dist = ((dx * 16 - 8).pow(2) + (dy * 16 - 8).pow(2)).isqrt();
                (radius * 16 + 8 - dist).clamp(0, 16) as u32 * 16
            };
            c.dot(r.x + x, r.y + y, mix(color, 0x030719, alpha), mask);
        }
    }
}
impl Desktop {
    fn pane(&self, c: &mut Canvas, p: &Palette, r: Rect, radius: i32) {
        let (border, alpha) = if self.user.contrast {
            (p.ink, 256)
        } else {
            (WHITE, 81)
        };
        c.shadow(r, radius);
        c.glass(r, radius, border, alpha);
        let color = if self.user.contrast || self.light() {
            p.pane
        } else {
            0x07132c
        };
        c.glass(r.inset(1), radius - 1, color, self.glass(211));
    }
    pub(super) fn spaces_panel(&self, c: &mut Canvas, p: &Palette) {
        let r = self.space_panel();
        self.pane(c, p, r, 19);
        c.text(r.x + 18, r.y + 15, Body, p.ink, "Espaços");
        if self.count < spaces::TITLES.len() {
            let plus = self.plus();
            let hot = self.pointer && plus.hit(self.position);
            c.glass(plus, 9, p.ink, if hot { 74 } else { 30 });
            let mid = plus.y + plus.h / 2;
            c.line((plus.cx() - 5, mid), (plus.cx() + 5, mid), 2, p.ink);
            c.line((plus.cx(), mid - 5), (plus.cx(), mid + 5), 2, p.ink);
        }
        for (i, &title) in spaces::TITLES[..self.count].iter().enumerate() {
            let slot = self.card(i);
            let active = self.active == i;
            let hot = self.pointer && slot.hit(self.position);
            let color = if active {
                p.accent
            } else if hot {
                p.ink
            } else {
                p.sub
            };
            if active && !self.user.contrast {
                c.glass(slot.inset(-3), 17, p.accent, 39);
            }
            c.glass(
                slot,
                14,
                color,
                if active || hot || self.user.contrast {
                    256
                } else {
                    85
                },
            );
            let inside = slot.inset(if active || hot { 2 } else { 1 });
            c.flat(inside, 12, 0x080d25);
            art(c, inside.inset(1), i);
            if self.user.contrast {
                c.flat(rect(slot.x + 5, slot.bottom() - 35, slot.w - 10, 30), 8, 0);
            }
            let cy = slot.bottom() - 20;
            badge(c, slot.x + 23, cy, i);
            c.text(slot.x + 41, cy - 9, Bold, WHITE, title);
            if active {
                c.flat(
                    rect(slot.right() - 21, cy - 4, 8, 8),
                    4,
                    if self.user.contrast {
                        0xffed62
                    } else {
                        0x20e9fc
                    },
                );
            }
        }
    }
    pub(super) fn bar(&self, c: &mut Canvas, p: &Palette) {
        let left = rect(16, 9, 166, 30);
        let right = self.status_bar();
        for r in [left, right] {
            self.pane(c, p, r, 15);
        }
        paint(c, Icon::Brand, left.x + 12, left.y + 5, 20);
        c.text(58, 15, Bold, p.ink, "Seven OS");
        c.glass(rect(136, 17, 1, 14), 0, p.sub, 135);
        magnifier(c, 158, 22, 5, 2, p.ink);
        let x = right.x;
        if self.output.is_some() {
            speaker(c, x + 26, 24, p.ink, self.volume());
        } else {
            let monitor = rect(x + 17, 17, 20, 13);
            c.flat(monitor, 4, p.ink);
            c.flat(monitor.inset(2), 2, p.pane);
            c.flat(rect(monitor.cx() - 5, 31, 10, 2), 1, p.ink);
        }
        let keyboard = rect(x + 51, 17, 21, 14);
        c.flat(keyboard, 3, p.ink);
        c.flat(keyboard.inset(1), 2, p.pane);
        for row in 0..2 {
            for k in 0..4 {
                c.flat(rect(x + 54 + k * 4, 20 + row * 3, 2, 2), 0, p.ink);
            }
        }
        c.flat(rect(x + 57, 27, 9, 2), 1, p.ink);
        c.text(
            x + 79,
            15,
            Bold,
            p.ink,
            if self.user.br { "BR" } else { "US" },
        );
        c.glass(rect(x + 113, 17, 1, 14), 0, p.sub, 135);
        if self.has_clock() {
            c.center(rect(x + 114, 9, 66, 30), Bold, p.ink, self.clock.hour());
        }
        sliders(c, right.right() - 33, 18, 16, p.ink);
    }
    pub(super) fn clock_popover(&self, c: &mut Canvas, p: &Palette) {
        let r = self.clock_box();
        self.pane(c, p, r, 23);
        c.center(rect(r.x, r.y + 12, r.w, 82), Hour, p.ink, self.clock.hour());
        c.center(rect(r.x, r.y + 94, r.w, 32), Body, p.ink, self.clock.date());
    }
    pub(super) fn dock_ends(&self, c: &mut Canvas, p: &Palette, dock: Rect) {
        for (left, icon, label) in [
            (true, Icon::Launcher, "Espaços"),
            (
                false,
                Icon::Desktop,
                if self.hidden {
                    "Restaurar janelas"
                } else {
                    "Mostrar mesa"
                },
            ),
        ] {
            let r = self.shortcut(left);
            let hover = self.showing.is_none() && self.pointer && r.hit(self.position);
            let x = if left { r.right() + 23 } else { r.cx() };
            c.glass(rect(x, dock.y + 15, 1, 28), 0, p.sub, 126);
            if left {
                paint(c, icon, r.x, r.y - if hover { 4 } else { 0 }, r.w);
            } else if hover || self.hidden {
                c.flat(rect(x - 2, r.y + 4, 4, 30), 2, p.accent);
            }
            if hover {
                let width = Bold.width(label) + 20;
                let (w, _) = self.bounds();
                let tooltip = rect(
                    (r.cx() - width / 2).clamp(4, w - 4 - width),
                    if self.look().raised {
                        dock.bottom() + 10
                    } else {
                        dock.y - 39
                    },
                    width,
                    28,
                );
                c.flat(tooltip, 10, p.pane);
                c.center(tooltip, Bold, p.ink, label);
            }
        }
    }
}
