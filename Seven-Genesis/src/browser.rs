//! Modelo do Seven Orbit. O chamador fornece os arquivos e respostas HTTP.
//! O leitor de HTML não busca imagens, scripts nem outros recursos da página.
#![forbid(unsafe_code)]

use crate::{
    http::{parse_url, MAX_RESPONSE},
    orbit_download::{self, DownloadSource},
};

const HOME: &str = "orbit://inicio";
pub fn home_address(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case(HOME) || s.trim().eq_ignore_ascii_case("seven://inicio")
}
const HISTORY: usize = 8;
const COLUMNS: usize = 50;
const ROWS: usize = 24;
const LINKS: usize = 8;
const MAX_HTML: usize = 8192;

const START: &str = r#"<title>Início</title>
<h1>Seven Orbit</h1>
<p>Digite um endereço ou abra um arquivo HTML.</p>
<a href="seven://ajuda">Como abrir uma página local</a>
<a href="seven://atalhos">Atalhos do teclado</a>
<a href="seven://privacidade">Privacidade e histórico</a>"#;
const HELP: &str = r#"<title>Ajuda</title>
<h1>Abra um arquivo HTML</h1>
<p>No Terminal, crie uma página na memória.</p>
<p>set-content /ola.html &lt;h1&gt;Oi!&lt;/h1&gt;</p>
<p>Na barra de endereço, digite</p>
<p>arquivo:///ola.html e pressione Enter.</p>
<p>Para digitar / no ABNT2, use AltGr + Q.</p>
<a href="seven://atalhos">Ver atalhos</a>
<a href="orbit://inicio">Voltar ao início</a>"#;
const SHORTCUTS: &str = r#"<title>Atalhos</title>
<h1>Atalhos do Seven OS Genesis</h1>
<p>F1 abre a busca e F2 mostra os arquivos.</p>
<p>F3 abre o Terminal e F4 abre as Notas.</p>
<p>F5 abre a Calculadora e F6 abre os Ajustes.</p>
<p>F7 mostra os espaços e F8 mostra a mesa.</p>
<p>F9 abre o Seven Orbit e F10 abre a Lixeira.</p>
<p>Tab alterna entre as janelas.</p>
<p>Esc cancela a edição do endereço.</p>
<a href="orbit://inicio">Voltar ao início</a>"#;
const PRIVACY: &str = r#"<title>Privacidade</title>
<h1>Seus dados nesta sessão</h1>
<p>Os oito últimos endereços ficam na memória.</p>
<p>O histórico não é salvo no disco pessoal.</p>
<p>Os downloads ficam na memória do espaço.</p>
<p>Sites recebem os endereços que você solicita.</p>
<p>Use HTTPS para proteger a conexão.</p>
<p>O navegador não executa scripts das páginas.</p>
<a href="seven://ajuda">Ajuda com arquivos</a>
<a href="orbit://inicio">Voltar ao início</a>"#;
const OFFLINE: &str = r#"<title>Rede indisponível</title>
<h1>Sem acesso à internet</h1>
<p>Confira a conexão e recarregue a página.</p>
<p>Arquivos locais funcionam sem internet.</p>
<a href="seven://ajuda">Abrir uma página local</a>
<a href="orbit://inicio">Voltar ao início</a>"#;
const BAD_URL: &str = r#"<title>Endereço inválido</title>
<h1>Confira o endereço</h1>
<p>Digite um site ou abra um arquivo HTML.</p>
<a href="seven://ajuda">Consultar a ajuda</a>"#;
const MISSING: &str = r#"<title>Arquivo não encontrado</title>
<h1>Arquivo não encontrado</h1>
<p>Confira o nome e o caminho no Terminal.</p>
<a href="seven://ajuda">Como abrir um arquivo HTML</a>"#;
const INVALID: &str = r#"<title>Não foi possível abrir a página</title>
<h1>Confira o arquivo HTML</h1>
<p>Use HTML simples com texto, títulos e links.</p>
<p>Limites de 8 KiB, 24 linhas e 8 links.</p>
<a href="seven://ajuda">Ver exemplo</a>"#;
const LOADING: &str = "<title>Carregando</title><h1>Carregando a página...</h1>";
const ERROR: &str = "<title>Erro de navegação</title><h1>Não foi possível abrir o site</h1>";

// Blocos UTF-8 de no máximo 128 bytes. A fonte da interface cobre Latin-1.
#[derive(Clone, Copy)]
struct Text<const N: usize> {
    bytes: [u8; N],
    len: u8,
}
impl<const N: usize> Text<N> {
    const EMPTY: Self = Self {
        bytes: [0; N],
        len: 0,
    };

    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or_default()
    }
    fn add(&mut self, text: &str) -> Option<()> {
        let start = usize::from(self.len);
        let end = start.checked_add(text.len())?;
        self.bytes
            .get_mut(start..end)?
            .copy_from_slice(text.as_bytes());
        self.len = u8::try_from(end).ok()?;
        Some(())
    }
    fn push(&mut self, ch: char) -> Option<()> {
        self.add(ch.encode_utf8(&mut [0; 4]))
    }
}

type Url = Text<128>;
type Line = Text<{ COLUMNS * 2 }>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Text,
    Link(usize),
}

#[derive(Clone, Copy)]
pub struct Row {
    pub kind: Kind,
    content: Line,
}
impl Row {
    const EMPTY: Self = Self {
        kind: Kind::Text,
        content: Line::EMPTY,
    };
    pub fn text(&self) -> &str {
        self.content.text()
    }
}

pub struct Page {
    title: Line,
    rows: [Row; ROWS],
    used: usize,
    links: [Url; LINKS],
    count: usize,
}
impl Page {
    const EMPTY: Self = Self {
        title: Line::EMPTY,
        rows: [Row::EMPTY; ROWS],
        used: 0,
        links: [Url::EMPTY; LINKS],
        count: 0,
    };

