//! Tela de inicialização. Todos os passos são inteiros e não alocam memória.

use core::fmt::{self, Write};

/// `stride` é a distância em pixels entre duas linhas do framebuffer XRGB8888.
pub fn draw(pixels: &mut [u32], width: usize, height: usize, stride: usize, virtio: bool) {
    let Some(mut screen) = Screen::new(pixels, width, height, stride) else {
        return;
    };
    screen.sky();
    let h = height as i32;
    let scale = h.min(width as i32 * 3 / 2);
    let logo = scale * 85 / 100;
    screen.emblema(logo, width as i32 * 8, h * 33 / 100 - logo * 28 / 100);
    let driver = if virtio { "VirtIO GPU" } else { "Framebuffer" };
    Label::center(
        &mut screen,
        h * 33 / 100,
        scale * 39 / 1000,
        7,
        0xe8faff,
        format_args!("SEVEN GENESIS"),
    );
    if width >= 640 && height >= 480 {
        Label::center(
            &mut screen,
            h * 835 / 1000,
            (scale / 51).max(11),
            5,
            0xc2f0ff,
            format_args!("Enter abre o terminal"),
        );
    }
    let info_size = (scale / 56).max(11).min(width as i32 / 34);
    Label::center(
        &mut screen,
        h * 905 / 1000,
        info_size,
        5,
        0x98c6e8,
        format_args!("Vídeo   ·   {driver}   ·   {width} × {height}"),
    );
}

use crate::apps::Cards;
const TINT: [u32; 3] = [0x56d9ff, 0xaba3ff, 0x4ce6be];

#[derive(Clone, Copy)]
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Area {
    fn file(w: usize, h: usize, index: usize) -> Self {
        let step = (h * 5 / 16).max(94).min(w * 3 / 10);
        let half = step * 9 / 20;
        let height = (h * 3 / 16).max(46).min(step * 3 / 4);
        Self {
            x: w / 2 + index * step - step - half,
            y: h * 5 / 8 - height / 2,
            w: half * 2,
            h: height,
        }
    }
    // Mesma curva nos cantos visíveis e na seleção com o mouse.
    fn inset(self, row: usize) -> usize {
        let r = self.h.min(self.w) / 12;
        let d = r.saturating_sub(row.min(self.h - row - 1));
        r - (r * r - d * d).isqrt()
    }
}

pub fn hit(w: usize, h: usize, x: usize, y: usize) -> Option<usize> {
    if !(320..=4096).contains(&w) || !(200..=2160).contains(&h) {
        return None;
    }
    (0..3).find(|&i| {
        let area = Area::file(w, h, i);
        if !(area.y..area.y + area.h).contains(&y) {
            return false;
        }
        let inset = area.inset(y - area.y);
        (area.x + inset..area.x + area.w - inset).contains(&x)
    })
}

/// Exibe o nome de cada arquivo e os dados do catálogo recebido do núcleo.
pub fn messages(pixels: &mut [u32], width: usize, height: usize, stride: usize, lines: Cards<'_>) {
    let Some(mut screen) = Screen::new(pixels, width, height, stride) else {
        return;
    };
    let h = height as i32;
    let size = (h / 49).max(8).min(width as i32 / 36);
    Label::center(
        &mut screen,
        h * 44 / 100,
        size,
        5,
        0x9eeaff,
        format_args!(
            "{}",
            if lines.count > 1 {
                "Duplo clique para abrir   ·   Espaço muda página"
            } else {
                "Laboratório   ·   Duplo clique para abrir"
            }
        ),
    );

    if lines.count > 1 {
        Label::center(
            &mut screen,
            h * 731 / 1000,
            size,
            5,
            0xd4f2ff,
            format_args!("{} / {}", lines.page, lines.count),
        );
    }
    for (index, (name, detail)) in lines.items.into_iter().enumerate() {
        let area = Area::file(width, height, index);
        let mut card = screen.panel(area, TINT[index]);
        let scale = (area.h.min(area.w * 2 / 3)) as i32;
        let cy = (area.h as i32 - scale) / 2;
        let name_width = name.chars().map(|c| glyph(c).0 + 5).sum::<i32>() + 12;
        card.icon(index, cy + scale * 12 / 100, scale * 36 / 100);
        Label::center(
            &mut card,
            cy + scale * 56 / 100,
            (scale / 8).max(6).min(area.w as i32 * 16 / name_width),
            5,
            0xf0fbff,
            format_args!("{name}"),
        );
        let units = detail.chars().take(14).map(|c| glyph(c).0 + 5).sum::<i32>();
        let size = (scale / 10).max(6).min(area.w as i32 * 16 / (units + 8));
        Label::center(
            &mut card,
            cy + scale * 77 / 100,
            size,
            5,
            0xa7c6df,
            format_args!("{detail:.14}"),
        );
    }
}

