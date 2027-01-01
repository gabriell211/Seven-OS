//! Terminal próprio. O histórico, os arquivos e as variáveis pertencem à sessão.
#![forbid(unsafe_code)]
use crate::{apps::Board, display, fs::RamFs, memory, text, values::Values};
use core::fmt::{self, Write};
use text::{COLS, MAX_BYTES, ROWS};
const HELP: &[&str] = &[
    "Seven Genesis / Comandos",
    "uname free lspci apps run history clear exit",
    "pwd cd ls mkdir rmdir touch cat cp mv rm",
    "set-content add-content test-path source",
    "set-variable get-variable remove-variable",
    "echo printf expr seq basename dirname",
    "Filtros para usar depois de |",
    "sort uniq head tail grep cut tr rev",
    "measure-object join-string group-object",
    "Exemplos: run apk   ou   seq 1 3 | rev",
    "Arquivos em RAM. Esc volta ao início.",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    bytes: [u8; MAX_BYTES],
    n: usize,
}
impl Default for Line {
    fn default() -> Self {
        Self {
            bytes: [0; MAX_BYTES],
            n: 0,
        }
    }
}
impl From<&str> for Line {
    fn from(s: &str) -> Self {
        Self::format(format_args!("{s}"))
    }
}
impl Line {
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.n]).unwrap_or("")
    }
    fn pop(&mut self) {
        if let Some((start, _)) = self.text().char_indices().next_back() {
            self.bytes[start..self.n].fill(0);
            self.n = start;
        }
    }
    pub fn format(args: fmt::Arguments<'_>) -> Self {
        let mut line = Self::default();
        if line.write_fmt(args).is_err() {
            line.n = 0;
            let _ = line.write_str("Texto muito longo");
        }
        line
    }
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if s.len() > MAX_BYTES - self.n
            || !text::printable(s)
            || self.text().chars().count() + s.chars().count() > COLS
        {
            return Err(fmt::Error);
        }
        self.bytes[self.n..self.n + s.len()].copy_from_slice(s.as_bytes());
        self.n += s.len();
        Ok(())
    }
}
#[derive(Default)]
struct Rows {
    lines: [Line; ROWS],
    n: usize,
}
impl Rows {
    fn push(&mut self, line: Line) {
        if self.n == ROWS {
            self.lines.rotate_left(1);
            self.n -= 1;
        }
        self.lines[self.n] = line;
        self.n += 1;
    }
    fn strings(&self) -> impl Iterator<Item = &str> {
        self.lines[..self.n].iter().map(Line::text)
    }
    fn joined<'a>(&self, buf: &'a mut [u8; (MAX_BYTES + 1) * ROWS]) -> &'a str {
        let mut i = 0;
        for line in self.strings() {
            buf[i..i + line.len()].copy_from_slice(line.as_bytes());
            i += line.len();
            buf[i] = b'\n';
            i += 1;
        }
        core::str::from_utf8(&buf[..i]).unwrap_or("")
    }
}

#[derive(Default)]
pub struct Shell {
    visible: bool,
    overflow: bool,
    input: Line,
    scroll: Rows,
    history: Rows,
    pub(crate) fs: RamFs,
    vars: Values,
}

pub struct System<'a> {
    pub board: &'a Board<'a>,
    pub firmware: &'a str,
    pub pool: u64,
    pub virtio: bool,
    pub edu: bool,
}

fn split(s: &str) -> (Line, &str) {
    let (name, args) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
    let mut command = Line::from(name);
    command.bytes.make_ascii_lowercase();
    (command, args.trim())
}