    pub fn title(&self) -> &str {
        self.title.text()
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows[..self.used]
    }
    fn render(&mut self, html: &str, url: &str) {
        if self.parse(html, url).is_none() {
            self.parse(INVALID, HOME);
        }
    }
    fn parse(&mut self, html: &str, url: &str) -> Option<()> {
        self.title = Line::EMPTY;
        self.used = 0;
        self.count = 0;
        let external = parse_url(url).is_ok();
        let limit = if external { MAX_RESPONSE } else { MAX_HTML };
        if html.len() > limit || html.contains('\0') {
            return None;
        }
        Reader::new(self).read(html.trim_start_matches('\u{feff}'), url)?;
        if self.used == 0 {
            return None;
        }
        if self.title.len == 0 {
            if let Some(row) = self.rows().iter().find(|row| row.kind == Kind::Heading) {
                self.title = row.content;
            } else {
                self.title.add(if external {
                    "Página sem título"
                } else {
                    "Arquivo local"
                })?;
            }
        }
        Some(())
    }
}

fn file_path(url: &str) -> Option<&str> {
    let (scheme, path) = url.split_once("://")?;
    let extension = path.rsplit_once('.')?.1;
    if !(scheme.eq_ignore_ascii_case("file") || scheme.eq_ignore_ascii_case("arquivo"))
        || !path.starts_with('/')
        || !(extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm"))
        || path[1..].split('/').any(|part| {
            matches!(part, "" | "." | "..")
                || !part
                    .chars()
                    .all(|c| (c as u32 <= 255 && c.is_alphanumeric()) || "._+-".contains(c))
        })
    {
        return None;
    }
    Some(path)
}

fn route(url: &str) -> &'static str {
    if url.starts_with(orbit_download::PREFIX) {
        return "<h1>Cópia indisponível neste espaço</h1>";
    }
    for (address, html) in [
        (HOME, START),
        ("orbit://nova", "<title>Nova aba</title><h1>Nova aba</h1><p>Pesquise ou digite um endereço na barra acima.</p><a href=\"seven://ajuda\">Ajuda</a>"),
        ("seven://inicio", START),
        ("seven://ajuda", HELP),
        ("seven://atalhos", SHORTCUTS),
        ("seven://privacidade", PRIVACY),
    ] {
        if url.eq_ignore_ascii_case(address) {
            return html;
        }
    }
    if parse_url(url).is_ok() {
        return OFFLINE;
    }
    BAD_URL
}

fn scheme(tls: bool) -> &'static str {
    if tls {
        "https://"
    } else {
        "http://"
    }
}

fn first_component(s: &str) -> &str {
    s.split(['/', '?', '#']).next().unwrap_or_default()
}

// Completar domínios é uma conveniência exclusiva da barra de endereço.
// Um link "guia.html" dentro de uma página sempre é um caminho relativo.
fn search_url(s: &str) -> Option<Url> {
    use core::fmt::Write;
    let mut address = Url::EMPTY;
    address.add("https://duckduckgo.com/?q=")?;
    for c in s.bytes() {
        if c.is_ascii_alphanumeric() || b"-_.~".contains(&c) {
            address.push(char::from(c))?;
        } else {
            let mut escaped = alloc::string::String::new();
            write!(&mut escaped, "%{c:02X}").ok()?;
            address.add(&escaped)?;
        }
    }
    Some(address)
}
/// Mesma decisão para o ícone da barra e a ação de Enter.
pub fn is_search(text: &str) -> bool {
    let s = text.trim();
    !s.is_empty()
        && !text.chars().any(char::is_control)
        && !s.contains([':', '@'])
        && (s.contains(' ') || !s.contains(['.', '/']))
        && !s.eq_ignore_ascii_case("localhost")
}

// Usar a mesma decisão ao digitar, cadastrar e reconhecer uma consulta.
// Uma única letra acentuada pode ocupar seis bytes na URL final.
fn destination(text: &str) -> Option<Url> {
    let s = text.trim();
    if s.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    if is_search(text) {
        search_url(s)
    } else {
        typed_address(s)
    }
}

pub fn valid_phrase(text: &str) -> bool {
    text.len() <= 96 && destination(text).is_some()
}

fn typed_address(s: &str) -> Option<Url> {
    let mut url = Url::EMPTY;
    let host = first_component(s);
    if let Ok(parsed) = parse_url(s) {
        url.add(scheme(parsed.tls))?;
        url.add(s.split_once("://")?.1)?;
    } else if host.contains('.')
        || host.starts_with('[')
        || host.split(':').next()?.eq_ignore_ascii_case("localhost")
    {
        url.add("https://")?;
        url.add(s)?;
        if parse_url(url.text()).is_err() {
            url = Url::EMPTY;
            url.add(s)?;
        }
    } else {
        url.add(s)?;
    }
    Some(url)
}

// O chamador já validou a autoridade e o esquema. Não decodificar %2F, %2E
// nem o conteúdo da consulta como se fossem separadores de caminho.
fn canonical(s: &str, tls: bool) -> Option<Url> {
    let rest = s.split_once("://")?.1;
    let host = first_component(rest);
    let suffix = &rest[host.len()..];
    let (path, query) = suffix.split_at(suffix.find(['?', '#']).unwrap_or(suffix.len()));
    let mut out = Url::EMPTY;
    out.add(scheme(tls))?;
    out.add(host)?;
    let origin = out.len as usize;
    if let Some(path) = path.strip_prefix('/') {
        let mut segments = path.split('/').peekable();
        while let Some(part) = segments.next() {
            if matches!(part, "." | "..") {
                if part == ".." {
                    let end = out.text()[origin..].rfind('/').unwrap_or(0);
                    out.len = (origin + end) as u8;
                }
                if segments.peek().is_none() {
                    out.add("/")?;
                }
            } else {
                out.add("/")?;
                out.add(part)?;
            }
        }
    }
    out.add(query)?;
    Some(out)
}

