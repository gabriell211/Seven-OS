//! Navegação de Arquivos. O caminho nunca altera a pasta atual do Terminal.
#![forbid(unsafe_code)]
use super::*;
use alloc::{format, string::String};
pub(super) const PLACES: [&str; 8] = [
    "",
    "/",
    "/Mesa",
    "/Documentos",
    "/Downloads",
    "/Imagens",
    "/Música",
    "/Filmes",
];
pub(super) const LABELS: [&str; 8] = [
    "Aplicativos",
    "Início",
    "Mesa",
    "Documentos",
    "Downloads",
    "Imagens",
    "Música",
    "Filmes",
];

#[derive(Default)]
pub(super) struct View {
    // O catálogo da base e a árvore pessoal são espaços distintos.
    pub path: String,
    pub grid: bool,
    pub page: usize,
    pub selected: Option<usize>,
    pub edit: Option<Text<16>>,
    pub notice: &'static str,
    pub preview: Option<String>,
}
impl View {
    pub fn visit(&mut self, path: &str) {
        *self = Self {
            path: String::from(path),
            grid: self.grid,
            ..Default::default()
        };
        crate::log!(
            "ARQUIVOS local={}",
            if path.is_empty() {
                "apps"
            } else if path == "/" {
                "inicio"
            } else {
                "pasta"
            }
        );
    }
    pub fn per_page(&self) -> usize {
        if self.grid {
            8
        } else {
            4
        }
    }
    pub fn start(&self, total: usize) -> usize {
        if self.page * self.per_page() < total {
            self.page * self.per_page()
        } else {
            0
        }
    }
    pub fn parent(&mut self) {
        if self.preview.take().is_some() {
            return;
        }
        if let Some((prefix, _)) = self.path.rsplit_once('/') {
            let len = prefix.len().max(1);
            self.path.truncate(len);
            self.page = 0;
            self.selected = None;
            self.notice = "";
        }
    }
}
pub(super) fn trash(r: Rect) -> Rect {
    rect(r.x + 10, r.bottom() - 43, 148, 32)
}
pub(super) fn toolbar(r: Rect, p: (i32, i32)) -> bool {
    [create_area(r), mode(r), up(r)].iter().any(|b| b.hit(p))
}
pub(super) fn sidebar(r: Rect, i: usize) -> Rect {
    let step = ((r.h - 123) / 8).min(37);
    rect(r.x + 10, r.y + 73 + step * i as i32, 148, step - 2)
}
pub(super) fn mode(r: Rect) -> Rect {
    rect(r.right() - 203, r.y + 9, 78, 32)
}
pub(super) fn create_area(r: Rect) -> Rect {
    if r.w < 700 {
        rect(r.right() - 245, r.y + 9, 34, 32)
    } else {
        new_button(r)
    }
}
pub(super) fn new_button(r: Rect) -> Rect {
    rect(r.right() - 320, r.y + 9, 110, 32)
}
pub(super) fn up(r: Rect) -> Rect {
    rect(r.x + 177, r.y + 9, 30, 32)
}
pub(super) fn confirm(r: Rect) -> Rect {
    rect(r.right() - 121, r.y + 176, 100, 34)
}
pub(super) fn cancel(r: Rect) -> Rect {
    rect(r.right() - 230, r.y + 176, 98, 34)
}
pub(super) fn cell(r: Rect, i: usize, grid: bool) -> Rect {
    if grid {
        let width = (r.w - 196) / 4;
        let height = (r.h - 128).min(380) / 2;
        rect(
            r.x + 182 + (i % 4) as i32 * width,
            r.y + 66 + (i / 4) as i32 * height,
            width - 6,
            height - 6,
        )
    } else {
        let height = ((r.h - 158) / 4).min(60);
        rect(
            r.x + 182,
            r.y + 96 + i as i32 * height,
            r.w - 200,
            height - 3,
        )
    }
}
impl Desktop {
    pub(super) fn prepare_home(&mut self) {
        let fs = &mut self.shell.fs;
        if fs.prepared {
            return;
        }
        if let Some(home) = self.user.home() {
            *fs = home;
            return;
        }
        if self.user.pin.is_none() {
            return;
        }
        for name in &LABELS[2..] {
            let _ = fs.add_folder(name);
        }
        fs.prepared = true;
    }
    fn folder_open(&mut self, i: usize) {
        let v = &mut self.tools.files;
        let Some((name, folder)) = self.shell.fs.entries(&v.path).nth(i) else {
            return;
        };
        let path = format!("{}/{}", v.path.trim_end_matches('/'), name);
        if folder {
            v.visit(&path)
        } else {
            v.preview = Some(path);
        }
    }
    fn folder_save(&mut self) {
        let v = &mut self.tools.files;
        let Some(input) = &v.edit else { return };
        let fs = &mut self.shell.fs;
        match fs.mkdir_in(&v.path, input.string()) {
            Ok(()) => {
                let index = fs
                    .entries(&v.path)
                    .position(|(name, _)| name == input.string())
                    .unwrap_or(0);
                v.page = index / v.per_page();
                v.selected = Some(index);
                v.edit = None;
                v.notice = "";
                crate::log!("ARQUIVOS pasta criada");
            }
            Err(msg) => v.notice = msg,
        }
    }
    pub(super) fn folder_key(&mut self, key: u8, sys: &System) -> bool {
        let v = &mut self.tools.files;
        if let Some(input) = &mut v.edit {
            match key {
                27 => {
                    v.edit = None;
                    v.notice = "";
                }
                10 | 13 => self.folder_save(),
                _ => {
                    v.notice = "";
                    input.push(key);
                }
            }
            return true;
        }
        if v.preview.is_some() {
            if matches!(key, 27 | 8 | 127) {
                v.parent();
            }
            return true;
        }
        match key {
            b'h' => v.visit("/"),
            b'a' => v.visit(""),
            b'v' => {
                v.grid = !v.grid;
                v.page = 0;
                v.selected = None;
                crate::log!("ARQUIVOS grade={}", v.grid);
            }
            b' ' if v.path.is_empty() => return sys.board.next(),
            b'1'..=b'3' if v.path.is_empty() => self.file((key - b'1') as usize, sys),
            _ if v.path.is_empty() => return false,
            8 | 127 => v.parent(),
            b'n' if self.shell.fs.folder_exists(&v.path) => {
                v.edit = Some(Text::default());
                v.notice = "";
            }
            b' ' => {
                let total = self.shell.fs.entries(&v.path).count();
                v.page = if v.start(total) + v.per_page() < total {
                    v.start(total) / v.per_page() + 1
                } else {
                    0
                };
                v.selected = None;
            }
            10 | 13 => {
                if let Some(i) = v.selected {
                    self.folder_open(i)
                }
            }
            _ => return false,
        }
        true
    }
    pub(super) fn folder_press(&mut self, r: Rect, p: (i32, i32), sys: &System) {
        let previous = self.click.previous.take();
        let v = &mut self.tools.files;
        if v.edit.is_some() {
            if confirm(r).hit(p) {
                self.folder_save()
            } else if cancel(r).hit(p) {
                v.edit = None;
                v.notice = "";
            }
            return;
        }
        for (i, path) in PLACES.iter().enumerate() {
            if sidebar(r, i).hit(p) && (i == 0 || self.shell.fs.folder_exists(path)) {
                v.visit(path);
                self.click.previous = None;
                return;
            }
        }
        if trash(r).hit(p) {
            self.open(Lixeira, sys);
            return;
        }
        if up(r).hit(p) {
            v.parent();
            return;
        }
        if v.preview.is_some() {
            return;
        }
        if mode(r).hit(p) {
            if (p.0 < mode(r).cx()) != v.grid {
                self.folder_key(b'v', sys);
            }
            return;
        }
        if create_area(r).hit(p) {
            self.folder_key(b'n', sys);
            return;
        }
        if ws::page_button(r).hit(p) {
            self.folder_key(b' ', sys);
            return;
        }
        if v.path.is_empty() {
            for i in 0..3 {
                if (if v.grid {
                    cell(r, i, true)
                } else {
                    ws::file_row(r, i)
                })
                .hit(p)
                {
                    self.click.previous = previous;
                    self.pick(i, 3, sys);
                    return;
                }
            }
        } else {
            let total = self.shell.fs.entries(&v.path).count();
            let start = v.start(total);
            for i in 0..v.per_page().min(total - start) {
                if cell(r, i, v.grid).hit(p) {
                    let id = start + i;
                    v.selected = Some(id);
                    self.click.previous = previous;
                    if self.click.press(
                        100 + id,
                        p.0 as usize,
                        p.1 as usize,
                        ticks(),
                        self.interval,
                    ) {
                        self.folder_open(id)
                    }
                    return;
                }
            }
            v.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abrir_criar_e_voltar_sem_mudar_o_terminal() {
        let mut fs = crate::fs::RamFs::new();
        let mut view = View::default();
        for label in &LABELS[2..] {
            fs.add_folder(label).unwrap();
        }
        assert_eq!(fs.root_folders().count(), 6);
        assert!(fs.run("cd", "/Música", &mut |_| {}));
        view.visit("/Documentos");
        fs.mkdir_in(&view.path, "Ações").unwrap();
        for name in ["Ações", "..", ".", "", "/Fotos", "a/b", "a b"] {
            assert!(fs.mkdir_in(&view.path, name).is_err());
        }
        assert_eq!(
            fs.entries(&view.path).collect::<alloc::vec::Vec<_>>(),
            [("Ações", true)]
        );
        view.visit("/Documentos/Ações");
        view.parent();
        assert_eq!(view.path, "/Documentos");
        view.parent();
        view.parent();
        assert_eq!(view.path, "/");
        let mut cwd = String::new();
        fs.run("pwd", "", &mut |s| cwd.push_str(s));
        assert_eq!(cwd, "/Música");
        assert!(fs.entries("/inexistente").next().is_none());
    }
    #[test]
    fn lista_e_grade_cabem_na_janela_minima() {
        let r = rect(4, 39, 616, 338);
        for i in 0..8 {
            assert!(sidebar(r, i).bottom() < r.bottom());
        }
        for grid in [true, false] {
            let v = View {
                grid,
                ..Default::default()
            };
            for i in 0..v.per_page() {
                let b = cell(r, i, grid);
                assert!(b.x > sidebar(r, 0).right() && b.right() < r.right());
                assert!(b.y > mode(r).bottom() && b.bottom() < ws::page_button(r).y);
            }
        }
    }
}