/// Substitui o catálogo pelo resultado real, inclusive o código de retorno.
pub fn result(
    pixels: &mut [u32],
    w: usize,
    h: usize,
    pitch: usize,
    file: (usize, &str),
    message: &str,
    status: Option<i32>,
) {
    let Some(mut screen) = Screen::new(pixels, w, h, pitch) else {
        return;
    };
    let (index, name) = file;
    if index >= 3 {
        return;
    }
    let width = (h * 15 / 16).min(w * 9 / 10).max(300);
    let area = Area {
        x: (w - width) / 2,
        y: h * 40 / 100,
        w: width,
        h: h * 34 / 100,
    };
    let tint = if status.is_some() {
        TINT[index]
    } else {
        0xffbd81
    };
    let mut panel = screen.panel(area, tint);
    let height = area.h as i32;
    let scale = height.min(width as i32 / 2);
    let small = (scale / 18).max(7);
    panel.icon(index, height * 7 / 100, scale / 5);
    Label::center(
        &mut panel,
        height * 32 / 100,
        (scale / 14).max(7),
        5,
        tint,
        format_args!("Laboratório  ·  {name}"),
    );
    if let Some(code) = status {
        // Até 48 caracteres em células com largura uniforme.
        let n = message.chars().take(48).count() as i32;
        let cell = (scale / 13).max(6).min((width as i32 - 20) / n.max(1));
        let x = (width as i32 - n * cell) / 2;
        panel.mono(
            x,
            height * 49 / 100,
            cell,
            0xf2fbff,
            message.chars().take(48),
        );
        Label::center(
            &mut panel,
            height * 67 / 100,
            small,
            5,
            0xb8d9f0,
            format_args!("Retorno: {code}"),
        );
    } else {
        Label::center(
            &mut panel,
            height * 55 / 100,
            (scale / 15).max(7),
            5,
            0xffdfc1,
            format_args!("Formato fora do perfil de teste"),
        );
    }
    Label::center(
        &mut panel,
        height * 85 / 100,
        small,
        5,
        0x93d5ee,
        format_args!("Clique ou Esc para voltar"),
    );
}

/// Redesenha as últimas doze linhas e a entrada em edição, sem estado global.
/// O histórico é cronológico. A entrada não inclui o prompt.
pub fn terminal(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    stride: usize,
    history: &[&str],
    input: &str,
) {
    let Some(mut screen) = Screen::new(pixels, width, height, stride) else {
        return;
    };
    const BG: u32 = 0x061327;
    const COMMAND: u32 = 0x60deff;
    const PROMPT: &str = "seven > ";
    let w = width as i32;
    let h = height as i32;
    // Reserve uma célula para o cursor mesmo com o comando de 50 colunas.
    let min_columns = 50 + PROMPT.len() as i32 + 1;
    let margin = (w / 16).min(h / 10).min((w - 5 * min_columns) / 2);
    let header = h * 15 / 100;
    let footer = h * 86 / 100;
    let pitch = (w - 2 * margin) / min_columns;
    let cell = pitch.min(h / 42).max(5);
    let columns = (w - 2 * margin) / cell;

    // Faixas lisas, escritas em sequência. A curva ocupa somente o cabeçalho.
    for y in 0..height {
        let row = &mut screen.pixels[y * stride..][..width];
        row.fill(match y as i32 {
            yy if yy < header => 0x0b2141,
            yy if yy == header || yy == footer => 0x1a4061,
            yy if yy > footer => 0x091d38,
            _ => BG,
        });
    }
    screen.orbit(header);
    let logo_scale = h.min(w) / 4;
    let logo_x = margin + logo_scale * 96 / 800;
    screen.emblema(
        logo_scale,
        logo_x * 16,
        (header - logo_scale * 176 / 800) / 2,
    );
    let title_size = (h / 32).min(w / 28).max(9);
    let mut title = Label {
        screen: &mut screen,
        x: (2 * logo_x - margin + title_size) * 16,
        y: (header - title_size) * 8,
        size: title_size,
        spacing: 5,
        color: 0xf1fbff,
        measure: false,
    };
    let _ = title.write_str("Terminal Genesis");

    let line_height = (footer - header) / 14;
    for (row, line) in history[history.len().saturating_sub(12)..]
        .iter()
        .enumerate()
    {
        let y = header + (row as i32 + 1) * line_height;
        let color = if line.starts_with(PROMPT) || line.starts_with("> ") {
            COMMAND
        } else {
            0xd3e5f7
        };
        screen.mono(margin, y, cell, color, line.chars().take(columns as usize));
    }
    let y = (footer + h - cell) / 2;
    let start = screen.mono(margin, y, cell, COMMAND, PROMPT.chars());
    let limit = columns as usize - PROMPT.len() - 1;
    let skip = input.chars().count().saturating_sub(limit);
    let cursor = screen.mono(start, y, cell, 0xf1fbff, input.chars().skip(skip));
    for yy in y - cell / 6..y + cell * 4 / 3 {
        let first = yy as usize * stride + cursor as usize + (cell / 6) as usize;
        screen.pixels[first..first + (cell / 5).max(2) as usize].fill(COMMAND);
    }
}

struct Screen<'a> {
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    stride: usize,
}

// Mistura por canal em ponto fixo. Os canais R e B cabem na mesma operação.
fn mix(a: u32, b: u32, t: u32) -> u32 {
    if t == 0 {
        return a;
    }
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8;
    let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t) >> 8;
    (rb & 0xff00ff) | (g & 0xff00)
}

impl<'a> Screen<'a> {
    fn new(pixels: &'a mut [u32], width: usize, height: usize, stride: usize) -> Option<Self> {
        if !(320..=4096).contains(&width)
            || !(200..=2160).contains(&height)
            || stride < width
            || pixels.len() < width
            || (pixels.len() - width) / stride < height - 1
        {
            return None;
        }
        Some(Self {
            pixels,
            width,
            height,
            stride,
        })
    }