// Referência de Location ou href, sempre relativa à página que a originou.
// Validar a URL inteira antes de remover segmentos, inclusive os descartados.
fn resolve(base: &str, to: &str) -> Result<Url, &'static str> {
    const LONG: &str = "Endereço acima de 128 bytes";
    let from = parse_url(base)?;
    if to.is_empty() {
        return Err("Destino vazio");
    }
    let mut candidate = Url::EMPTY;
    if let Some(authority) = to.strip_prefix("//") {
        candidate.add(scheme(from.tls)).ok_or(LONG)?;
        candidate.add(authority).ok_or(LONG)?;
    } else {
        if !first_component(to).contains(':') {
            let clean = base.split('#').next().unwrap_or_default();
            let path = clean.split('?').next().unwrap_or_default();
            let rest = path.split_once("://").ok_or("Endereço inválido")?.1;
            let root = path.len() - rest.len() + first_component(rest).len();
            let prefix = if to.starts_with('#') {
                clean
            } else if to.starts_with('?') {
                path
            } else if to.starts_with('/') || path.len() == root {
                &path[..root]
            } else {
                &path[..=path.rfind('/').ok_or("Caminho inválido")?]
            };
            candidate.add(prefix).ok_or(LONG)?;
            if !to.starts_with(['/', '?', '#']) && path.len() == root {
                candidate.add("/").ok_or(LONG)?;
            }
        }
        candidate.add(to).ok_or(LONG)?;
    }
    let dest = parse_url(candidate.text())?;
    if from.tls && !dest.tls {
        return Err("Mudança de HTTPS para HTTP bloqueada");
    }
    canonical(candidate.text(), dest.tls).ok_or(LONG)
}

pub struct Browser {
    history: [Url; HISTORY],
    index: usize,
    count: usize,
    edit: Option<Url>,
    cursor: u8,
    selected: bool,
    waiting: bool,
    page: Page,
    source: DownloadSource,
}
impl Default for Browser {
    fn default() -> Self {
        let mut b = Self {
            history: [Url::EMPTY; HISTORY],
            count: 1,
            index: 0,
            edit: None,
            cursor: 0,
            selected: false,
            waiting: false,
            page: Page::EMPTY,
            source: DownloadSource::default(),
        };
        b.history[0].add(HOME);
        b.reload();
        b
    }
}
impl Browser {
    pub fn is_home(&self) -> bool {
        home_address(self.url())
    }
    pub fn home_link(&self, i: usize) -> bool {
        i < self.page.count && !self.waiting && home_address(self.page.links[i].text())
    }
    pub fn recent(&self) -> impl Iterator<Item = &str> {
        self.history[..self.count]
            .iter()
            .rev()
            .map(Url::text)
            .filter(|s| !home_address(s) && *s != "orbit://nova")
    }
    pub fn url(&self) -> &str {
        self.history[self.index].text()
    }
    pub fn address(&self) -> &str {
        self.edit.as_ref().map_or_else(|| self.url(), Url::text)
    }
    pub fn page(&self) -> &Page {
        &self.page
    }
    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }
    pub fn selected(&self) -> bool {
        self.selected
    }
    /// Deslocamento em bytes no rascunho, sempre no início de um caractere.
    pub fn cursor(&self) -> usize {
        usize::from(self.cursor)
    }
    /// Um clique dentro da sequência UTF-8 recua ao início do caractere.
    pub fn caret(&mut self, byte: usize) {
        if !self.editing() {
            self.focus();
        }
        let text = self.address();
        let mut pos = byte.min(text.len());
        while !text.is_char_boundary(pos) {
            pos -= 1;
        }
        self.cursor = pos as u8;
        self.selected = false;
    }
    pub fn focus(&mut self) {
        let draft = if self.is_home() || self.url().eq_ignore_ascii_case("orbit://nova") {
            Url::EMPTY
        } else {
            self.history[self.index]
        };
        self.edit = Some(draft);
        self.cursor = draft.len;
        self.selected = draft.len != 0;
    }
    pub fn blur(&mut self) {
        self.edit = None;
        self.cursor = 0;
        self.selected = false;
    }
    pub fn review_text(&mut self, text: &str) -> bool {
        let mut draft = Url::EMPTY;
        if !valid_phrase(text) || draft.add(text).is_none() {
            return false;
        }
        self.edit = Some(draft);
        self.cursor = draft.len;
        self.selected = false;
        true
    }
    pub fn submit_text(&mut self, text: &str) -> bool {
        self.blur();
        destination(text).is_some_and(|dest| self.go(dest.text()))
    }
    pub fn key(&mut self, key: u8) -> bool {
        let pos = self.cursor();
        let Some(draft) = self.edit.as_mut() else {
            return false;
        };
        let text = draft.text();
        let len = text.len();
        let left = || text[..pos].char_indices().next_back().map_or(0, |(i, _)| i);
        let right = || pos + text[pos..].chars().next().map_or(0, char::len_utf8);
        match key {
            27 => self.blur(),
            10 | 13 => {
                let url = *draft;
                return self.submit_text(url.text());
            }
            0x86 => {
                let byte = if self.selected { 0 } else { left() };
                self.caret(byte);
            }
            0x87 => {
                let byte = if self.selected { len } else { right() };
                self.caret(byte);
            }
            0x89 => self.caret(0),
            0x8a => self.caret(len),
            0x8c => {
                self.cursor = draft.len;
                self.selected = len != 0;
            }
            8 | 32..=127 | 0x8b | 160..=255 => {
                let (start, end) = match key {
                    _ if self.selected => (0, len),
                    8 | 127 => (left(), pos),
                    0x8b => (pos, right()),
                    _ => (pos, pos),
                };
                let mut bytes = [0; 4];
                let insert = match key {
                    8 | 127 | 0x8b => "",
                    _ => char::from(key).encode_utf8(&mut bytes),
                };
                // Conferir a capacidade antes de mover o sufixo ou alterar a seleção.
                let after = start + insert.len();
                let size = after + (len - end);
                if size > draft.bytes.len() {
                    return false;
                }
                draft.bytes.copy_within(end..len, after);
                draft.bytes[start..after].copy_from_slice(insert.as_bytes());
                draft.len = size as u8;
                self.cursor = after as u8;
                self.selected = false;
            }
            _ => return false,
        }
        true
    }
    pub fn can_back(&self) -> bool {
        self.index > 0
    }
    pub fn can_forward(&self) -> bool {
        self.index + 1 < self.count
    }
    pub fn back(&mut self) -> bool {
        if !self.can_back() {
            return false;
        }
        self.index -= 1;
        self.reload()
    }
    pub fn forward(&mut self) -> bool {
        if !self.can_forward() {
            return false;
        }
        self.index += 1;
        self.reload()
    }
    #[cfg(test)]
    pub fn home(&mut self) -> bool {
        self.go(HOME)
    }
    pub fn go(&mut self, address: &str) -> bool {
        let url = address.trim();
        if url.is_empty() || address.chars().any(char::is_control) {
            return false;
        }
        let Some(value) = typed_address(url) else {
            return false;
        };
        if value.text() != self.url() {
            if self.index + 1 == HISTORY {
                self.history.copy_within(1.., 0);
            } else {
                self.index += 1;
            }
            self.history[self.index] = value;
            self.count = self.index + 1;
        }
        self.reload()
    }
    pub fn follow(&mut self, index: usize) -> bool {
        if index >= self.page.count || self.waiting {
            return false;
        }
        let target = self.page.links[index];
        self.go(target.text())
    }
    pub fn reload(&mut self) -> bool {
        self.blur();
        self.source = DownloadSource::default();
        let url = self.history[self.index].text();
        self.waiting = file_path(url).is_some();
        if self.waiting {
            self.page = Page::EMPTY;
        } else {
            // As páginas de ajuda e de ausência de rede são do próprio sistema.
            self.page.render(route(url), HOME);
        }
        true
    }
    pub fn pending_file(&self) -> Option<&str> {
        if self.waiting {
            file_path(self.url())
        } else {
            None
        }
    }
    pub fn supply_file(&mut self, html: Option<&str>) {
        if self.waiting {
            self.waiting = false;
            self.page
                .render(html.unwrap_or(MISSING), self.history[self.index].text());
        }
    }
    pub fn loading(&mut self) {
        if parse_url(self.url()).is_ok() {
            self.source = DownloadSource::default();
            self.page.render(LOADING, HOME);
        }
    }
    /// A razão vem do sistema e é exibida literalmente, sem tags ou entidades.
    pub fn show_error(&mut self, reason: &str) {
        if parse_url(self.url()).is_err() {
            return;
        }
        self.source = DownloadSource::default();
        self.page.render(ERROR, HOME);
        let mut reader = Reader::new(&mut self.page);
        let detail = if reason.trim().is_empty() {
            "Confira o endereço e tente novamente."
        } else {
            reason
        };
        // Deixa espaço para o título mesmo quando a mensagem contém acentos.
        for ch in detail.chars().take(320) {
            if reader.letter(ch).is_none() {
                break;
            }
        }
        reader.boundary(Kind::Text);
    }
    /// O transporte deve descartar respostas de uma navegação já cancelada.
    pub fn receive_html(&mut self, html: &str) {
        let url = self.history[self.index].text();
        if parse_url(url).is_err() {
            return;
        }
        if self.page.parse(html, url).is_none() {
            self.show_error("Use HTML simples de até 64 KiB, 24 linhas e 8 links.");
        } else {
            self.source = DownloadSource::received(html);
        }
    }
    pub(crate) fn has_document(&self) -> bool {
        self.source.is_received()
    }
    pub(crate) fn download_source(&self) -> Result<&str, &'static str> {
        self.source.html()
    }
    /// Uma cópia tem endereço interno, mas conserva as restrições da web.
    /// Em especial, seus links relativos continuam relativos à URL original.
    pub(crate) fn supply_download(&mut self, origin: &str, html: &str) -> bool {
        self.url().starts_with(orbit_download::PREFIX)
            && parse_url(origin).is_ok()
            && self.page.parse(html, origin).is_some()
    }
    /// Substitui a entrada atual. A contagem de saltos fica com o transporte.
    pub fn redirect(&mut self, to: &str) -> Result<(), &'static str> {
        let next = resolve(self.url(), to)?;
        self.history[self.index] = next;
        self.blur();
        self.loading();
        Ok(())
    }
}

