//! Leitura offline de HTML recebido pelo Orbit, separada por espaço.
//! Até seis abas e quatro cópias de 16 KiB em cada um dos cinco espaços
//! ocupam no máximo 800 KiB de texto HTML. O sistema de arquivos do
//! Terminal aceita apenas 120 bytes por arquivo e não recebe essas páginas.
#![forbid(unsafe_code)]

use crate::browser::Browser;
use alloc::{string::String, vec::Vec};
use core::fmt::Write;

const LIMIT: usize = 4;
const MAX_BYTES: usize = 16 * 1024;
const MEMORY: &str = "Sem memória para guardar a página.";
const BIG_PAGE: &str = "O download de HTML aceita até 16 KiB.";
pub(crate) const PREFIX: &str = "orbit://salvas/";

fn copy(text: &str) -> Result<String, &'static str> {
    let mut buf = String::new();
    buf.try_reserve_exact(text.len()).map_err(|_| MEMORY)?;
    buf.push_str(text);
    Ok(buf)
}

#[derive(Default)]
pub(crate) struct DownloadSource(Option<Result<String, &'static str>>);

impl DownloadSource {
    pub(crate) fn received(body: &str) -> Self {
        Self(Some(if body.len() > MAX_BYTES {
            Err(BIG_PAGE)
        } else {
            copy(body)
        }))
    }
    pub(crate) fn is_received(&self) -> bool {
        self.0.is_some()
    }
    pub(crate) fn html(&self) -> Result<&str, &'static str> {
        self.0
            .as_ref()
            .ok_or("Primeiro abra uma página da internet.")?
            .as_deref()
            .map_err(|&e| e)
    }
}

struct Saved {
    address: String,
    origin: String,
    html: String,
}

#[derive(Default)]
pub struct Downloads {
    pages: Vec<Saved>,
    last_id: u32,
}