    // Desenha um painel opaco e devolve uma janela limitada à sua área.
    fn panel(&mut self, area: Area, tint: u32) -> Screen<'_> {
        let start = area.y * self.stride + area.x;
        let panel = Screen {
            pixels: &mut self.pixels[start..],
            width: area.w,
            height: area.h,
            stride: self.stride,
        };
        for y in 0..area.h {
            let edge = area.inset(y);
            let row = &mut panel.pixels[y * panel.stride..][..area.w];
            let t = (y * 256 / area.h) as u32;
            let border = mix(0x102f51, tint, 105 - t / 4);
            row[edge..area.w - edge].fill(border);
            if y > 0 && y + 1 < area.h {
                let inner = (edge + 1).max(area.inset(y - 1)).max(area.inset(y + 1));
                let bg = mix(mix(0x0b2040, tint, 24), 0x081932, t);
                row[inner..area.w - inner].fill(bg);
            }
        }
        panel
    }

    fn icon(&mut self, index: usize, top: i32, size: i32) {
        let tint = TINT[index];
        let width = size * 4 / 5;
        let left = (self.width as i32 - width) / 2;
        let fold = size / 4;
        for y in 0..size {
            let cut = (fold - y).max(0);
            let round = (size / 18 - y.min(size - 1 - y)).max(0);
            let start = (top + y) as usize * self.stride + left as usize;
            let row = &mut self.pixels[start..start + width as usize];
            let end = (width - cut.max(round)) as usize;
            row[round as usize..end].fill(mix(tint, 0xffffff, ((size - y) * 96 / size) as u32));
            if y < fold {
                row[(width - fold) as usize..end].fill(mix(tint, 0x051b3d, 105));
            }
        }
        // Pictogramas vetoriais de console, grade de módulos e pacote.
        #[rustfmt::skip]
        let symbol: &[(i8,i8)] = match index {
            0=> &[(1,4),(6,9),(1,14),LIFT,(7,14),(15,14)],
            1=> &[(1,3),(15,3),(15,16),(1,16),(1,3),LIFT,(8,3),(8,16),LIFT,(1,9),(15,9)],
            _=> &[(0,5),(8,1),(16,5),(16,13),(8,17),(0,13),(0,5),(8,9),(16,5),LIFT,(8,9),(8,17)],
        };
        let unit = size / 2;
        self.path(
            symbol,
            self.width as i32 * 8 - 8 * unit,
            top * 16 + size * 5,
            unit,
            unit,
            0x0a2645,
        );
    }

    // Arco iluminado no cabeçalho, em décimos sextos de pixel.
    fn orbit(&mut self, header: i32) {
        let w = self.width as i32;
        let radius = header * 5;
        for x in w / 2..w {
            let u = (w - x) * 4096 / w;
            let rim = header * 5 + ((u * u * header) >> 18);
            for y in ((rim - radius) / 16).max(0)..header {
                let alt = y * 16 - rim;
                let light = (radius - alt.abs()).max(0) * 256 / radius;
                let base = if alt < 0 { 0x0b2141 } else { 0x071932 };
                let haze = mix(base, 0x117bd6, ((light * light) >> 8) as u32);
                let edge = (256 - alt.abs() * 12).max(0);
                self.pixels[y as usize * self.stride + x as usize] =
                    mix(haze, 0x85f6ff, edge as u32);
            }
        }
    }

    // Células fixas no terminal. Comprime só as letras largas para manter
    // alinhadas tanto as colunas de dados quanto o cursor.
    fn mono(
        &mut self,
        mut x: i32,
        y: i32,
        cell: i32,
        color: u32,
        text: impl Iterator<Item = char>,
    ) -> i32 {
        let size = cell * 17 / 15;
        for c in text {
            // Hastes e algarismos têm desenho próprio para leitura em colunas.
            #[rustfmt::skip]
            let (width, path): (i32, &[(i8,i8)]) = match c {
                'I' => (8, &[(0,0),(8,0),LIFT,(4,0),(4,16),LIFT,(0,16),(8,16)]),
                'i' => (8, &[(1,5),(4,5),(4,16),LIFT,(0,16),(8,16),LIFT,(4,0),(4,0)]),
                'j' => (7, &[(3,5),(6,5),(6,18),(5,20),(3,21),(0,21),LIFT,(6,0),(6,0)]),
                'l' => (8, &[(0,0),(3,0),(3,14),(5,16),(8,16)]),
                '1' => (8, &[(0,3),(4,0),(4,16),LIFT,(0,16),(8,16)]),
                '0' => (10, &[(3,0),(7,0),(9,2),(10,5),(10,11),(9,14),(7,16),(3,16),(1,14),(0,11),(0,5),(1,2),(3,0),LIFT,(5,7),(5,9)]),
                _ => glyph(c),
            };
            let scale = size.min(cell * 11 / width.max(1));
            let start = x * 16 + (cell * 16 - width * scale) / 2;
            self.path(path, start, y * 16, scale, size, color);
            x += cell;
        }
        x
    }

    fn path(&mut self, path: &[(i8, i8)], x: i32, y: i32, sx: i32, sy: i32, color: u32) {
        let mut from = None;
        for &(u, v) in path {
            if (u, v) == LIFT {
                from = None;
                continue;
            }
            let to = (x + u as i32 * sx, y + v as i32 * sy);
            if let Some(a) = from {
                self.line(a, to, (sy * 7 / 8).max(8), color);
            }
            from = Some(to);
        }
    }

    fn sky(&mut self) {
        // Uma altura de 800 unidades mantém as proporções em todos os modos.
        // A curva do horizonte conserva 4 bits fracionários para suavizar a borda.
        let step = (800 << 12) / self.height as i32;
        for y in 0..self.height {
            let row = &mut self.pixels[y * self.stride..][..self.width];
            let v = ((y as i32 * step) >> 8) - 617 * 16;
            let dy = (v >> 4) + 306;
            let mut u = -(self.width as i32 / 2) * step;
            for p in row {
                // Além desse limite os dois brilhos já são nulos. Evite
                // elevar coordenadas extremas de telas ultralargas ao quadrado.
                let x = (u >> 8).clamp(-16384, 16384);
                u += step;
                let xx = x * x;
                let alt = (xx >> 16) - v;
                let edge = (256 - (xx >> 19)).max(0);
                let halo = (256 - ((dy * dy + (xx >> 8)) >> 10)).max(0);
                let mut color = if alt >= 0 {
                    let sky = mix(0x050e24, 0x0b3676, ((halo * halo) >> 8) as u32);
                    let air = (256 - (alt >> 3)).max(0);
                    mix(sky, 0x1267e6, ((air * air * edge) >> 16) as u32)
                } else {
                    mix(
                        0x040d20,
                        0x073583,
                        (((256 + (alt >> 1)).max(0) * edge) >> 8) as u32,
                    )
                };
                let glow = (256 - alt.abs()).max(0);
                color = mix(color, 0x20caff, ((glow * glow * edge) >> 16) as u32);
                let rim = (256 - alt.abs() * 8).max(0);
                *p = mix(color, 0xd5ffff, ((rim * edge) >> 8) as u32);
            }
        }
        // Conjunto reprodutível de estrelas, mantendo o centro livre para a marca.
        let mut seed = 7u32;
        for _ in 0..self.width * self.height / 5500 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = (seed >> 8) as usize % self.width;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let y = (seed >> 8) as usize % (self.height * 3 / 4);
            if x.abs_diff(self.width / 2) < self.height / 3
                && y.abs_diff(self.height * 2 / 5) < self.height / 4
            {
                continue;
            }
            let i = y * self.stride + x;
            let t = 32 + (seed & 127);
            self.pixels[i] = mix(self.pixels[i], 0xa6e0ff, t);
            if t >= 155 && x > 0 && x + 1 < self.width && y > 0 {
                for j in [i - 1, i + 1, i - self.stride, i + self.stride] {
                    self.pixels[j] = mix(self.pixels[j], 0x89d6ff, 48);
                }
            }
        }
    }

    fn emblema(&mut self, h: i32, cx: i32, top: i32) {
        let side = h * 176 / 800;
        let size = match side {
            0..=22 => 20,
            23..=28 => 24,
            29..=66 => 32,
            _ => 96,
        };
        let rows = self.height.min(self.pixels.len() / self.stride);
        let mut c = crate::canvas::Canvas::new(self.pixels, self.stride, self.width, rows);
        crate::icons::paint(
            &mut c,
            crate::icons::Icon::Brand,
            cx / 16 - size / 2,
            top + (side - size) / 2,
            size,
        );
    }

    // Segmento de pontas arredondadas, em unidades de 1/16 de pixel.
    fn line(&mut self, a: (i32, i32), b: (i32, i32), r: i32, color: u32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).max(1);
        let outer = (r + 8) * (r + 8);
        let inner = (r - 8).max(0) * (r - 8).max(0);
        let x0 = ((a.0.min(b.0) - r - 8) / 16).max(0);
        let x1 = ((a.0.max(b.0) + r + 8) / 16 + 1).min(self.width as i32);
        let y0 = ((a.1.min(b.1) - r - 8) / 16).max(0);
        let y1 = ((a.1.max(b.1) + r + 8) / 16 + 1).min(self.height as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x * 16 + 8 - a.0, y * 16 + 8 - a.1);
                let t = (px * dx + py * dy).clamp(0, len);
                let qx = px - (t as i64 * dx as i64 / len as i64) as i32;
                let qy = py - (t as i64 * dy as i64 / len as i64) as i32;
                let d = qx * qx + qy * qy;
                if d < outer {
                    let alpha = (outer - d.max(inner)) * 256 / (outer - inner);
                    let i = y as usize * self.stride + x as usize;
                    self.pixels[i] = mix(self.pixels[i], color, alpha as u32);
                }
            }
        }
    }
}