// Somente uma passagem. Uma referência que produza '<' é texto.
fn characters(
    mut s: &str,
    attribute: bool,
    mut emit: impl FnMut(char) -> Option<()>,
) -> Option<()> {
    while let Some(ch) = s.chars().next() {
        s = &s[ch.len_utf8()..];
        if ch == '&' {
            if let Some((n, c, next)) = crate::gecko_chars::reference(s, attribute) {
                s = &s[n..];
                emit(c)?;
                if let Some(other) = next {
                    emit(other)?;
                }
                continue;
            }
        }
        emit(ch)?;
    }
    Some(())
}

fn printable(ch: char) -> char {
    match ch {
        ' '..='~' | '¡'..='ÿ' => ch,
        '“' | '”' => '"',
        '‘' | '’' => '\'',
        '–' | '—' => '-',
        c if c.is_whitespace() => ' ',
        _ => '?',
    }
}

fn tag_end(raw: &str) -> Option<usize> {
    let mut quote = None;
    for (i, ch) in raw.char_indices() {
        if quote == Some(ch) {
            quote = None;
        } else if quote.is_none() {
            match ch {
                '\'' | '"' => quote = Some(ch),
                '>' => return Some(i),
                _ => (),
            }
        }
    }
    None
}

fn attribute(mut attrs: &str) -> Option<&str> {
    while !attrs.is_empty() {
        let n = attrs
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(attrs.len());
        if n == 0 {
            return None;
        }
        let key = &attrs[..n];
        attrs = attrs[n..].trim_start();
        let Some(value) = attrs.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let (text, rest) = match value.chars().next()? {
            q @ ('\'' | '"') => value[1..].split_once(q)?,
            _ => value.split_once(char::is_whitespace).unwrap_or((value, "")),
        };
        if key.eq_ignore_ascii_case("href") {
            return Some(text.trim());
        }
        attrs = rest.trim_start();
    }
    None
}

fn link(base: &str, value: &str) -> Option<Url> {
    let mut decoded = Url::EMPTY;
    characters(value, true, |ch| {
        if ch.is_control() || ch.is_whitespace() {
            return None;
        }
        decoded.push(ch)
    })?;
    let value = decoded.text();
    if parse_url(base).is_ok() {
        // Uma página da rede nunca pode apontar para arquivos ou telas internas.
        return resolve(base, value).ok();
    }
    if value.is_empty() || value.starts_with("//") {
        return None;
    }
    let mut url = Url::EMPTY;
    if !value.contains(':') {
        let path = file_path(base)?;
        url.add("file://")?;
        if !value.starts_with('/') {
            url.add(path.rsplit_once('/')?.0)?;
            url.add("/")?;
        }
    }
    url.add(value)?;
    let addr = url.text();
    let (scheme, _) = addr.split_once("://")?;
    if scheme.eq_ignore_ascii_case("seven")
        || addr == HOME
        || parse_url(addr).is_ok()
        || file_path(addr).is_some()
    {
        Some(url)
    } else {
        None
    }
}