impl Downloads {
    pub fn len(&self) -> usize {
        self.pages.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }
    /// A lista mostra a origem da página, nunca um título fornecido pelo site.
    pub fn url(&self, index: usize) -> Option<&str> {
        self.pages.get(index).map(|p| p.origin.as_str())
    }
    /// Apenas um clique explícito guarda o HTML. Erros, páginas internas e
    /// respostas rejeitadas não têm fonte disponível e não ocupam uma vaga.
    pub fn save(&mut self, browser: &Browser) -> Result<(), &'static str> {
        let html = browser.download_source()?;
        let url = browser.url();
        if self.pages.iter().any(|p| p.origin == url && p.html == html) {
            return Err("Esta cópia já está nos downloads.");
        }
        if self.len() >= LIMIT {
            return Err("Limpe os downloads para salvar outra página.");
        }
        let next = self.last_id.checked_add(1).ok_or("Reinicie a sessão.")?;
        let mut address = String::new();
        address
            .try_reserve_exact(PREFIX.len() + 10)
            .map_err(|_| MEMORY)?;
        write!(address, "{PREFIX}{next}").map_err(|_| MEMORY)?;
        let record = Saved {
            address,
            origin: copy(url)?,
            html: copy(html)?,
        };
        self.pages.try_reserve_exact(1).map_err(|_| MEMORY)?;
        self.pages.push(record);
        self.last_id = next;
        Ok(())
    }
    pub fn open(&self, index: usize, browser: &mut Browser) -> bool {
        self.pages
            .get(index)
            .is_some_and(|p| browser.go(&p.address) && browser.supply_download(&p.origin, &p.html))
    }
    /// Usado após Voltar, Avançar, Recarregar e entrada de endereço.
    pub fn restore(&self, browser: &mut Browser) -> bool {
        if self.is_empty() || !browser.url().starts_with(PREFIX) {
            return false;
        }
        let entry = self.pages.iter().find(|p| p.address == browser.url());
        entry.is_some_and(|p| browser.supply_download(&p.origin, &p.html))
    }
    pub fn clear(&mut self) {
        // Não reutilizar os endereços que podem continuar no histórico.
        self.pages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{browser::Kind, http::parse_url};

    #[test]
    fn conserva_html_links_e_restricoes_sem_pedir_rede() {
        let mut downloads = Downloads::default();
        let mut b = Browser::default();
        let url = "https://estante.test/guias/parte/um";
        let html = r#"<title>Página de teste</title><h1>Revisão</h1>
            <a href="arquivo:///senha.html">Privado</a>
            <a href="f&#105;le&#58;///senha.html">Arquivo</a>
            <a href="orbit://salvas/2">Cópia</a>
            <a href="seven://ajuda">Interno</a>
            <a href="http://estante.test">Inseguro</a>
            <a href="../dois?a=1&amp;b=2">Seguir</a>"#;
        assert!(b.go(url));
        b.receive_html(html);
        assert_eq!(downloads.save(&b), Ok(()));
        assert_eq!(downloads.pages[0].html, html);
        assert_eq!(downloads.url(0), Some(url));
        assert!(downloads.save(&b).is_err());
        assert_eq!(downloads.len(), 1);
        // Fechar a janela não perde a cópia retida no mesmo espaço.
        let mut b = Browser::default();
        assert!(downloads.open(0, &mut b));
        assert!(b.url().starts_with(PREFIX));
        assert!(parse_url(b.url()).is_err());
        assert!(b.pending_file().is_none());
        assert_eq!(b.page().title(), "Página de teste");
        assert_eq!(b.page().rows()[0].text(), "Revisão");
        assert!(b.page().rows()[1..6].iter().all(|r| r.kind == Kind::Text));
        assert_eq!(b.page().rows()[6].kind, Kind::Link(0));
        b.receive_html("<h1>Resposta atrasada</h1>");
        assert_eq!(b.page().title(), "Página de teste");
        assert!(downloads.save(&b).is_err());
        assert!(b.follow(0));
        assert_eq!(b.url(), "https://estante.test/guias/dois?a=1&b=2");
        assert!(!downloads.restore(&mut b));
        assert!(b.back() && downloads.restore(&mut b));
        assert!(b.reload() && downloads.restore(&mut b));
        assert!(b.back() && !downloads.restore(&mut b));
        assert!(b.forward() && downloads.restore(&mut b));
        assert_eq!(b.page().title(), "Página de teste");
    }

    #[test]
    fn somente_respostas_aceitas_e_inteiras_ficam_disponiveis() {
        let mut b = Browser::default();
        let mut copies = Downloads::default();
        assert!(copies.save(&b).is_err());
        b.go("arquivo:///privado.html");
        b.supply_file(Some("<p>Particular</p>"));
        assert!(copies.save(&b).is_err());
        b.go("https://teste.org/");
        assert!(copies.save(&b).is_err());
        b.receive_html("<p>Pronto</p>");
        b.loading();
        assert!(copies.save(&b).is_err());
        b.receive_html("<p>Pronto</p>");
        b.redirect("nova").unwrap();
        assert!(copies.save(&b).is_err());
        b.receive_html("<p>Pronto</p>");
        b.show_error("Site indisponível");
        assert!(copies.save(&b).is_err());
        b.receive_html("<p>Pronto</p>");
        b.receive_html("<script>");
        assert!(copies.save(&b).is_err());
        let page = " ".repeat(MAX_BYTES + 1 - "olá".len()) + "olá";
        b.receive_html(&page);
        assert_eq!(b.page().rows()[0].text(), "olá");
        assert_eq!(copies.save(&b), Err(BIG_PAGE));
        assert!(copies.is_empty());
        b.receive_html(&page[1..]);
        assert_eq!(copies.save(&b), Ok(()));
        assert_eq!(copies.pages[0].html.len(), MAX_BYTES);
        assert_eq!(copies.url(0), Some("https://teste.org/nova"));
        b.reload();
        assert!(copies.save(&b).is_err());
    }

    #[test]
    fn limite_nao_substitui_entradas_e_limpeza_invalida_enderecos() {
        let mut b = Browser::default();
        let mut copies = Downloads::default();
        b.go("http://teste.org/");
        for v in 0..LIMIT {
            b.receive_html(&format!("<h1>Versão {v}</h1>"));
            copies.save(&b).unwrap();
        }
        b.receive_html("<h1>Nova versão</h1>");
        assert!(copies.save(&b).is_err());
        assert!(!copies.open(LIMIT, &mut b));
        assert_eq!(b.url(), "http://teste.org/");
        assert!(copies.open(0, &mut b));
        assert_eq!(b.page().title(), "Versão 0");
        let old = String::from(b.url());
        assert!(b.reload());
        assert!(!Downloads::default().restore(&mut b));
        assert!(copies.restore(&mut b));
        copies.clear();
        assert!(copies.is_empty());
        assert!(b.back());
        b.receive_html("<h1>Nova versão</h1>");
        copies.save(&b).unwrap();
        assert!(b.forward());
        assert_eq!(b.url(), old);
        assert!(!copies.restore(&mut b));
        assert_eq!(b.page().title(), "Cópia indisponível neste espaço");
        assert!(copies.open(0, &mut b));
        assert_ne!(b.url(), old);
        assert_eq!(b.page().title(), "Nova versão");
    }
}