struct Label<'s, 'p> {
    screen: &'s mut Screen<'p>,
    x: i32,
    y: i32,
    size: i32,
    spacing: i32,
    color: u32,
    measure: bool,
}

impl<'s, 'p> Label<'s, 'p> {
    fn center(
        screen: &'s mut Screen<'p>,
        y: i32,
        size: i32,
        spacing: i32,
        color: u32,
        args: fmt::Arguments<'_>,
    ) {
        // Formatar duas vezes dispensa um buffer para montar o texto.
        let mut label = Self {
            screen,
            x: 0,
            y: y * 16,
            size,
            spacing,
            color,
            measure: true,
        };
        let _ = label.write_fmt(args);
        label.x = label.screen.width as i32 * 8 - (label.x - spacing * size) / 2;
        label.measure = false;
        let _ = label.write_fmt(args);
    }
}
impl Write for Label<'_, '_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for c in text.chars() {
            let (width, path) = glyph(c);
            if !self.measure {
                self.screen
                    .path(path, self.x, self.y, self.size, self.size, self.color);
            }
            self.x += (width + self.spacing) * self.size;
        }
        Ok(())
    }
}

// Alfabeto de traço único em uma grade de 16 unidades de altura.
const LIFT: (i8, i8) = (-1, -1);
#[rustfmt::skip]
fn glyph(c: char) -> (i32, &'static [(i8,i8)]) {
    match c {
        '!' => (0, &[(0,0),(0,11),LIFT,(0,16),(0,16)]),
        '0' => (10, &[(3,0),(7,0),(9,2),(10,5),(10,11),(9,14),(7,16),(3,16),(1,14),(0,11),(0,5),(1,2),(3,0)]),
        '1' => (6, &[(0,4),(5,0),(5,16)]),
        '2' => (10, &[(0,3),(1,1),(3,0),(7,0),(9,1),(10,3),(10,5),(9,7),(0,16),(10,16)]),
        '3' => (10, &[(0,0),(10,0),(4,7),(7,7),(9,8),(10,10),(10,13),(9,15),(7,16),(3,16),(0,14)]),
        '4' => (11, &[(8,16),(8,0),(0,11),(11,11)]),
        '5' => (10, &[(10,0),(1,0),(0,8),(3,7),(7,7),(9,8),(10,10),(10,13),(9,15),(7,16),(3,16),(0,14)]),
        '6' => (10, &[(9,1),(7,0),(4,0),(2,1),(0,5),(0,13),(2,16),(7,16),(10,13),(10,10),(7,7),(3,7),(0,9)]),
        '7' => (10, &[(0,0),(10,0),(3,16)]),
        '8' => (10, &[(3,8),(1,6),(1,2),(3,0),(7,0),(9,2),(9,6),(7,8),(3,8),(0,10),(0,14),(3,16),(7,16),(10,14),(10,10),(7,8)]),
        '9' => (10, &[(1,15),(3,16),(6,16),(8,15),(10,11),(10,3),(8,0),(3,0),(0,3),(0,6),(3,9),(7,9),(10,7)]),
        'A' => (13, &[(0,16),(6,0),(7,0),(13,16),LIFT,(3,10),(10,10)]),
        'B' => (11, &[(0,0),(0,16),(8,16),(10,15),(11,13),(11,11),(10,9),(8,8),(0,8),LIFT,(7,8),(9,7),(10,5),(10,3),(9,1),(7,0),(0,0)]),
        'C' => (12, &[(12,2),(9,0),(4,0),(1,2),(0,5),(0,11),(1,14),(4,16),(9,16),(12,14)]),
        'D' => (12, &[(0,0),(0,16),(7,16),(11,14),(12,11),(12,5),(11,2),(7,0),(0,0)]),
        'E' => (10, &[(10,0),(0,0),(0,16),(10,16),LIFT,(0,8),(8,8)]),
        'F' => (10, &[(0,16),(0,0),(10,0),LIFT,(0,8),(8,8)]),
        'G' => (12, &[(11,2),(9,0),(4,0),(1,2),(0,5),(0,11),(1,14),(4,16),(9,16),(12,14),(12,9),(7,9)]),
        'H' => (12, &[(0,0),(0,16),LIFT,(12,0),(12,16),LIFT,(0,8),(12,8)]),
        'I' => (0, &[(0,0),(0,16)]),
        'J' => (9, &[(9,0),(9,12),(8,15),(6,16),(3,16),(1,15),(0,13)]),
        'K' => (11, &[(0,0),(0,16),LIFT,(11,0),(0,11),LIFT,(4,7),(11,16)]),
        'L' => (10, &[(0,0),(0,16),(10,16)]),
        'M' => (14, &[(0,16),(0,0),(7,11),(14,0),(14,16)]),
        'N' => (12, &[(0,16),(0,0),(12,16),(12,0)]),
        'O' => (12, &[(4,0),(8,0),(11,2),(12,5),(12,11),(11,14),(8,16),(4,16),(1,14),(0,11),(0,5),(1,2),(4,0)]),
        'P' => (11, &[(0,16),(0,0),(7,0),(10,1),(11,4),(11,5),(10,8),(7,9),(0,9)]),
        'Q' => (12, &[(4,0),(8,0),(11,2),(12,5),(12,11),(11,14),(8,16),(4,16),(1,14),(0,11),(0,5),(1,2),(4,0),LIFT,(8,12),(13,17)]),
        'R' => (11, &[(0,16),(0,0),(7,0),(10,1),(11,4),(11,5),(10,8),(7,9),(0,9),LIFT,(6,9),(11,16)]),
        'S' => (11, &[(11,2),(8,0),(3,0),(1,1),(0,3),(0,5),(2,7),(9,9),(11,11),(11,13),(10,15),(8,16),(3,16),(0,14)]),
        'T' => (12, &[(0,0),(12,0),LIFT,(6,0),(6,16)]),
        'U' => (12, &[(0,0),(0,11),(1,14),(4,16),(8,16),(11,14),(12,11),(12,0)]),
        'V' => (13, &[(0,0),(6,16),(7,16),(13,0)]),
        'W' => (16, &[(0,0),(4,16),(8,3),(12,16),(16,0)]),
        'X' => (12, &[(0,0),(12,16),LIFT,(12,0),(0,16)]),
        'Y' => (12, &[(0,0),(6,9),(12,0),LIFT,(6,9),(6,16)]),
        'Z' => (11, &[(0,0),(11,0),(0,16),(11,16)]),
        'a' => (9, &[(1,6),(3,5),(7,5),(9,7),(9,16),LIFT,(9,10),(2,10),(0,12),(0,14),(2,16),(6,16),(9,14)]),
        'b' => (9, &[(0,0),(0,16),LIFT,(0,7),(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(0,14)]),
        'ç' => (9, &[(9,6),(7,5),(3,5),(1,6),(0,8),(0,13),(1,15),(3,16),(7,16),(9,15),LIFT,(5,16),(4,18),(6,19),(6,20),(5,21),(3,21)]),
        'c' => (9, &[(9,6),(7,5),(3,5),(1,6),(0,8),(0,13),(1,15),(3,16),(7,16),(9,15)]),
        'd' => (9, &[(9,0),(9,16),LIFT,(9,7),(6,5),(3,5),(1,6),(0,8),(0,13),(1,15),(3,16),(6,16),(9,14)]),
        'e' => (9, &[(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),(6,5),(8,6),(9,8),(9,10),(0,10)]),
        'f' => (7, &[(2,16),(2,2),(4,0),(7,0),LIFT,(0,5),(6,5)]),
        'g' => (9, &[(9,5),(9,18),(8,20),(6,21),(2,21),(0,20),LIFT,(9,7),(6,5),(3,5),(1,6),(0,8),(0,13),(1,15),(3,16),(6,16),(9,14)]),
        'h' => (9, &[(0,0),(0,16),LIFT,(0,7),(3,5),(7,5),(9,7),(9,16)]),
        'i' => (0, &[(0,5),(0,16),LIFT,(0,0),(0,0)]),
        'j' => (3, &[(3,5),(3,19),(2,21),(0,21),LIFT,(3,0),(3,0)]),
        'k' => (9, &[(0,0),(0,16),LIFT,(9,5),(0,13),LIFT,(4,10),(9,16)]),
        'l' => (2, &[(0,0),(0,14),(2,16)]),
        'm' => (16, &[(0,5),(0,16),LIFT,(0,7),(3,5),(6,5),(8,7),(8,16),LIFT,(8,7),(11,5),(14,5),(16,7),(16,16)]),
        'n' => (9, &[(0,5),(0,16),LIFT,(0,7),(3,5),(7,5),(9,7),(9,16)]),
        'o' => (9, &[(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5)]),
        'p' => (9, &[(0,5),(0,21),LIFT,(0,7),(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(0,14)]),
        'q' => (9, &[(9,5),(9,21),LIFT,(9,7),(6,5),(3,5),(1,6),(0,8),(0,13),(1,15),(3,16),(6,16),(9,14)]),
        'r' => (6, &[(0,5),(0,16),LIFT,(0,8),(3,5),(6,5)]),
        's' => (8, &[(8,6),(6,5),(2,5),(0,7),(0,8),(2,10),(6,11),(8,13),(8,14),(6,16),(2,16),(0,15)]),
        't' => (6, &[(2,1),(2,14),(4,16),(6,16),LIFT,(0,5),(6,5)]),
        'u' => (9, &[(0,5),(0,14),(2,16),(6,16),(9,14),LIFT,(9,5),(9,16)]),
        'v' => (10, &[(0,5),(5,16),(10,5)]),
        'w' => (14, &[(0,5),(3,16),(7,7),(11,16),(14,5)]),
        'x' => (9, &[(0,5),(9,16),LIFT,(9,5),(0,16)]),
        'y' => (10, &[(0,5),(5,16),LIFT,(10,5),(3,20),(1,21),(0,21)]),
        'z' => (9, &[(0,5),(9,5),(0,16),(9,16)]),
        '·' => (0, &[(0,9),(0,9)]),
        '×' => (8, &[(0,5),(8,13),LIFT,(8,5),(0,13)]),
        'ó' => (9, &[(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),LIFT,(4,2),(6,-1)]),
        'á' => (9, &[(1,6),(3,5),(7,5),(9,7),(9,16),LIFT,(9,10),(2,10),(0,12),(0,14),(2,16),(6,16),(9,14),LIFT,(4,2),(6,-1)]),
        'í' => (0, &[(0,5),(0,16),LIFT,(0,2),(2,-1)]),
        'à' => (9, &[(1,6),(3,5),(7,5),(9,7),(9,16),LIFT,(9,10),(2,10),(0,12),(0,14),(2,16),(6,16),(9,14),LIFT,(4,2),(2,-1)]),
        'â' => (9, &[(1,6),(3,5),(7,5),(9,7),(9,16),LIFT,(9,10),(2,10),(0,12),(0,14),(2,16),(6,16),(9,14),LIFT,(1,2),(4,-1),(7,2)]),
        'ã' => (9, &[(1,6),(3,5),(7,5),(9,7),(9,16),LIFT,(9,10),(2,10),(0,12),(0,14),(2,16),(6,16),(9,14),LIFT,(1,2),(2,0),(3,0),(5,2),(6,2),(7,0)]),
        'é' => (9, &[(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),(6,5),(8,6),(9,8),(9,10),(0,10),LIFT,(4,2),(6,-1)]),
        'ê' => (9, &[(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),(6,5),(8,6),(9,8),(9,10),(0,10),LIFT,(1,2),(4,-1),(7,2)]),
        'ô' => (9, &[(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),LIFT,(1,2),(4,-1),(7,2)]),
        'õ' => (9, &[(3,5),(6,5),(8,6),(9,8),(9,13),(8,15),(6,16),(3,16),(1,15),(0,13),(0,8),(1,6),(3,5),LIFT,(1,2),(2,0),(3,0),(5,2),(6,2),(7,0)]),
        'ú' => (9, &[(0,5),(0,14),(2,16),(6,16),(9,14),LIFT,(9,5),(9,16),LIFT,(4,2),(6,-1)]),
        'ü' => (9, &[(0,5),(0,14),(2,16),(6,16),(9,14),LIFT,(9,5),(9,16),LIFT,(2,2),(2,1),LIFT,(6,2),(6,1)]),
        'Á' => (13, &[(0,16),(6,0),(7,0),(13,16),LIFT,(3,10),(10,10),LIFT,(6,-3),(8,-6)]),
        'À' => (13, &[(0,16),(6,0),(7,0),(13,16),LIFT,(3,10),(10,10),LIFT,(6,-3),(4,-6)]),
        'Â' => (13, &[(0,16),(6,0),(7,0),(13,16),LIFT,(3,10),(10,10),LIFT,(3,-3),(6,-6),(9,-3)]),
        'Ã' => (13, &[(0,16),(6,0),(7,0),(13,16),LIFT,(3,10),(10,10),LIFT,(3,-3),(4,-5),(5,-5),(7,-3),(8,-3),(9,-5)]),
        'É' => (10, &[(10,0),(0,0),(0,16),(10,16),LIFT,(0,8),(8,8),LIFT,(5,-3),(7,-6)]),
        'Ê' => (10, &[(10,0),(0,0),(0,16),(10,16),LIFT,(0,8),(8,8),LIFT,(2,-3),(5,-6),(8,-3)]),
        'Í' => (0, &[(0,0),(0,16),LIFT,(0,-3),(2,-6)]),
        'Ó' => (12, &[(4,0),(8,0),(11,2),(12,5),(12,11),(11,14),(8,16),(4,16),(1,14),(0,11),(0,5),(1,2),(4,0),LIFT,(6,-3),(8,-6)]),
        'Ô' => (12, &[(4,0),(8,0),(11,2),(12,5),(12,11),(11,14),(8,16),(4,16),(1,14),(0,11),(0,5),(1,2),(4,0),LIFT,(3,-3),(6,-6),(9,-3)]),
        'Õ' => (12, &[(4,0),(8,0),(11,2),(12,5),(12,11),(11,14),(8,16),(4,16),(1,14),(0,11),(0,5),(1,2),(4,0),LIFT,(3,-3),(4,-5),(5,-5),(7,-3),(8,-3),(9,-5)]),
        'Ú' => (12, &[(0,0),(0,11),(1,14),(4,16),(8,16),(11,14),(12,11),(12,0),LIFT,(6,-3),(8,-6)]),
        'Ü' => (12, &[(0,0),(0,11),(1,14),(4,16),(8,16),(11,14),(12,11),(12,0),LIFT,(4,-3),(4,-4),LIFT,(8,-3),(8,-4)]),
        'Ç' => (12, &[(12,2),(9,0),(4,0),(1,2),(0,5),(0,11),(1,14),(4,16),(9,16),(12,14),LIFT,(6,16),(5,18),(7,19),(7,20),(6,21),(4,21)]),
        ' ' => (5, &[]),
        '"' => (6, &[(0,0),(0,4),LIFT,(6,0),(6,4)]),
        '#' => (12, &[(4,0),(2,16),LIFT,(10,0),(8,16),LIFT,(0,5),(12,5),LIFT,(0,11),(12,11)]),
        '$' => (10, &[(10,4),(7,2),(3,2),(0,4),(0,6),(2,7),(8,9),(10,10),(10,12),(7,14),(3,14),(0,12),LIFT,(5,0),(5,16)]),
        '%' => (12, &[(0,16),(12,0),LIFT,(1,0),(4,0),(4,4),(1,4),(1,0),LIFT,(8,12),(11,12),(11,16),(8,16),(8,12)]),
        '&' => (12, &[(12,16),(1,5),(1,2),(3,0),(6,0),(8,2),(8,4),(0,11),(0,14),(2,16),(6,16),(12,9)]),
        '\'' => (0, &[(0,0),(0,4)]),
        '(' => (5, &[(5,0),(2,3),(0,7),(0,11),(2,15),(5,18)]),
        ')' => (5, &[(0,0),(3,3),(5,7),(5,11),(3,15),(0,18)]),
        '*' => (10, &[(0,5),(10,11),LIFT,(0,11),(10,5),LIFT,(5,2),(5,14)]),
        '+' => (10, &[(0,8),(10,8),LIFT,(5,3),(5,13)]),
        ',' => (2, &[(2,14),(2,16),(0,19)]),
        '-' => (9, &[(0,9),(9,9)]),
        '.' => (0, &[(0,15),(0,16)]),
        '/' => (9, &[(0,17),(9,-1)]),
        ':' => (0, &[(0,5),(0,6),LIFT,(0,14),(0,15)]),
        ';' => (2, &[(2,5),(2,6),LIFT,(2,14),(2,16),(0,19)]),
        '<' => (10, &[(10,2),(0,8),(10,14)]),
        '=' => (10, &[(0,6),(10,6),LIFT,(0,11),(10,11)]),
        '>' => (10, &[(0,2),(10,8),(0,14)]),
        '@' => (14, &[(11,16),(5,16),(1,14),(0,10),(0,6),(1,2),(5,0),(10,0),(13,2),(14,6),(14,11),(10,11),(10,5),(6,5),(4,7),(4,10),(6,12),(10,10)]),
        '[' => (6, &[(6,0),(0,0),(0,18),(6,18)]),
        '\\' => (9, &[(0,-1),(9,17)]),
        ']' => (6, &[(0,0),(6,0),(6,18),(0,18)]),
        '^' => (10, &[(0,6),(5,0),(10,6)]),
        '_' => (12, &[(0,18),(12,18)]),
        '`' => (3, &[(0,0),(3,3)]),
        '{' => (7, &[(7,0),(4,1),(3,3),(3,7),(0,9),(3,11),(3,15),(4,17),(7,18)]),
        '|' => (0, &[(0,-1),(0,18)]),
        '}' => (7, &[(0,0),(3,1),(4,3),(4,7),(7,9),(4,11),(4,15),(3,17),(0,18)]),
        '~' => (12, &[(0,9),(2,7),(4,7),(8,10),(10,10),(12,8)]),
        _ => (10, &[(0,3),(2,0),(8,0),(10,3),(10,5),(5,9),(5,11),LIFT,(5,15),(5,16)]),
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::{draw, glyph, hit, messages, result, terminal};

    #[test]
    fn terminal_preserves_stride_and_shows_recent_history() {
        let (w, h, stride) = (800, 600, 817);
        let used = (h - 1) * stride + w;
        let mut frame = std::vec![u32::MAX;stride*h];
        let history = [
            "one", "two", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13",
        ];
        terminal(&mut frame[..used - 1], w, h, stride, &history, "");
        assert!(frame.iter().all(|&c| c == u32::MAX));
        terminal(&mut frame[..used], w, h, stride, &history, "");
        for row in frame.chunks_exact(stride) {
            assert!(row[..w].iter().all(|&c| c <= 0x00ffffff));
            assert!(row[w..].iter().all(|&c| c == u32::MAX));
        }
        let saved = frame.clone();
        terminal(&mut frame, w, h, stride, &history[1..], "");
        assert_eq!(frame, saved);
        terminal(&mut frame, w, h, stride, &history[1..], "ajuda");
        assert_eq!(&frame[..stride * h * 8 / 10], &saved[..stride * h * 8 / 10]);
        assert!(frame != saved);
    }

    #[test]
    fn terminal_handles_long_input_at_minimum_resolution() {
        let mut frame = std::vec![0;320*200];
        let long = "a".repeat(200);
        terminal(&mut frame, 320, 200, 320, &[long.as_str(); 12], &long);
        let saved = frame.clone();
        terminal(
            &mut frame,
            320,
            200,
            320,
            &[long.as_str(); 12],
            &std::format!("{long}b"),
        );
        assert!(frame != saved);
    }

    #[test]
    fn visible_cards_are_the_click_targets() {
        let (w, h, stride) = (1024, 768, 1041);
        let mut frame = std::vec![0;h*stride];
        let lines = super::Cards {
            items: [
                ("a.elf", "4107 bytes"),
                ("a.exe", "1072 bytes"),
                ("a.apk", "721 bytes"),
            ],
            page: 1,
            count: 1,
        };
        let used = (h - 1) * stride + w;
        messages(&mut frame[..used - 1], w, h, stride, lines);
        assert!(frame.iter().all(|&p| p == 0));
        messages(&mut frame[..used], w, h, stride, lines);
        for (i, x) in [272, 512, 752].into_iter().enumerate() {
            assert_eq!(hit(w, h, x, 480), Some(i));
        }
        assert_eq!(hit(w, h, 392, 480), None);
        assert_eq!(hit(w, h, 512, 340), None);
        assert_eq!(hit(w, h, usize::MAX, usize::MAX), None);
        for (y, row) in frame.chunks_exact(stride).enumerate() {
            assert!(row[w..].iter().all(|&p| p == 0));
            if y >= h / 2 {
                for (x, &pixel) in row[..w].iter().enumerate() {
                    assert_eq!(hit(w, h, x, y).is_some(), pixel != 0);
                }
            }
        }
    }

    #[test]
    fn results_fit_the_buffer_and_keep_the_last_character() {
        for (w, h) in [(320, 200), (800, 600), (1024, 768)] {
            let stride = w + 9;
            let mut pixels = std::vec![0;stride*h];
            let text = "W".repeat(47);
            result(&mut pixels, w, h, stride, (3, "a.exe"), &text, None);
            assert!(pixels.iter().all(|&p| p == 0));
            result(
                &mut pixels,
                w,
                h,
                stride,
                (0, "a.exe"),
                &text,
                Some(i32::MIN),
            );
            let first = pixels.clone();
            result(
                &mut pixels,
                w,
                h,
                stride,
                (0, "a.exe"),
                &std::format!("{text}X"),
                Some(i32::MIN),
            );
            assert!(pixels != first);
            result(
                &mut pixels,
                w,
                h,
                stride,
                (2, "a.exe"),
                "Nao suportado",
                None,
            );
            for row in pixels.chunks_exact(stride) {
                assert!(row[w..].iter().all(|&p| p == 0));
            }
        }
    }

    #[test]
    fn acentos_do_painel_compacto() {
        for (accented, plain) in "áàâãéêíóôõúüçÁÀÂÃÉÊÍÓÔÕÚÜÇ"
            .chars()
            .zip("aaaaeeiooouucAAAAEEIOOOUUC".chars())
        {
            assert_ne!(glyph(accented), glyph('?'), "{accented}");
            assert_ne!(glyph(accented), glyph(plain), "{accented}");
            assert_eq!(glyph(accented).0, glyph(plain).0, "{accented}");
        }
    }

    #[test]
    fn draws_printable_ascii_or_question_mark() {
        assert!(glyph(' ').1.is_empty());
        assert_eq!(glyph('☀'), glyph('?'));
        for c in "Espaço muda página · Laboratório · Vídeo ×".chars() {
            assert_ne!(glyph(c), glyph('?'), "{c}");
        }
        for c in '!'..='~' {
            if c != '?' {
                assert_ne!(glyph(c), glyph('?'), "{c}");
            }
        }
    }

    #[test]
    fn leaves_padding_untouched() {
        let (w, h, pitch) = (640, 480, 651);
        let mut pixels = std::vec![u32::MAX;pitch*h];
        let used = (h - 1) * pitch + w;
        draw(&mut pixels[..used], w, h, pitch, true);
        for row in pixels.chunks_exact(pitch) {
            assert!(row[..w].iter().all(|&p| p > 0 && p <= 0x00ffffff));
            assert!(row[w..].iter().all(|&p| p == u32::MAX));
        }
    }

    #[test]
    fn rejects_invalid_geometry_before_writing() {
        let mut pixels = std::vec![0;640*480-1];
        for pitch in [0, 639, 640, usize::MAX] {
            draw(&mut pixels, 640, 480, pitch, false);
        }
        draw(&mut pixels, 0, 480, 0, false);
        draw(&mut pixels, 320, 0, 320, false);
        assert!(pixels.iter().all(|&p| p == 0));
    }
}