// Leitura linear, sem DOM e sem pilha recursiva. Uma palavra, uma linha
// e o resultado final têm limites independentes.
struct Reader<'a> {
    page: &'a mut Page,
    line: Row,
    word: Line,
    width: usize,
    letters: usize,
}
impl<'a> Reader<'a> {
    fn new(page: &'a mut Page) -> Self {
        Self {
            page,
            line: Row::EMPTY,
            word: Line::EMPTY,
            width: 0,
            letters: 0,
        }
    }
    fn end_line(&mut self) -> Option<()> {
        if self.width != 0 {
            *self.page.rows.get_mut(self.page.used)? = self.line;
            self.page.used += 1;
            self.line.content.len = 0;
            self.width = 0;
        }
        Some(())
    }
    fn end_word(&mut self) -> Option<()> {
        if self.letters == 0 {
            return Some(());
        }
        if self.width + 1 + self.letters > COLUMNS {
            self.end_line()?;
        }
        if self.width != 0 {
            self.line.content.push(' ')?;
            self.width += 1;
        }
        self.line.content.add(self.word.text())?;
        self.width += self.letters;
        self.letters = 0;
        self.word.len = 0;
        Some(())
    }
    fn boundary(&mut self, next: Kind) -> Option<()> {
        self.end_word()?;
        self.end_line()?;
        self.line.kind = next;
        Some(())
    }
    fn letter(&mut self, ch: char) -> Option<()> {
        let ch = printable(ch);
        if ch == ' ' {
            return self.end_word();
        }
        if self.letters == COLUMNS {
            self.end_word()?;
        }
        self.word.push(ch)?;
        self.letters += 1;
        Some(())
    }
    fn text(&mut self, s: &str) -> Option<()> {
        characters(s, false, |ch| self.letter(ch))
    }
    fn title(&mut self, s: &str) -> Option<()> {
        let mut space = false;
        let mut len = 0;
        characters(s, false, |ch| {
            let ch = printable(ch);
            if ch == ' ' {
                space = len > 0;
            } else if len + usize::from(space) < COLUMNS {
                if space {
                    self.page.title.push(' ')?;
                    len += 1;
                    space = false;
                }
                self.page.title.push(ch)?;
                len += 1;
            }
            Some(())
        })
    }
    fn read(&mut self, mut html: &str, url: &str) -> Option<()> {
        let mut in_head = false;
        let mut heading = false;
        while !html.is_empty() {
            if let Some(comment) = html.strip_prefix("<!--") {
                html = comment.split_once("-->")?.1;
                continue;
            }
            let Some(raw) = html.strip_prefix('<') else {
                let n = html.find('<').unwrap_or(html.len());
                if !in_head {
                    self.text(&html[..n])?;
                }
                html = &html[n..];
                continue;
            };
            let end = tag_end(raw)?;
            let tag = raw[..end].trim();
            html = &raw[end + 1..];
            let closing = tag.starts_with('/');
            let tag = tag.strip_prefix('/').unwrap_or(tag);
            let (tag, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
            let tag = tag.trim_end_matches('/');
            if tag.eq_ignore_ascii_case("head") {
                in_head = !closing;
                continue;
            }
            if !closing {
                // Não trata conteúdo de scripts ou estilos como texto ou links.
                let end_tag = [
                    ("title", "</title>"),
                    ("script", "</script>"),
                    ("style", "</style>"),
                    ("iframe", "</iframe>"),
                    ("template", "</template>"),
                ]
                .into_iter()
                .find(|(name, _)| tag.eq_ignore_ascii_case(name));
                if let Some((name, stop)) = end_tag {
                    let n = html
                        .as_bytes()
                        .windows(stop.len())
                        .position(|s| s.eq_ignore_ascii_case(stop.as_bytes()))?;
                    if name == "title" && self.page.title.len == 0 {
                        self.title(&html[..n])?;
                    }
                    html = &html[n + stop.len()..];
                    continue;
                }
            }
            if in_head {
                continue;
            }
            if matches!(tag.as_bytes(), [b'h' | b'H', b'1'..=b'6']) {
                heading = !closing;
                self.boundary(if heading { Kind::Heading } else { Kind::Text })?;
            } else if tag.eq_ignore_ascii_case("a") {
                let mut kind = if heading { Kind::Heading } else { Kind::Text };
                if !closing {
                    if let Some(target) = attribute(attrs.trim_start()).and_then(|v| link(url, v)) {
                        let i = self.page.count;
                        *self.page.links.get_mut(i)? = target;
                        self.page.count += 1;
                        kind = Kind::Link(i);
                    }
                }
                self.boundary(kind)?;
            } else if ["p", "br", "div", "li", "hr", "section", "main", "article"]
                .iter()
                .any(|name| tag.eq_ignore_ascii_case(name))
            {
                self.boundary(self.line.kind)?;
            }
        }
        self.boundary(Kind::Text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(html: &str) -> Browser {
        let mut b = Browser::default();
        assert!(b.go("arquivo:///pasta/a.html"));
        assert_eq!(b.pending_file(), Some("/pasta/a.html"));
        b.supply_file(Some(html));
        assert_eq!(b.pending_file(), None);
        b
    }

    #[test]
    fn inicio_e_paginas_internas() {
        let mut b = Browser::default();
        assert_eq!(b.url(), HOME);
        assert_eq!(b.address(), HOME);
        assert_eq!(b.page().title(), "Início");
        assert_eq!(b.page().rows()[0].text(), "Seven Orbit");
        assert_eq!(b.page().rows().len(), 5);
        assert!(!b.back() && !b.forward() && !b.follow(3));
        for (i, title) in ["Ajuda", "Atalhos", "Privacidade"].into_iter().enumerate() {
            assert_eq!(b.page().rows()[2 + i].kind, Kind::Link(i));
            assert!(b.follow(i));
            assert_eq!(b.page().title(), title);
            assert!(b.page().rows().len() <= 10);
            if i == 0 {
                assert_eq!(
                    b.page().rows()[2].text(),
                    "set-content /ola.html <h1>Oi!</h1>"
                );
            }
            assert!(b.back());
        }
        assert!(b.forward());
        assert_eq!(b.url(), "seven://privacidade");
        assert!(b.home());
        assert_eq!(b.url(), HOME);
    }

    #[test]
    fn cadastro_de_voz_valida_destino_utf8_antes_de_ouvir() {
        let mut b = Browser::default();
        let excess = "ação ".repeat(8);
        assert!(excess.len() < 96);
        assert!(!valid_phrase(excess.trim()));
        assert!(!b.submit_text(excess.trim()));
        assert_eq!(b.url(), HOME);
        assert!(b.review_text("música"));
        assert_eq!(b.address(), "música");
        assert_eq!(b.url(), HOME);
        assert!(b.key(27));
        assert_eq!(b.address(), HOME);
        assert!(b.review_text("vídeos"));
        assert!(b.key(13));
        assert_eq!(b.url(), "https://duckduckgo.com/?q=v%C3%ADdeos");
        assert!(!valid_phrase("  "));
        assert!(!valid_phrase("site\ninválido"));
        assert!(!valid_phrase(&"x".repeat(97)));
        for (phrase, url) in [
            (
                "previsão do tempo",
                "https://duckduckgo.com/?q=previs%C3%A3o%20do%20tempo",
            ),
            ("notícias", "https://duckduckgo.com/?q=not%C3%ADcias"),
            ("seven://atalhos", "seven://atalhos"),
            ("https://github.com/", "https://github.com/"),
        ] {
            assert!(valid_phrase(phrase));
            assert!(b.submit_text(phrase));
            assert_eq!(b.url(), url);
            b.focus();
            for ch in phrase.chars() {
                assert!(b.key(ch as u8));
            }
            assert!(b.key(13));
            assert_eq!(b.url(), url);
        }
    }

    #[test]
    fn historico_limitado_e_navegacao_apos_voltar() {
        let mut b = Browser::default();
        for i in 0..12 {
            assert!(b.go(&format!("https://exemplo.test/{i}")));
            assert!(b.reload());
            assert_eq!(b.page().title(), "Rede indisponível");
            assert!(b.pending_file().is_none());
        }
        for i in (4..11).rev() {
            assert!(b.back());
            assert_eq!(b.url(), format!("https://exemplo.test/{i}"));
        }
        assert!(!b.can_back() && b.can_forward());
        assert!(b.go("HTTP://exemplo.test"));
        assert_eq!(b.page().title(), "Rede indisponível");
        assert!(!b.forward());
        assert!(b.follow(0));
        assert_eq!(b.url(), "seven://ajuda");
    }

    #[test]
    fn barra_completa_dominios_e_mantem_http_explicito() {
        let mut b = Browser::default();
        for (entered, expected) in [
            ("exemplo.org", "https://exemplo.org"),
            (
                "exemplo.org:8443/guias#um",
                "https://exemplo.org:8443/guias#um",
            ),
            ("127.0.0.1:8080/", "https://127.0.0.1:8080/"),
            ("[::1]/", "https://[::1]/"),
            ("localhost:8080", "https://localhost:8080"),
            ("HTTP://10.0.2.90:8080/", "http://10.0.2.90:8080/"),
        ] {
            b.focus();
            for key in entered.bytes().chain([13]) {
                assert!(b.key(key));
            }
            assert_eq!(b.address(), expected);
            assert!(!b.editing());
            b.loading();
            assert_eq!(b.page().title(), "Carregando");
        }
        assert!(!b.go("a.test/\r\n"));
        assert!(!b.go(&format!("a.test/{}", "x".repeat(114))));
        assert_eq!(b.url(), "http://10.0.2.90:8080/");
    }

    #[test]
    fn barra_mostra_a_mesma_acao_de_enter() {
        for text in ["música", "  previsão do tempo  ", "ajuda exemplo.org"] {
            assert!(is_search(text));
            assert!(destination(text)
                .unwrap()
                .text()
                .starts_with("https://duckduckgo.com/?q="));
        }
        for text in [
            "",
            " ",
            "a\nb",
            "LOCALHOST",
            "teste.org",
            "seven://ajuda",
            "a@b",
            "a/b",
        ] {
            assert!(!is_search(text));
        }
    }

    #[test]
    fn redirecionamento_substitui_uma_entrada() {
        let mut b = Browser::default();
        b.go("http://exemplo.org");
        b.go("seven://atalhos");
        assert!(b.back());
        for (location, expected) in [
            ("inicio.html", "http://exemplo.org/inicio.html"),
            ("https://site.br/a/b/c?x=1#i", "https://site.br/a/b/c?x=1#i"),
            ("#fim", "https://site.br/a/b/c?x=1#fim"),
            ("?y=2", "https://site.br/a/b/c?y=2"),
            ("./d/../e", "https://site.br/a/b/e"),
            ("../", "https://site.br/a/"),
            ("../../../x?q=../a", "https://site.br/x?q=../a"),
            ("/f//g", "https://site.br/f//g"),
            ("//[::1]:443/t", "https://[::1]:443/t"),
            ("HTTPS://novo.test/a/./b/..", "https://novo.test/a/"),
        ] {
            assert_eq!(b.redirect(location), Ok(()));
            assert_eq!(b.url(), expected);
            assert_eq!(b.page().title(), "Carregando");
        }
        assert!(b.back());
        assert_eq!(b.url(), HOME);
        assert!(b.forward());
        assert_eq!(b.url(), "https://novo.test/a/");
        assert!(b.forward());
        assert_eq!(b.url(), "seven://atalhos");
    }

    #[test]
    fn destinos_recusados_preservam_o_conteudo() {
        let mut b = Browser::default();
        assert!(b.redirect("https://a.test/").is_err());
        b.go("https://exemplo.test/guia");
        b.receive_html("<h1>Origem</h1>");
        for bad in [
            "",
            "http://site.br/",
            "HtTp://site.br/",
            "file:///a.html",
            "arquivo:///a.html",
            "orbit://inicio",
            "data:text/html,oi",
            "javascript:alert(1)",
            "//user@outra.org/x",
            "///ab",
            "//",
            "/%0a/../x",
            "a b",
            "x\r\nContent-Length: 1",
            "/\\servidor",
            &"x".repeat(128),
        ] {
            assert!(b.redirect(bad).is_err(), "{bad}");
            assert_eq!(b.url(), "https://exemplo.test/guia");
            assert_eq!(b.page().title(), "Origem");
        }
    }

    #[test]
    fn pagina_externa_com_links_sem_acesso_a_arquivos() {
        let mut b = Browser::default();
        b.go("exemplo.test/guia/parte/a");
        b.receive_html(
            r#"<html><head><title>Guia</title></head><body>
            <h1>Documentação</h1>
            <a href="file:///ola.html">Arquivo</a>
            <a href="ARQUIVO:///ola.html">Outro arquivo</a>
            <a href="f&#105;le&#58;///ola.html">Arquivo codificado</a>
            <a href="seven://ajuda">Interno</a>
            <a href="http://site.test">HTTP</a>
            <a href="javascript:alert(1)">Script</a>
            <a href="../texto.html?a=1&amp;b=2">Texto</a>
            <a href="/indice">Índice</a>
            <a href="//outra.org/p">Outro site</a></body></html>"#,
        );
        assert_eq!(b.page().title(), "Guia");
        assert_eq!(b.page().count, 3);
        assert!(b.page().rows()[1..7].iter().all(|r| r.kind == Kind::Text));
        assert_eq!(b.page().links[1].text(), "https://exemplo.test/indice");
        assert_eq!(b.page().links[2].text(), "https://outra.org/p");
        assert!(b.follow(0));
        assert_eq!(b.url(), "https://exemplo.test/guia/texto.html?a=1&b=2");
        assert!(b.pending_file().is_none());
        assert!(b.back());
        assert_eq!(b.url(), "https://exemplo.test/guia/parte/a");
    }

    #[test]
    fn resposta_externa_e_erro_literal() {
        let mut b = Browser::default();
        b.go("http://10.0.2.90:8080/");
        b.loading();
        b.receive_html(
            r#"<!doctype html><html lang="pt-BR"><head><meta charset="utf-8">
            <title>Biblioteca local</title></head><body>
            <h1>Leitura em rede</h1><p>Esta página veio pela rede local.</p>
            <a href="http://10.0.2.90:8080/">Ler novamente</a></body></html>"#,
        );
        assert_eq!(b.page().title(), "Biblioteca local");
        assert_eq!(b.page().rows().len(), 3);
        assert_eq!(b.page().rows()[0].kind, Kind::Heading);
        assert_eq!(
            b.page().rows()[1].text(),
            "Esta página veio pela rede local."
        );
        assert_eq!(b.page().rows()[2].kind, Kind::Link(0));
        b.show_error("<a href='file:///x.html'>&amp;</a>\x1b");
        assert_eq!(b.page().title(), "Erro de navegação");
        assert_eq!(
            b.page().rows()[1].text(),
            "<a href='file:///x.html'>&amp;</a>?"
        );
        assert!(!b.follow(0));
        b.show_error(&"á".repeat(500));
        assert!(b
            .page()
            .rows()
            .iter()
            .all(|r| r.text().chars().count() <= COLUMNS));
        b.receive_html(&format!("<style>{}</style><p>Oi</p>", " ".repeat(MAX_HTML)));
        assert_eq!(b.page().rows()[0].text(), "Oi");
        assert_eq!(b.page().title(), "Página sem título");
        b.receive_html(&" ".repeat(MAX_RESPONSE + 1));
        assert_eq!(b.page().title(), "Erro de navegação");
        b.go("file:///arquivo.html");
        b.loading();
        b.receive_html("<p>Atrasado</p>");
        b.show_error("Atrasado");
        assert_eq!(b.pending_file(), Some("/arquivo.html"));
        assert!(b.page().rows().is_empty());
    }

    #[test]
    fn edicao_latina_limites_e_cancelamento() {
        let mut b = Browser::default();
        assert!(!b.key(b'a'));
        b.focus();
        assert!(b.editing() && !b.selected());
        assert_eq!((b.address(), b.cursor()), ("", 0));
        assert!(b.key(0xe7));
        assert!(!b.selected());
        assert_eq!(b.address(), "ç");
        assert!(b.key(8));
        assert_eq!(b.address(), "");
        for _ in 0..140 {
            b.key(b'a');
        }
        assert_eq!(b.address().len(), 128);
        assert!(b.key(27));
        assert_eq!(b.address(), HOME);
        assert!(!b.editing() && !b.can_back());
        b.focus();
        for &key in b"seven://atalhos\r" {
            assert!(b.key(key));
        }
        assert_eq!(b.page().title(), "Atalhos");
        assert!(!b.editing());
        b.focus();
        b.key(127);
        assert_eq!(b.address(), "");
        b.key(10);
        assert_eq!(b.address(), "seven://atalhos");
        assert!(!b.go(&"a".repeat(129)));
    }

    #[test]
    fn foco_das_paginas_iniciais_e_selecao_do_endereco() {
        let mut b = Browser::default();
        for url in [HOME, "seven://inicio", "orbit://nova"] {
            assert!(b.go(url));
            b.focus();
            assert!(b.editing() && !b.selected());
            assert_eq!((b.address(), b.cursor()), ("", 0));
            assert!(b.key(0x8c));
            assert!(!b.selected());
            assert!(b.key(27));
            assert_eq!(b.address(), url);
        }
        let url = "seven://privacidade";
        assert!(b.go(url));
        b.focus();
        assert!(b.selected());
        assert!(b.key(0x86));
        assert_eq!((b.cursor(), b.selected()), (0, false));
        assert!(b.key(0x8c));
        assert!(b.selected());
        assert!(b.key(0x87));
        assert_eq!((b.cursor(), b.selected()), (url.len(), false));
        assert_eq!(b.address(), url);
        b.focus();
        assert!(b.key(0x8b));
        assert_eq!((b.address(), b.cursor()), ("", 0));
        assert!(b.key(27));
        assert_eq!(b.address(), url);
    }

    #[test]
    fn cursor_apaga_e_insere_caracteres_utf8_inteiros() {
        let mut b = Browser::default();
        assert!(b.review_text("ação"));
        assert_eq!(b.cursor(), "ação".len());
        b.caret(2); // segundo byte de ç
        assert_eq!(b.cursor(), 1);
        assert!(b.key(0x87));
        assert_eq!(b.cursor(), "aç".len());
        assert!(b.key(0x8b));
        assert_eq!((b.address(), b.cursor()), ("aço", 3));
        assert!(b.key(8));
        assert_eq!((b.address(), b.cursor()), ("ao", 1));
        assert!(b.key(0xe7) && b.key(0xe3));
        assert_eq!((b.address(), b.cursor()), ("ação", 5));
        assert!(b.key(0x86));
        assert_eq!(b.cursor(), 3);
        assert!(b.key(0x89) && b.key(0x86) && b.key(8));
        assert_eq!((b.address(), b.cursor()), ("ação", 0));
        assert!(b.key(0x8a) && b.key(0x87) && b.key(0x8b));
        assert_eq!((b.address(), b.cursor()), ("ação", 6));
        assert!(b.key(0x8c) && b.key(b'x'));
        assert_eq!((b.address(), b.cursor()), ("x", 1));
        assert!(b.review_text("a🧭€b"));
        b.caret(4);
        assert_eq!(b.cursor(), 1);
        assert!(b.key(0x87));
        assert_eq!(b.cursor(), 5);
        assert!(b.key(0x8b) && b.key(8));
        assert_eq!((b.address(), b.cursor()), ("ab", 1));
        assert_eq!(b.url(), HOME);
        b.blur();
        b.caret(usize::MAX);
        assert_eq!((b.address(), b.cursor()), ("", 0));
    }

    #[test]
    fn insercao_sem_espaco_preserva_cursor_e_sufixo() {
        let mut b = Browser::default();
        b.focus();
        for _ in 0..127 {
            assert!(b.key(b'a'));
        }
        b.caret(1);
        assert!(!b.key(0xe3));
        assert_eq!(b.cursor(), 1);
        assert_eq!(b.address(), "a".repeat(127));
        assert!(b.key(b'b'));
        assert_eq!(b.address(), format!("ab{}", "a".repeat(126)));
        assert!(!b.key(b'c'));
        assert_eq!(b.cursor(), 2);
        b.caret(usize::MAX);
        assert_eq!(b.cursor(), 128);
        assert!(b.key(0x8c) && b.key(8));
        assert_eq!((b.address(), b.cursor()), ("", 0));
    }

    #[test]
    fn html_com_entidades_e_links_relativos() {
        let mut b = local(
            r#"<!doctype html><HTML>
            <HEAD><TITLE> Guia &amp;   dicas </TITLE><style>a {color: red}</style></HEAD>
            <body><!-- comentários não viram texto -->
            <h2>Ol&#225;!</h2><p>Cora&ccedil;&atilde;o de <b>cafe</b>teria</p>
            <A title='1 > 0' HREF = "b.htm"><strong>Próxima</strong></A>
            <a href=/c.HTML>Raiz</a>
            <a href="https://exemplo.test/?a=1&amp;b=2">Site</a>
            </body></HTML>"#,
        );
        assert_eq!(b.page().title(), "Guia & dicas");
        assert_eq!(b.page().rows().len(), 5);
        assert_eq!(b.page().rows()[0].kind, Kind::Heading);
        assert_eq!(b.page().rows()[0].text(), "Olá!");
        assert_eq!(b.page().rows()[1].text(), "Coração de cafeteria");
        assert_eq!(b.page().rows()[2].kind, Kind::Link(0));
        assert_eq!(b.page().links[1].text(), "file:///c.HTML");
        assert_eq!(b.page().links[2].text(), "https://exemplo.test/?a=1&b=2");
        assert!(b.follow(0));
        assert_eq!(b.pending_file(), Some("/pasta/b.htm"));
        b.supply_file(None);
        assert_eq!(b.page().title(), "Arquivo não encontrado");
        assert!(b.back());
        assert_eq!(b.pending_file(), Some("/pasta/a.html"));
        b.supply_file(Some("<h1>Revisão</h1>"));
        assert_eq!(b.page().title(), "Revisão");
        b.reload();
        b.supply_file(Some("Texto avulso"));
        assert_eq!(b.page().rows()[0].text(), "Texto avulso");
    }

    #[test]
    fn sem_navegacao_automatica_ou_execucao_de_conteudo() {
        let mut b = local(
            r#"<script>if (x < y) { location = "file:///outro.html"; }</script>
            <img src="https://exemplo.test/"><meta http-equiv="refresh" content="0">
            <a href="javascript:alert(1)">Texto</a>
            <a href="data:text/html,t">Outro</a>
            <iframe src="arquivo:///outra.html">Oculto</iframe>"#,
        );
        assert!(!b.follow(0));
        assert_eq!(b.page().rows().len(), 2);
        assert_eq!(b.page().rows()[0].kind, Kind::Text);
        for url in [
            "https://",
            "file://servidor/x.html",
            "file:////x.html",
            "file:///../x.html",
            "file:///x.exe",
            "arquivo:///sub/../x.htm",
            "arquivo:///a.html?b=1",
            "data:,oi",
        ] {
            assert!(b.go(url));
            assert!(b.pending_file().is_none());
            assert_eq!(b.page().title(), "Endereço inválido");
        }
        b.go("file:///x.html");
        b.home();
        b.supply_file(Some("<h1>Atrasado</h1>"));
        assert_eq!(b.page().title(), "Início");
    }

    #[test]
    fn linhas_palavras_e_limites_de_memoria() {
        let text = "á".repeat(50 * 24);
        let b = local(&text);
        assert_eq!(b.page().rows().len(), 24);
        assert!(b
            .page()
            .rows()
            .iter()
            .all(|r| r.text().chars().count() == 50));
        assert!(core::mem::size_of::<Browser>() < 6 * 1024);
        for invalid in [
            text + "a",
            " ".repeat(MAX_HTML + 1),
            "<a href='orbit://inicio'>Início</a>".repeat(LINKS + 1),
            "<p>aberto<script>".to_string(),
            "\0".to_string(),
        ] {
            let mut b = local(&invalid);
            assert_eq!(b.page().title(), "Não foi possível abrir a página");
            assert!(b.follow(0));
            assert_eq!(b.url(), "seven://ajuda");
        }
    }

    #[test]
    fn prefixos_truncados_nao_expoem_controles() {
        let html = "<!-- teste --><title>ação</title><p>&#x1b; &#10; “á”</p>\
                    <a title='>' href='file:///p.html'>página</a><script>1</script>";
        for (n, _) in html.char_indices() {
            let b = local(&html[..n]);
            for row in b.page().rows() {
                assert!(!row.text().chars().any(char::is_control));
                assert!(row.text().chars().count() <= COLUMNS);
            }
        }
    }
}
