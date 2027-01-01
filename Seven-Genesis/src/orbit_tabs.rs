//! Início é uma superfície permanente da janela. Só páginas ocupam abas.
//! A página em primeiro plano fica com o leitor e a rede da janela.
#![forbid(unsafe_code)]

extern crate alloc;
use self::alloc::vec::Vec;
use crate::browser::Browser;
use core::mem;

pub const LIMIT: usize = 6;
const FULL: &str = "Feche uma das seis abas antes de abrir outra.";
const UNKNOWN: &str = "Aba inexistente";

#[derive(Default)]
struct Saved {
    browser: Browser,
    scroll: usize,
    tls: Option<bool>,
}

struct Slot {
    opener: Option<usize>,
    // Apenas o item ativo fica sem cópia na lista.
    saved: Option<Saved>,
}

#[derive(Default)]
pub struct Tabs {
    active: Option<usize>,
    slots: Vec<Slot>,
}

impl Tabs {
    pub fn len(&self) -> usize {
        self.slots.len()
    }
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
    pub fn index(&self) -> Option<usize> {
        self.active
    }
    pub fn cycle(&self, reverse: bool) -> Option<usize> {
        let n = self.len();
        if n == 0 {
            return None;
        }
        Some(match (self.active, reverse) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        })
    }
    pub fn page<'a>(&'a self, b: &'a Browser, i: usize) -> Option<&'a Browser> {
        let slot = self.slots.get(i)?;
        if self.active == Some(i) {
            Some(b)
        } else {
            slot.saved.as_ref().map(|s| &s.browser)
        }
    }
    pub fn title<'a>(&'a self, b: &'a Browser, i: usize) -> &'a str {
        let Some(page) = self.page(b, i) else {
            return "";
        };
        let title = page.page().title();
        if title.is_empty() {
            page.url()
        } else {
            title
        }
    }

    fn reserve(&mut self) -> Result<(), &'static str> {
        if self.len() == LIMIT {
            return Err(FULL);
        }
        self.slots
            .try_reserve_exact(1)
            .map_err(|_| "Sem memória para outra aba")
    }

    // Só cadastrar após uma navegação efetiva, antes de qualquer acesso à rede.
    pub fn navigated(&mut self, b: &Browser) -> Result<(), &'static str> {
        if b.is_home() {
            // Voltar até o início da navegação deixa Avançar disponível no leitor.
            if let Some(i) = self.active.take() {
                self.remove(i);
            }
        } else if self.active.is_none() {
            self.reserve()?;
            self.active = Some(self.len());
            self.slots.push(Slot {
                opener: None,
                saved: None,
            });
        }
        Ok(())
    }

    fn swap_page(
        &mut self,
        b: &mut Browser,
        scroll: &mut usize,
        tls: &mut Option<bool>,
        dest: Option<usize>,
        mut page: Saved,
    ) {
        mem::swap(b, &mut page.browser);
        mem::swap(scroll, &mut page.scroll);
        mem::swap(tls, &mut page.tls);
        if let Some(old) = self.active {
            self.slots[old].saved = Some(page);
        }
        self.active = dest;
    }

    pub fn home(&mut self, b: &mut Browser, scroll: &mut usize, tls: &mut Option<bool>) {
        if self.active.is_some() {
            self.swap_page(b, scroll, tls, None, Saved::default());
        } else {
            b.blur();
        }
    }

    pub fn select(
        &mut self,
        b: &mut Browser,
        scroll: &mut usize,
        tls: &mut Option<bool>,
        i: usize,
    ) -> Result<(), &'static str> {
        if self.active == Some(i) {
            return Ok(());
        }
        let next = self
            .slots
            .get_mut(i)
            .and_then(|s| s.saved.take())
            .ok_or(UNKNOWN)?;
        self.swap_page(b, scroll, tls, Some(i), next);
        Ok(())
    }

    pub fn new_tab(
        &mut self,
        b: &mut Browser,
        scroll: &mut usize,
        tls: &mut Option<bool>,
    ) -> Result<(), &'static str> {
        self.reserve()?;
        let i = self.len();
        self.slots.push(Slot {
            opener: self.active,
            saved: None,
        });
        let mut page = Saved::default();
        page.browser.go("orbit://nova");
        page.browser.focus();
        page.browser.key(8);
        self.swap_page(b, scroll, tls, Some(i), page);
        Ok(())
    }

    fn remove(&mut self, i: usize) {
        let origin = self.slots.remove(i).opener;
        for s in &mut self.slots {
            if s.opener == Some(i) {
                s.opener = origin
            }
            if let Some(parent) = &mut s.opener {
                if *parent > i {
                    *parent -= 1
                }
            }
        }
        if let Some(a) = &mut self.active {
            if *a > i {
                *a -= 1
            }
        }
    }

    pub fn close(
        &mut self,
        b: &mut Browser,
        scroll: &mut usize,
        tls: &mut Option<bool>,
        i: usize,
    ) -> Result<(), &'static str> {
        let origin = self.slots.get(i).ok_or(UNKNOWN)?.opener;
        if self.active == Some(i) {
            if self.len() == 1 {
                self.home(b, scroll, tls);
            } else {
                let neighbor = if i + 1 < self.len() { i + 1 } else { i - 1 };
                self.select(b, scroll, tls, origin.unwrap_or(neighbor))?;
            }
        }
        self.remove(i);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nenhum_site_inicial_nem_aba_fantasma() {
        let (mut t, mut b, mut scroll, mut tls) = (Tabs::default(), Browser::default(), 0, None);
        assert!(t.is_empty() && t.index().is_none() && b.is_home());
        assert_eq!(t.slots.capacity(), 0);
        assert_eq!(t.cycle(false), None);
        assert_eq!(t.cycle(true), None);
        assert!(t.close(&mut b, &mut scroll, &mut tls, 0).is_err());
        t.new_tab(&mut b, &mut scroll, &mut tls).unwrap();
        assert!(b.editing() && b.address().is_empty() && !b.is_home());
        assert_eq!(t.title(&b, 0), "Nova aba");
        t.close(&mut b, &mut scroll, &mut tls, 0).unwrap();
        assert!(t.is_empty() && b.is_home());
    }

    #[test]
    fn casinha_preserva_documento_rolagem_historico_e_tls() {
        let (mut t, mut b, mut scroll, mut tls) =
            (Tabs::default(), Browser::default(), 9, Some(true));
        b.go("https://exemplo.test/guia");
        b.receive_html("<title>Guia</title><p>Leitura completa</p>");
        t.navigated(&b).unwrap();
        b.focus();
        b.key(b'z');
        for _ in 0..2 {
            t.home(&mut b, &mut scroll, &mut tls);
        }
        assert!(b.is_home() && !b.can_back());
        assert_eq!((t.len(), t.index(), scroll, tls), (1, None, 0, None));
        assert_eq!(t.title(&b, 0), "Guia");
        b.go("seven://privacidade");
        t.navigated(&b).unwrap();
        assert_eq!((t.len(), t.index()), (2, Some(1)));
        t.select(&mut b, &mut scroll, &mut tls, 0).unwrap();
        assert_eq!((scroll, tls), (9, Some(true)));
        assert_eq!(b.page().rows()[0].text(), "Leitura completa");
        assert_eq!(b.address(), "z");
        assert!(b.can_back() && b.editing());
        assert_eq!(t.title(&b, 1), "Privacidade");
        assert_eq!(t.cycle(true), Some(1));
        t.home(&mut b, &mut scroll, &mut tls);
        assert_eq!((t.cycle(true), t.cycle(false)), (Some(1), Some(0)));
        t.close(&mut b, &mut scroll, &mut tls, 0).unwrap();
        assert!(b.is_home() && t.index().is_none());
        assert_eq!(t.title(&b, 0), "Privacidade");
    }

    #[test]
    fn voltar_e_avancar_sem_registrar_o_inicio_como_aba() {
        let (mut t, mut b) = (Tabs::default(), Browser::default());
        b.go("seven://ajuda");
        t.navigated(&b).unwrap();
        assert!(b.back());
        t.navigated(&b).unwrap();
        assert!(b.is_home() && t.is_empty() && b.can_forward());
        assert!(b.forward());
        t.navigated(&b).unwrap();
        assert_eq!(t.title(&b, 0), "Ajuda");
    }

    #[test]
    fn fechar_intermediarias_preserva_origem_e_indices() {
        let (mut t, mut b, mut s, mut tls) = (Tabs::default(), Browser::default(), 0, None);
        for _ in 0..4 {
            t.new_tab(&mut b, &mut s, &mut tls).unwrap();
        }
        t.close(&mut b, &mut s, &mut tls, 2).unwrap();
        t.close(&mut b, &mut s, &mut tls, 0).unwrap();
        assert_eq!(t.index(), Some(1));
        t.close(&mut b, &mut s, &mut tls, 1).unwrap();
        assert_eq!(t.index(), Some(0));
    }

    #[test]
    fn seis_abas_mais_a_casinha_e_limites_seguros() {
        let (mut t, mut b, mut s, mut tls) = (Tabs::default(), Browser::default(), 0, None);
        for _ in 0..LIMIT {
            t.new_tab(&mut b, &mut s, &mut tls).unwrap();
        }
        for i in [LIMIT, usize::MAX] {
            assert!(t.select(&mut b, &mut s, &mut tls, i).is_err());
            assert!(t.close(&mut b, &mut s, &mut tls, i).is_err());
            assert_eq!(t.title(&b, i), "");
        }
        assert!(t.new_tab(&mut b, &mut s, &mut tls).is_err());
        t.home(&mut b, &mut s, &mut tls);
        assert!(b.is_home() && t.index().is_none());
        assert_eq!(t.len(), LIMIT);
        b.go("seven://ajuda");
        assert!(t.navigated(&b).is_err());
        t.select(&mut b, &mut s, &mut tls, 0).unwrap();
        assert_eq!(b.url(), "orbit://nova");
    }
}