impl Shell {
    pub fn storage_error(&mut self) {
        self.emit("Falha no disco. Alteração desfeita.");
    }
    pub fn read_local(&self, path: &str) -> Option<&str> {
        self.fs.read_local(path)
    }
    pub fn trash_count(&self) -> usize {
        self.fs.trash_count()
    }
    pub fn trash_item(&self, index: usize) -> Option<(&str, &str)> {
        self.fs.trash_item(index)
    }
    pub fn restore_file(&mut self, index: usize) -> Result<(), &'static str> {
        self.fs.restore_file(index)
    }
    pub fn purge_file(&mut self, index: usize) -> Result<(), &'static str> {
        self.fs.purge_file(index)
    }
    pub fn contents(&self) -> (impl DoubleEndedIterator<Item = &str>, &str) {
        (
            self.scroll.lines[..self.scroll.n].iter().map(Line::text),
            self.input.text(),
        )
    }
    pub fn visible(&self) -> bool {
        self.visible
    }
    pub fn render(&self, screen: &mut [u32], w: usize, h: usize, pitch: usize, sys: &System) {
        if self.visible {
            let lines: [&str; ROWS] = core::array::from_fn(|i| self.scroll.lines[i].text());
            display::terminal(
                screen,
                w,
                h,
                pitch,
                &lines[..self.scroll.n],
                self.input.text(),
            );
        } else {
            display::draw(screen, w, h, pitch, sys.virtio);
            display::messages(screen, w, h, pitch, sys.board.lines());
        }
    }

    fn emit(&mut self, s: &str) {
        crate::log!("{s}");
        self.scroll.push(Line::from(s));
    }

    pub fn key(&mut self, byte: u8, sys: &System) -> bool {
        if !self.visible {
            if !matches!(byte, b'\n' | b'\r') {
                return false;
            }
            self.visible = true;
            if self.scroll.n == 0 {
                self.emit("Terminal Genesis / Arquivos em RAM");
                self.emit("Digite help para ver os comandos.");
            }
            crate::log!("TERMINAL_READY");
            return true;
        }
        match byte {
            b'\n' | b'\r' => {
                let line = core::mem::take(&mut self.input);
                if core::mem::take(&mut self.overflow) {
                    self.emit("Limite de 48 caracteres. Comando cancelado.");
                } else if line.n != 0 {
                    let cmd = line.text();
                    crate::log!("seven > {cmd}");
                    self.scroll
                        .push(Line::format(format_args!("seven > {:.40}", cmd)));
                    self.dispatch(cmd, sys);
                    self.history.push(line);
                }
                crate::log!("TERMINAL_DONE");
            }
            27 => {
                self.visible = false;
                self.input = Line::default();
                self.overflow = false;
            }
            8 | 127 => self.input.pop(),
            // O controlador PS/2 entrega um caractere Latin-1 por tecla.
            32..=126 | 160..=255 => {
                if self.input.write_char(char::from(byte)).is_err() {
                    self.overflow = true;
                }
            }
            _ => return false,
        }
        true
    }

    fn dispatch(&mut self, line: &str, sys: &System) {
        let (command, args) = split(line);
        match command.text() {
            "clear" if args.is_empty() => self.scroll.n = 0,
            "exit" if args.is_empty() => self.visible = false,
            "source" => {
                let mut data = [0; 120];
                let script = match self.fs.script(args, &mut data) {
                    Ok(s) => s,
                    Err(e) => {
                        self.emit(e);
                        return;
                    }
                };
                if script.lines().count() > 12
                    || script
                        .lines()
                        .any(|s| !text::printable(s) || split(s).0.text() == "source")
                {
                    self.emit("Roteiro muito longo ou recursivo");
                    return;
                }
                for s in script
                    .lines()
                    .filter(|s| !s.trim().is_empty() && !s.trim().starts_with('#'))
                {
                    self.pipeline(s, sys);
                }
            }
            _ => self.pipeline(line, sys),
        }
    }

    fn pipeline(&mut self, line: &str, sys: &System) {
        let mut rows = Rows::default();
        if line.split('|').any(|s| s.trim().is_empty()) || line.split('|').count() > 6 {
            self.emit("Use de 1 a 6 etapas por linha");
            return;
        }
        let mut buf = [0; (MAX_BYTES + 1) * ROWS];
        for (i, stage) in line.split('|').enumerate() {
            let (name, args) = split(stage);
            let command = name.text();
            let Some(args) = self.vars.expand(args) else {
                self.emit("Variável ausente ou texto muito longo");
                return;
            };
            let args = args.text();
            let mut next = Rows::default();
            let mut full = false;
            let mut out = |line: &str| {
                if next.n == ROWS {
                    full = true;
                }
                next.push(Line::from(line))
            };
            if i == 0 {
                self.command(command, args, sys, &mut out);
            } else if !text::filter(command, args, rows.joined(&mut buf), &mut out) {
                self.emit("Filtro desconhecido. Digite help.");
                return;
            }
            if full {
                self.emit("Saída excedeu 12 linhas. Use uma pasta menor.");
                return;
            }
            rows = next;
        }
        for line in rows.strings() {
            self.emit(line)
        }
    }

    fn command(&mut self, cmd: &str, args: &str, sys: &System, out: &mut dyn FnMut(&str)) {
        if self.fs.run(cmd, args, out) || self.vars.run(cmd, args, &mut *out) {
            return;
        }
        match cmd {
            "help" => HELP.iter().for_each(|s| out(s)),
            "uname" => out(Line::format(format_args!(
                "Seven Genesis {} / x86_64 / {}",
                env!("CARGO_PKG_VERSION"),
                sys.firmware
            ))
            .text()),
            "free" => out(Line::format(format_args!(
                "Reserva {} KiB / livres {} KiB",
                sys.pool,
                memory::available_kib()
            ))
            .text()),
            #[cfg(not(test))]
            "lspci" if args.eq_ignore_ascii_case("windows") => {
                use crate::win_driver::Kind;
                for kind in [Kind::Edu, Kind::Video] {
                    let status = match sys.board.driver(kind) {
                        Ok(0) => "detectado",
                        Ok(0xc000000e) => "ausente",
                        Ok(_) => "falha no diagnóstico",
                        Err(err) => err,
                    };
                    out(Line::format(format_args!("{}.sys / {status}", kind.name())).text());
                }
            }
            "lspci" => {
                if sys.virtio {
                    out("1af4:1050 VirtIO GPU")
                }
                if sys.edu {
                    out("1234:11e8 QEMU EDU")
                }
                if !sys.virtio && !sys.edu {
                    out("Nenhum driver PCI ativo")
                }
            }
            "apps" => {
                for (name, n) in sys.board.catalog() {
                    if n > 0 {
                        out(Line::format(format_args!("{name} / {n} bytes")).text())
                    }
                }
            }
            "run" => match sys.board.rerun(args) {
                Ok((code, msg)) => {
                    out(msg.text());
                    out(Line::format(format_args!("Retorno {code}")).text())
                }
                Err(e) => out(e),
            },
            "history" => self.history.strings().for_each(out),
            "echo" => out(args),
            "printf" => args.split("\\n").for_each(out),
            "basename" | "dirname" if !args.is_empty() => {
                let path = args.trim_end_matches('/');
                let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
                let component = if cmd == "basename" { name } else { parent };
                out(if component.is_empty() { "/" } else { component })
            }
            _ => out("Comando inválido. Digite help."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_system<'a>(board: &'a Board<'a>) -> System<'a> {
        System {
            board,
            firmware: "BIOS",
            pool: 123,
            virtio: true,
            edu: false,
        }
    }
    #[test]
    fn entrada_latin1_gravacao_utf8_e_retrocesso() {
        let board = Board::default();
        let sys = test_system(&board);
        let mut sh = Shell::default();
        for c in "\nset-content avó açã\x08ão\ncat avó\n".chars() {
            assert!(sh.key(c as u8, &sys));
        }
        assert_eq!(sh.read_local("/avó"), Some("ação"));
        assert_eq!(sh.scroll.strings().last(), Some("ação"));
        sh.dispatch("cat avó | cut 2 3 | rev", &sys);
        assert_eq!(sh.scroll.strings().last(), Some("ãç"));
        sh.dispatch("set-variable título avó", &sys);
        sh.dispatch("echo $título | tr ó ô", &sys);
        assert_eq!(sh.scroll.strings().last(), Some("avô"));
        for c in "echo cafê\x7fé\n".chars() {
            assert!(sh.key(c as u8, &sys));
        }
        assert_eq!(sh.scroll.strings().last(), Some("café"));
    }

    #[test]
    fn quarenta_e_oito_colunas_com_acentos_e_doze_linhas() {
        let full = "õ".repeat(COLS);
        let mut line = Line::from(full.as_str());
        assert_eq!(line.text(), full);
        assert!(line.write_char('ç').is_err());
        line.pop();
        line.write_char('á').unwrap();
        assert_eq!(line.text().chars().count(), COLS);
        let mut rows = Rows::default();
        for _ in 0..ROWS {
            rows.push(line);
        }
        let mut buf = [0; (MAX_BYTES + 1) * ROWS];
        let joined = rows.joined(&mut buf);
        assert_eq!(joined.len(), (COLS * 2 + 1) * ROWS);
        assert!(joined.lines().all(|s| s.ends_with('á')));
    }

    #[test]
    fn lixeira_e_leitura_pertencem_a_sessao() {
        let board = Board::default();
        let sys = test_system(&board);
        let mut sh = Shell::default();
        for cmd in [
            "mkdir pasta",
            "cd pasta",
            "Set-Content teste inicio",
            "Add-Content teste fim",
        ] {
            sh.dispatch(cmd, &sys);
        }
        assert_eq!(sh.read_local("/pasta/teste"), Some("inicio\nfim"));
        assert_eq!(sh.read_local("teste"), Some("inicio\nfim"));
        assert_eq!(sh.read_local("/pasta"), None);
        sh.dispatch("rm teste", &sys);
        sh.dispatch("cd /", &sys);
        assert_eq!(sh.read_local("/pasta/teste"), None);
        assert_eq!(sh.trash_count(), 1);
        assert_eq!(sh.trash_item(0), Some(("teste", "inicio\nfim")));
        assert_eq!(Shell::default().trash_count(), 0);
        sh.restore_file(0).unwrap();
        assert_eq!(sh.read_local("/pasta/teste"), Some("inicio\nfim"));
        sh.dispatch("rm pasta/teste", &sys);
        sh.purge_file(0).unwrap();
        assert_eq!(sh.trash_count(), 0);
        assert_eq!(sh.read_local("/pasta/teste"), None);
    }
    #[test]
    fn shell_end_to_end() {
        let board = Board::default();
        let sys = test_system(&board);
        let mut sh = Shell::default();
        for (cmd, expected) in [
            ("echo abc | rev", "cba"),
            ("seq 1 3 | join-string +", "1+2+3"),
            ("printf z\\na\\na | sort | uniq | head 1", "a"),
            ("set-variable x 7", "a"),
            ("expr $x * 6", "42"),
            ("Set-Content teste echo inicio", "42"),
            ("Add-Content teste expr 3 + 2", "42"),
            ("source teste", "5"),
            ("dirname /provas/saida.exe", "/provas"),
            ("echo a | invalido", "Filtro desconhecido. Digite help."),
        ] {
            sh.dispatch(cmd, &sys);
            assert_eq!(sh.scroll.strings().last(), Some(expected));
        }
    }
    #[test]
    fn nao_executa_linhas_truncadas() {
        let board = Board::default();
        let sys = test_system(&board);
        let mut sh = Shell::default();
        for b in b"\necho oi\x08a\n" {
            sh.key(*b, &sys);
        }
        assert_eq!(sh.scroll.strings().last(), Some("oa"));
        for b in b"rm teste"
            .iter()
            .chain([b' '; 48].iter())
            .chain(b"\n".iter())
        {
            sh.key(*b, &sys);
        }
        assert!(sh.scroll.strings().last().unwrap().contains("cancelado"));
        sh.dispatch("set-content r source r", &sys);
        sh.dispatch("source r", &sys);
        assert!(sh.scroll.strings().last().unwrap().contains("recursivo"));
    }
}
