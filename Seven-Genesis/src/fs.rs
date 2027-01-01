//! Árvore de Arquivos e Terminal da sessão, serializável em Seven Dados. A raiz ocupa o índice zero.
//! Cada nó ativo tem um único pai, sem referências para fora da tabela.
#![forbid(unsafe_code)]

#[path = "home_tree.rs"]
mod home_tree;

const NODES: usize = 16;
const NAME: usize = 16;
const SIZE: usize = 120;
const FREE: u8 = u8::MAX; // parent
const TRASHED: u8 = FREE - 1;
const TRASH_CAP: usize = 8;
const PATH_SIZE: usize = (NODES - 1) * (NAME + 1);
const TRASH_FULL: &str = "Lixeira cheia. Restaure ou apague um item.";
const DIR: u8 = u8::MAX; // len
const EXISTS: &str = "Destino já existe.";
const NO_FILE: &str = "Caminho não encontrado.";
const NO_DIR: &str = "Esse caminho não é uma pasta.";
const BAD_NAME: &str = "Nome inválido. Até 16 bytes: letras, 0-9 e ._-+";
const TOO_LONG: &str = "Limite de 120 bytes por arquivo.";
type Result<T> = core::result::Result<T, &'static str>;

#[derive(Clone, Copy)]
struct Node {
    parent: u8,
    name: [u8; NAME],
    data: [u8; SIZE],
    len: u8,
}

impl Node {
    const EMPTY: Self = Self {
        parent: FREE,
        name: [0; NAME],
        data: [0; SIZE],
        len: 0,
    };
    fn name(&self) -> &str {
        utf8(&self.name).trim_end_matches('\0')
    }
    fn is_dir(&self) -> bool {
        self.len == DIR
    }
    fn place(&mut self, parent: usize, name: &str) {
        self.parent = parent as u8;
        self.name.fill(0);
        self.name[..name.len()].copy_from_slice(name.as_bytes());
    }
}

// Cada arquivo removido fica no próprio nó. A pasta original é guardada
// por caminho absoluto para não restaurar em um índice de pasta reutilizado.
#[derive(Default, Clone, Copy)]
struct Removed {
    node: u8,
    path_len: u8,
}

#[derive(Clone)]
pub struct RamFs {
    pub(crate) prepared: bool,
    nodes: [Node; NODES],
    cwd: usize,
    removed: [Removed; TRASH_CAP],
    count: usize,
    origins: [u8; PATH_SIZE],
}

impl Default for RamFs {
    fn default() -> Self {
        Self::new()
    }
}

fn utf8(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).expect("UTF-8 interno")
}

fn lines(print: &mut dyn FnMut(&str), value: &str) {
    for mut line in value.split('\n') {
        while let Some((end, _)) = line.char_indices().nth(48) {
            print(&line[..end]);
            line = &line[end..];
        }
        print(line);
    }
}

impl RamFs {
    pub fn new() -> Self {
        let mut nodes = [Node::EMPTY; NODES];
        nodes[0].parent = 0;
        nodes[0].len = DIR;
        Self {
            prepared: false,
            nodes,
            cwd: 0,
            removed: [Removed::default(); TRASH_CAP],
            count: 0,
            origins: [0; PATH_SIZE],
        }
    }

    fn child(&self, parent: usize, name: &str) -> Option<usize> {
        (1..NODES)
            .find(|&i| self.nodes[i].parent as usize == parent && self.nodes[i].name() == name)
    }

    fn dir(&self, index: usize) -> Result<usize> {
        if self.nodes[index].is_dir() {
            Ok(index)
        } else {
            Err(NO_DIR)
        }
    }

    fn file(&self, index: usize) -> Result<usize> {
        if self.nodes[index].is_dir() {
            Err("Esperava um arquivo.")
        } else {
            Ok(index)
        }
    }

    fn lookup(&self, path: &str) -> Result<usize> {
        let mut here = if path.starts_with('/') { 0 } else { self.cwd };
        for part in path.split('/') {
            self.dir(here)?;
            here = match part {
                "" | "." => here,
                ".." => self.nodes[here].parent as usize,
                _ => self.child(here, part).ok_or(NO_FILE)?,
            }
        }
        Ok(here)
    }

