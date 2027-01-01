//! Barra de lugares e visualizações de Arquivos.
#![forbid(unsafe_code)]
use super::*;
use folders::*;
fn fit(s: &str, width: i32) -> &str {
    let mut part = s;
    while Small.width(part) > width && !part.is_empty() {
        part = &part[..part.char_indices().next_back().unwrap().0];
    }
    part
}
fn mark(c: &mut Canvas, x: i32, y: i32, i: usize, color: u32) {
    let points: &[(i32, i32)] = match i {
        0 => &[(-6, 6), (-1, -6), (6, 6), (3, 0), (-4, 0)],
        1 => &[
            (-8, 0),
            (0, -7),
            (8, 0),
            (6, -2),
            (6, 6),
            (2, 6),
            (2, 1),
            (-2, 1),
            (-2, 6),
            (-6, 6),
            (-6, -2),
        ],
        2 => &[
            (-7, -6),
            (7, -6),
            (7, 3),
            (-7, 3),
            (-7, -6),
            (-7, 3),
            (0, 3),
            (0, 6),
            (-3, 6),
            (3, 6),
        ],
        3 => &[(-5, 7), (-5, -7), (2, -7), (6, -3), (6, 7), (-5, 7)],
        4 => &[(0, -7), (0, 3), (-4, -1), (0, 3), (4, -1), (0, 3)],
        5 => &[
            (-7, 6),
            (-7, -6),
            (7, -6),
            (7, 6),
            (-7, 6),
            (0, -1),
            (3, 2),
            (6, -1),
        ],
        6 => &[(-4, 4), (-4, -4), (6, -7), (6, 2)],
        _ => &[
            (-7, -5),
            (2, -5),
            (2, 5),
            (-7, 5),
            (-7, -5),
            (2, -5),
            (2, -1),
            (7, -4),
            (7, 4),
            (2, 1),
        ],
    };
    lines(c, x, y, points, 2, color);
    if i == 4 {
        c.line((x - 6, y + 6), (x + 6, y + 6), 2, color)
    }
    if i == 6 {
        for (a, b) in [(-8, 3), (2, 1)] {
            c.flat(rect(x + a, y + b, 5, 4), 2, color)
        }
    }
}
// Silhueta de pasta com aba, folha interna e dobra frontal. O pictograma
// corresponde ao atalho lateral quando o item está na raiz pessoal.
fn directory(c: &mut Canvas, x: i32, y: i32, place: Option<usize>) {
    c.gradient(rect(x - 31, y - 23, 27, 14), 5, 0x85e5ff, 0x159ee6, 256);
    c.gradient(rect(x - 31, y - 18, 62, 40), 6, 0x47c2fd, 0x126acb, 256);
    c.flat(rect(x - 27, y - 14, 54, 21), 4, 0xb8eaff);
    c.flat(rect(x - 26, y - 12, 52, 23), 4, 0xf3fbff);
    c.gradient(rect(x - 32, y - 9, 64, 33), 6, 0xc5f5ff, 0x1261d6, 256);
    c.gradient(rect(x - 31, y - 8, 62, 31), 5, 0x62d9ff, 0x1685ee, 256);
    if let Some(i) = place {
        mark(c, x, y + 7, i, 0x126ab7);
    }
}
impl Desktop {
    pub(super) fn draw_files(
        &self,
        c: &mut Canvas,
        p: &Palette,
        r: Rect,
        active: bool,
        sys: &System,
    ) {
        let v = &self.tools.files;
        let fs = &self.shell.fs;
        let hot = |b: Rect| active && b.hit(self.position);
        let apps = v.path.is_empty();
        c.gradient(
            rect(r.x + 1, r.y + 1, 163, r.h - 2),
            16,
            mix(p.tile, p.accent, 20),
            p.tile,
            230,
        );
        c.gradient(
            rect(r.x + 143, r.y + 1, 21, r.h - 2),
            0,
            mix(p.tile, p.accent, 20),
            p.tile,
            230,
        );
        c.glass(rect(r.x + 164, r.y + 1, 1, r.h - 2), 0, p.edge, 100);
        paint(c, Icon::Files, r.x + 18, r.y + 14, 20);
        c.text(r.x + 46, r.y + 16, Bold, p.ink, "Arquivos");
        c.text(r.x + 21, r.y + 50, Small, p.sub, "Locais");
        let recycle = trash(r);
        if hot(recycle) {
            c.flat(recycle, 9, mix(p.tile, p.accent, 31));
        }
        paint(
            c,
            if self.shell.trash_count() == 0 {
                Icon::Trash
            } else {
                Icon::TrashFull
            },
            recycle.x + 8,
            recycle.y + 6,
            20,
        );
        c.text(recycle.x + 36, recycle.y + 7, Small, p.ink, "Lixeira");
        c.flat(
            rect(r.x + 180, r.y + 51, r.w - 198, 1),
            0,
            mix(p.pane, p.edge, 125),
        );
        for (i, path) in PLACES.iter().enumerate() {
            if i != 0 && !fs.folder_exists(path) {
                continue;
            }
            let b = sidebar(r, i);
            let chosen = v.path == *path;
            if chosen || hot(b) {
                c.flat(b, 10, mix(p.tile, p.accent, if chosen { 45 } else { 23 }));
            }
            mark(
                c,
                b.x + 18,
                b.y + b.h / 2,
                i,
                if chosen { p.ink } else { p.accent },
            );
            c.text(
                b.x + 36,
                b.y + (b.h - 17) / 2,
                if chosen { Bold } else { Small },
                p.ink,
                LABELS[i],
            );
        }
        let back = v.preview.is_some() || (!apps && v.path != "/");
        if back {
            let b = up(r);
            c.flat(b, 9, p.tile);
            lines(c, b.cx(), b.y + 15, &[(2, -5), (-3, 0), (2, 5)], 2, p.ink);
        }
        let title = if apps {
            "Aplicativos"
        } else if v.path == "/" {
            "Início"
        } else {
            v.path.rsplit('/').next().unwrap_or("")
        };
        let x = r.x + if back { 218 } else { 183 };
        c.text(
            x,
            r.y + 16,
            Bold,
            p.ink,
            fit(
                title,
                if r.w < 700 {
                    mode(r).x - x - 62
                } else {
                    new_button(r).x - x - 14
                },
            ),
        );
        if let Some(input) = &v.edit {
            c.text(r.x + 184, r.y + 100, Body, p.ink, "Nome da nova pasta");
            let b = rect(r.x + 182, r.y + 128, r.w - 203, 36);
            c.flat(b, 10, p.accent);
            c.flat(rect(b.x + 2, b.y + 2, b.w - 4, b.h - 4), 8, p.tile);
            c.text(b.x + 12, b.y + 8, Body, p.ink, input.string());
            let caret = b.x + 14 + Body.width(input.string());
            c.line((caret, b.y + 9), (caret, b.y + 26), 2, p.accent);
            c.flat(confirm(r), 10, p.accent);
            c.center(confirm(r), Bold, p.on, "Criar");
            c.flat(cancel(r), 10, p.tile);
            c.center(cancel(r), Small, p.ink, "Cancelar");
            c.text(
                b.x,
                b.y + 102,
                Small,
                p.sub,
                if v.notice.is_empty() {
                    "Até 16 bytes. Enter cria e Esc cancela."
                } else {
                    v.notice
                },
            );
            return;
        }
        if let Some(path) = &v.preview {
            c.text(
                r.x + 185,
                r.y + 101,
                Title,
                p.ink,
                path.rsplit('/').next().unwrap_or(""),
            );
            let mut y = r.y + 145;
            for line in fs
                .read_local(path)
                .unwrap_or("Arquivo indisponível.")
                .split('\n')
            {
                let mut rest = line;
                loop {
                    if y > r.bottom() - 29 {
                        return;
                    }
                    let part = fit(rest, r.w - 214);
                    c.text(r.x + 186, y, Small, p.ink, part);
                    y += 21;
                    if part.is_empty() || part.len() == rest.len() {
                        break;
                    }
                    rest = &rest[part.len()..];
                }
            }
            return;
        }
        if !apps && fs.folder_exists(&v.path) {
            c.flat(
                create_area(r),
                16,
                if hot(create_area(r)) {
                    p.accent
                } else {
                    p.tile
                },
            );
            c.center(
                create_area(r),
                Bold,
                if hot(create_area(r)) { p.on } else { p.ink },
                if r.w < 700 { "+" } else { "+ Nova pasta" },
            );
        }
        let b = mode(r);
        c.flat(b, 16, p.tile);
        c.flat(
            rect(b.x + if v.grid { 3 } else { 39 }, b.y + 3, 36, 26),
            13,
            mix(p.tile, p.accent, 62),
        );
        for j in 0..4 {
            c.flat(
                rect(b.x + 14 + j % 2 * 8, b.y + 9 + j / 2 * 8, 6, 6),
                2,
                if v.grid { p.ink } else { p.sub },
            );
        }
        for j in 0..3 {
            let y = b.y + 10 + j * 6;
            let col = if v.grid { p.sub } else { p.ink };
            c.flat(rect(b.x + 48, y - 1, 3, 3), 1, col);
            c.line((b.x + 54, y), (b.x + 64, y), 2, col);
        }
        if !v.grid {
            c.text(r.x + 200, r.y + 65, Small, p.sub, "Nome");
            let field = if apps { "Tamanho" } else { "Tipo" };
            c.text(
                r.right() - 34 - Small.width(field),
                r.y + 65,
                Small,
                p.sub,
                field,
            );
        }
        let files = sys.board.lines();
        let total = if apps { 3 } else { fs.entries(&v.path).count() };
        let start = v.start(total);
        let pages = if apps {
            files.count
        } else {
            total.div_ceil(v.per_page()).max(1)
        };
        let current = if apps {
            files.page
        } else {
            start / v.per_page() + 1
        };
        for i in 0..v.per_page().min(total - start) {
            let (name, kind, icon) = if apps {
                let Some(&(name, size)) = files.items.get(i) else {
                    continue;
                };
                (name, size, document(i))
            } else {
                let Some((name, dir)) = fs.entries(&v.path).nth(start + i) else {
                    continue;
                };
                if dir {
                    (name, "Pasta", Icon::Files)
                } else {
                    (name, "Texto", Icon::Notes)
                }
            };
            let b = if apps && !v.grid {
                ws::file_row(r, i)
            } else {
                cell(r, i, v.grid)
            };
            let selected = !apps && v.selected == Some(start + i);
            if selected || hot(b) || (!v.grid && i % 2 == 0) {
                c.flat(
                    b,
                    11,
                    mix(
                        p.tile,
                        p.accent,
                        if selected {
                            75
                        } else if hot(b) {
                            30
                        } else {
                            0
                        },
                    ),
                );
            }
            if v.grid {
                let cy = b.y + b.h / 2 - 12;
                if icon == Icon::Files {
                    directory(
                        c,
                        b.cx(),
                        cy,
                        if v.path == "/" {
                            LABELS
                                .iter()
                                .position(|&label| label == name)
                                .filter(|&id| id >= 2)
                        } else {
                            None
                        },
                    );
                } else {
                    paint(c, icon, b.cx() - 18, cy - 18, if apps { 36 } else { 38 });
                }
                let label = fit(name, b.w - 10);
                let caption = rect(
                    b.cx() - Small.width(label) / 2 - 5,
                    cy + 30,
                    Small.width(label) + 10,
                    21,
                );
                if selected {
                    c.flat(caption, 6, p.accent);
                }
                c.center(caption, Small, if selected { p.on } else { p.ink }, label);
            } else {
                let cy = b.y + b.h / 2;
                paint(c, icon, b.x + 12, cy - 18, if apps { 36 } else { 38 });
                let end = b.right() - Small.width(kind) - 16;
                c.text(b.x + 63, cy - 9, Small, p.ink, fit(name, end - b.x - 72));
                c.text(end, cy - 9, Small, p.sub, kind);
            }
        }
        if total == 0 {
            c.center(
                rect(r.x + 174, r.y + 100, r.w - 190, r.h - 164),
                Body,
                p.sub,
                if fs.folder_exists(&v.path) {
                    "Pasta vazia"
                } else {
                    "Pasta indisponível"
                },
            );
        }
        let hint = if apps {
            "Abra com dois cliques"
        } else {
            if !v.notice.is_empty() {
                v.notice
            } else if self.user.guest() {
                "Convidado"
            } else if self.user.writable_home() {
                "Seven Dados"
            } else if self.user.has_homes() {
                "Só leitura"
            } else {
                "Nesta sessão"
            }
        };
        c.text(
            r.x + 184,
            r.bottom() - 44,
            Small,
            p.sub,
            Line::format(format_args!("{hint}    {current} / {pages}")).text(),
        );
        if pages > 1 {
            c.flat(ws::page_button(r), 10, p.tile);
            c.center(ws::page_button(r), Bold, p.ink, "Próxima página");
        }
    }
}