    fn target<'a>(&self, path: &'a str) -> Result<(usize, &'a str)> {
        let (parent, name) = match path.rsplit_once('/') {
            Some(("", name)) => (0, name),
            Some((p, name)) => (self.dir(self.lookup(p)?)?, name),
            None => (self.cwd, path),
        };
        if matches!(name, "" | "." | "..")
            || name.len() > NAME
            || !name.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ')
                    || "._-+".contains(c)
            })
        {
            return Err(BAD_NAME);
        }
        Ok((parent, name))
    }

    pub fn folder_exists(&self, path: &str) -> bool {
        path.starts_with('/') && self.lookup(path).and_then(|i| self.dir(i)).is_ok()
    }
    pub fn entries(&self, path: &str) -> impl Iterator<Item = (&str, bool)> {
        let parent = self.lookup(path).ok();
        self.nodes[1..]
            .iter()
            .filter(move |n| Some(n.parent as usize) == parent)
            .map(|n| (n.name(), n.is_dir()))
    }
    pub fn mkdir_in(&mut self, parent: &str, name: &str) -> Result<()> {
        if !self.folder_exists(parent) {
            return Err(NO_DIR);
        }
        if name.is_empty() || name.contains('/') || name.len() > NAME {
            return Err(BAD_NAME);
        }
        let path = alloc::format!("{}/{}", parent.trim_end_matches('/'), name);
        self.create(&path, true).map(|_| ())
    }
    pub fn root_folders(&self) -> impl Iterator<Item = &str> {
        self.nodes[1..]
            .iter()
            .filter(|n| n.parent == 0 && n.is_dir())
            .map(Node::name)
    }
    pub fn add_folder(&mut self, name: &str) -> Result<()> {
        self.mkdir_in("/", name)
    }
    fn free(&self) -> Result<usize> {
        self.nodes
            .iter()
            .position(|n| n.parent == FREE)
            .ok_or("Limite de 15 arquivos e pastas.")
    }

    fn create(&mut self, path: &str, dir: bool) -> Result<usize> {
        let (parent, name) = self.target(if dir {
            path.trim_end_matches('/')
        } else {
            path
        })?;
        if let Some(i) = self.child(parent, name) {
            return if dir { Err(EXISTS) } else { self.file(i) };
        }
        let index = self.free()?;
        self.nodes[index].place(parent, name);
        self.nodes[index].len = if dir { DIR } else { 0 };
        Ok(index)
    }

    fn write(&mut self, path: &str, text: &str, append: bool) -> Result<()> {
        if text.len() > SIZE {
            return Err(TOO_LONG);
        }
        if !text.chars().all(|c| matches!(c,' '..='~' | '\u{a0}'..='ÿ')) {
            return Err("Use texto sem caracteres de controle.");
        }
        let i = self.create(path, false)?;
        let n = &mut self.nodes[i];
        let before = if append { n.len as usize } else { 0 };
        let start = before + usize::from(before > 0);
        let end = start + text.len();
        if end > SIZE {
            return Err(TOO_LONG);
        }
        if before > 0 {
            n.data[before] = b'\n';
        }
        n.data[start..end].copy_from_slice(text.as_bytes());
        n.len = end as u8;
        Ok(())
    }

    fn copy_or_move(&mut self, src: &str, dst: &str, moving: bool) -> Result<()> {
        let i = self.lookup(src)?;
        if moving {
            self.target(src.trim_end_matches('/'))?; // nunca mover raiz, "." ou ".."
        } else {
            self.file(i)?;
        }
        let (parent, name) = match self.lookup(dst) {
            Ok(d) if self.nodes[d].is_dir() => (d, self.nodes[i].name()),
            Ok(_) => return Err(EXISTS),
            Err(_) => self.target(dst)?,
        };
        if self.child(parent, name).is_some() {
            return Err(EXISTS);
        }
        let mut ancestor = parent;
        while ancestor != 0 {
            if ancestor == i {
                return Err("Uma pasta não pode conter a si mesma.");
            }
            ancestor = self.nodes[ancestor].parent as usize;
        }
        let mut node = self.nodes[i];
        node.place(parent, name);
        let slot = if moving { i } else { self.free()? };
        self.nodes[slot] = node;
        Ok(())
    }

    fn path<'a>(&self, mut i: usize, buf: &'a mut [u8; PATH_SIZE]) -> &'a str {
        if i == 0 {
            return "/";
        }
        // Cada pai é distinto e a raiz não contribui com nome.
        let mut end = buf.len();
        while i != 0 {
            let name = self.nodes[i].name().as_bytes();
            buf[end - name.len()..end].copy_from_slice(name);
            end -= name.len() + 1;
            buf[end] = b'/';
            i = self.nodes[i].parent as usize;
        }
        utf8(&buf[end..])
    }

    fn origin_offset(&self, index: usize) -> usize {
        self.removed[..index]
            .iter()
            .map(|item| usize::from(item.path_len))
            .sum()
    }

    fn remove_file(&mut self, i: usize) -> Result<()> {
        let mut buf = [0; PATH_SIZE];
        let path = self
            .path(self.nodes[i].parent as usize, &mut buf)
            .as_bytes();
        let used = self.origin_offset(self.count);
        if self.count == TRASH_CAP || path.len() > self.origins.len() - used {
            return Err(TRASH_FULL);
        }
        self.origins.copy_within(..used, path.len());
        self.origins[..path.len()].copy_from_slice(path);
        self.removed.copy_within(..self.count, 1);
        self.removed[0] = Removed {
            node: i as u8,
            path_len: path.len() as u8,
        };
        self.nodes[i].parent = TRASHED;
        self.count += 1;
        Ok(())
    }

    pub fn trash_count(&self) -> usize {
        self.count
    }

    fn removed(&self, index: usize) -> Result<Removed> {
        self.removed[..self.count]
            .get(index)
            .copied()
            .ok_or("Item ausente da Lixeira.")
    }

    pub fn trash_item(&self, index: usize) -> Option<(&str, &str)> {
        let n = &self.nodes[self.removed(index).ok()?.node as usize];
        Some((n.name(), utf8(&n.data[..n.len as usize])))
    }

    fn forget(&mut self, index: usize) {
        let start = self.origin_offset(index);
        let len = self.removed[index].path_len as usize;
        let used = self.origin_offset(self.count);
        self.origins.copy_within(start + len..used, start);
        self.origins[used - len..used].fill(0);
        self.removed.copy_within(index + 1..self.count, index);
        self.count -= 1;
        self.removed[self.count] = Removed::default();
    }

    pub fn restore_file(&mut self, index: usize) -> Result<()> {
        let item = self.removed(index)?;
        let start = self.origin_offset(index);
        let path = utf8(&self.origins[start..start + item.path_len as usize]);
        let parent = self
            .lookup(path)
            .and_then(|i| self.dir(i))
            .map_err(|_| "A pasta original não existe.")?;
        let i = item.node as usize;
        if self.child(parent, self.nodes[i].name()).is_some() {
            return Err("Já existe um item com esse nome.");
        }
        self.nodes[i].parent = parent as u8;
        self.forget(index);
        Ok(())
    }

    pub fn purge_file(&mut self, index: usize) -> Result<()> {
        let i = self.removed(index)?.node as usize;
        self.nodes[i] = Node::EMPTY;
        self.forget(index);
        Ok(())
    }

    pub fn read_local(&self, path: &str) -> Option<&str> {
        let n = &self.nodes[self.file(self.lookup(path).ok()?).ok()?];
        Some(utf8(&n.data[..n.len as usize]))
    }

    fn execute(&mut self, cmd: &str, args: &str, print: &mut dyn FnMut(&str)) -> Result<bool> {
        let args = args.trim();
        let mut words = args.split_ascii_whitespace();
        let first = words.next().unwrap_or("");
        let second = words.next();
        match cmd {
            "pwd" if first.is_empty() => lines(print, self.path(self.cwd, &mut [0; PATH_SIZE])),
            "pwd" => return Err("Uso: pwd"),
            "cd" if second.is_none() => {
                self.cwd = self.dir(self.lookup(if first.is_empty() { "/" } else { first })?)?
            }
            "cd" => return Err("Uso: cd [pasta]"),
            "ls" if second.is_none() => {
                let i = self.lookup(first)?;
                if !self.nodes[i].is_dir() {
                    print(self.nodes[i].name());
                } else {
                    for node in &self.nodes[1..] {
                        if node.parent as usize != i {
                            continue;
                        }
                        let name = node.name();
                        if node.is_dir() {
                            let mut buf = [b'/'; NAME + 1];
                            buf[..name.len()].copy_from_slice(name.as_bytes());
                            print(utf8(&buf[..=name.len()]));
                        } else {
                            print(name);
                        }
                    }
                }
            }
            "ls" => return Err("Uso: ls [caminho]"),
            "cp" | "mv" => {
                let dst = second
                    .filter(|_| words.next().is_none())
                    .ok_or("Uso: cp ou mv origem destino")?;
                self.copy_or_move(first, dst, cmd == "mv")?;
            }
            "set-content" | "add-content" => {
                if first.is_empty() {
                    return Err("Informe o caminho e o texto.");
                }
                self.write(
                    first,
                    args[first.len()..].trim_start(),
                    cmd == "add-content",
                )?;
            }
            "mkdir" | "touch" | "cat" | "rm" | "rmdir" | "test-path" => {
                if first.is_empty() || second.is_some() {
                    return Err("Informe exatamente um caminho.");
                }
                match cmd {
                    "mkdir" | "touch" => {
                        self.create(first, cmd == "mkdir")?;
                    }
                    "test-path" => print(if self.lookup(first).is_ok() {
                        "Verdadeiro"
                    } else {
                        "Falso"
                    }),
                    "cat" => {
                        let node = &self.nodes[self.file(self.lookup(first)?)?];
                        lines(print, utf8(&node.data[..node.len as usize]));
                    }
                    _ => {
                        self.target(first.trim_end_matches('/'))?;
                        let i = self.lookup(first)?;
                        if cmd == "rm" {
                            self.remove_file(self.file(i)?)?;
                        } else {
                            self.dir(i)?;
                            if i == self.cwd || self.nodes.iter().any(|n| n.parent as usize == i) {
                                return Err("Pasta em uso ou com conteúdo.");
                            }
                            self.nodes[i] = Node::EMPTY;
                        }
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn script<'a>(&self, path: &str, buf: &'a mut [u8; 120]) -> Result<&'a str> {
        let file = &self.nodes[self.file(self.lookup(path)?)?];
        let n = file.len as usize;
        buf[..n].copy_from_slice(&file.data[..n]);
        Ok(utf8(&buf[..n]))
    }

    pub fn run(&mut self, cmd: &str, args: &str, print: &mut dyn FnMut(&str)) -> bool {
        self.execute(cmd, args, print).unwrap_or_else(|reason| {
            print(reason);
            true
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(fs: &mut RamFs, cmd: &str, args: &str) -> String {
        let mut out = Vec::<String>::new();
        assert!(fs.run(cmd, args, &mut |line| {
            assert!(line.chars().count() <= 48);
            out.push(line.to_string());
        }));
        out.join("\n")
    }

    #[test]
    fn caminhos_e_conteudo_preservam_utf8() {
        let mut fs = RamFs::new();
        let text = format!("{}ç{}", "a".repeat(47), "ã".repeat(35));
        assert_eq!(text.len(), SIZE - 1);
        assert_eq!(call(&mut fs, "mkdir", "músicas"), "");
        assert_eq!(
            call(&mut fs, "set-content", &format!("músicas/ação {text}")),
            ""
        );
        assert_eq!(call(&mut fs, "add-content", "músicas/ação é"), TOO_LONG);
        assert_eq!(
            call(&mut fs, "cat", "músicas/ação"),
            format!("{}ç\n{}", "a".repeat(47), "ã".repeat(35))
        );
        assert_eq!(call(&mut fs, "rm", "músicas/ação"), "");
        assert_eq!(fs.trash_item(0), Some(("ação", text.as_str())));
        fs.restore_file(0).unwrap();
        assert_eq!(fs.read_local("/músicas/ação"), Some(text.as_str()));
    }

    #[test]
    fn protege_origem_removida_e_nome_reutilizado() {
        let mut fs = RamFs::new();
        for (cmd, args) in [
            ("mkdir", "a"),
            ("set-content", "a/f original"),
            ("rm", "a/f"),
            ("rmdir", "a"),
            ("mkdir", "outra"),
        ] {
            assert_eq!(call(&mut fs, cmd, args), "");
        }
        assert!(fs.restore_file(0).is_err());
        assert_eq!(fs.read_local("outra/f"), None);
        assert_eq!(call(&mut fs, "mkdir", "a"), "");
        assert_eq!(call(&mut fs, "set-content", "a/f novo"), "");
        assert!(fs.restore_file(0).is_err());
        assert_eq!(fs.read_local("a/f"), Some("novo"));
        assert_eq!(fs.trash_item(0), Some(("f", "original")));
        assert_eq!(call(&mut fs, "rm", "a/f"), "");
        assert_eq!(fs.trash_item(0), Some(("f", "novo")));
        fs.restore_file(1).unwrap();
        assert_eq!(fs.read_local("a/f"), Some("original"));
        fs.purge_file(0).unwrap();
        assert_eq!(fs.trash_count(), 0);
        assert_eq!(fs.read_local("a/f"), Some("original"));
    }

    #[test]
    fn lixeira_cheia_nao_apaga_e_indices_se_reorganizam() {
        let mut fs = RamFs::new();
        for i in 0..TRASH_CAP {
            assert_eq!(call(&mut fs, "touch", &format!("f{i}")), "");
            assert_eq!(call(&mut fs, "rm", &format!("f{i}")), "");
        }
        assert_eq!(call(&mut fs, "ls", ""), "");
        assert_eq!(call(&mut fs, "set-content", "g texto"), "");
        assert_eq!(call(&mut fs, "rm", "g"), TRASH_FULL);
        assert_eq!(fs.read_local("g"), Some("texto"));
        for i in [TRASH_CAP, usize::MAX] {
            assert_eq!(fs.trash_item(i), None);
            assert!(fs.restore_file(i).is_err());
            assert!(fs.purge_file(i).is_err());
        }
        assert_eq!(fs.trash_count(), TRASH_CAP);
        fs.purge_file(3).unwrap();
        assert_eq!(fs.trash_item(3), Some(("f3", "")));
        assert_eq!(call(&mut fs, "rm", "g"), "");
        assert_eq!(fs.trash_item(0), Some(("g", "texto")));
        while fs.trash_count() != 0 {
            fs.restore_file(0).unwrap();
        }
        assert_eq!(fs.read_local("g"), Some("texto"));
        assert_eq!(fs.read_local("f4"), None);
        assert_eq!(fs.read_local("f0"), Some(""));
    }

    #[test]
    fn falta_de_espaco_para_caminhos_nao_exclui_arquivo() {
        let mut fs = RamFs::new();
        let name = "a".repeat(NAME);
        for _ in 0..10 {
            assert_eq!(call(&mut fs, "mkdir", &name), "");
            assert_eq!(call(&mut fs, "cd", &name), "");
        }
        assert_eq!(call(&mut fs, "touch", "a"), "");
        assert_eq!(call(&mut fs, "touch", "b"), "");
        assert_eq!(call(&mut fs, "rm", "a"), "");
        assert_eq!(call(&mut fs, "rm", "b"), TRASH_FULL);
        assert_eq!(fs.read_local("b"), Some(""));
        fs.restore_file(0).unwrap();
        assert_eq!(fs.read_local("a"), Some(""));
        assert_eq!(call(&mut fs, "rm", "b"), "");
    }

    #[test]
    fn texto_copia_movimento_e_limpeza() {
        let mut fs = RamFs::new();
        assert!(core::mem::size_of::<RamFs>() <= 2500);
        assert!(!fs.run("desconhecido", "", &mut |_| panic!()));
        assert_eq!(call(&mut fs, "pwd", ""), "/");
        for (cmd, args) in [
            ("mkdir", "/docs/"),
            ("cd", "docs"),
            ("set-content", "a oi mundo"),
            ("touch", "a"),
            ("add-content", "a segunda linha"),
            ("cp", "a b"),
            ("mv", "b .."),
        ] {
            assert!(call(&mut fs, cmd, args).is_empty());
        }
        assert_eq!(call(&mut fs, "pwd", ""), "/docs");
        assert_eq!(call(&mut fs, "ls", "/"), "docs/\nb");
        assert_eq!(call(&mut fs, "cat", "/docs/./a"), "oi mundo\nsegunda linha");
        assert_eq!(call(&mut fs, "cat", "../b"), "oi mundo\nsegunda linha");
        assert_eq!(call(&mut fs, "test-path", "../b"), "Verdadeiro");
        for (cmd, args) in [("rm", "../b"), ("rm", "a"), ("cd", ""), ("rmdir", "docs")] {
            assert!(call(&mut fs, cmd, args).is_empty());
        }
        assert_eq!(call(&mut fs, "test-path", "/docs"), "Falso");
        assert_eq!(call(&mut fs, "pwd", ".."), "Uso: pwd");
    }

    #[test]
    fn nega_ciclos_colisoes_e_remocao_insegura() {
        let mut fs = RamFs::new();
        for (cmd, args) in [
            ("mkdir", "a"),
            ("mkdir", "a/b"),
            ("cd", "a/b"),
            ("touch", "f"),
            ("touch", "g"),
        ] {
            assert!(call(&mut fs, cmd, args).is_empty());
        }
        for (cmd, args) in [
            ("mv", "/a ."),
            ("mv", "/a ./c"),
            ("mv", "g f"),
            ("cp", "g f"),
            ("mv", "/ q"),
            ("rmdir", "/a/b"),
            ("rmdir", "/a"),
            ("rm", "/a"),
            ("cd", "g/.."),
            ("cat", "."),
            ("touch", ".."),
            ("mkdir", "a*"),
            ("touch", "€"),
            ("rm", "f g"),
        ] {
            assert!(!call(&mut fs, cmd, args).is_empty(), "{cmd} {args}");
        }
        assert_eq!(call(&mut fs, "mv", "/a /novo"), "");
        assert_eq!(call(&mut fs, "pwd", ""), "/novo/b");
        assert_eq!(call(&mut fs, "ls", "."), "f\ng");
        assert_eq!(call(&mut fs, "cd", "../../../../.."), "");
        assert_eq!(call(&mut fs, "pwd", ""), "/");
    }

    #[test]
    fn limites_de_tamanho_sem_escrita_parcial() {
        let mut fs = RamFs::new();
        let msg = "a".repeat(SIZE);
        assert_eq!(call(&mut fs, "set-content", &format!("f {msg}")), "");
        assert_eq!(call(&mut fs, "add-content", "f x"), TOO_LONG);
        assert_eq!(call(&mut fs, "set-content", &format!("g {msg}a")), TOO_LONG);
        assert_eq!(call(&mut fs, "test-path", "g"), "Falso");
        assert_eq!(call(&mut fs, "cat", "f").replace('\n', ""), msg);
        assert_eq!(call(&mut fs, "set-content", "f teste"), "");
        assert_eq!(call(&mut fs, "cat", "f"), "teste");
    }

    #[test]
    fn caminho_mais_profundo_e_reutilizacao_de_no() {
        let mut fs = RamFs::new();
        let name = "x".repeat(NAME);
        for _ in 1..NODES {
            assert_eq!(call(&mut fs, "mkdir", &name), "");
            assert_eq!(call(&mut fs, "cd", &name), "");
        }
        assert_eq!(
            call(&mut fs, "pwd", "").replace('\n', ""),
            format!("/{name}").repeat(NODES - 1)
        );
        assert!(!call(&mut fs, "touch", "g").is_empty());
        assert_eq!(call(&mut fs, "cd", ".."), "");
        assert_eq!(call(&mut fs, "rmdir", &name), "");
        assert_eq!(call(&mut fs, "touch", "g"), "");
    }
}
