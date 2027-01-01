//! Janelas independentes de aplicativos da web. Cada espaço tem até quatro.
//! O transporte do protótipo atende uma resposta por vez, identificando o dono.
#![forbid(unsafe_code)]
use super::*;
use crate::browser::Browser;
use alloc::{boxed::Box, string::String};

pub(super) struct Site {
    pub origin: String,
    pub page: Browser,
    pub offset: usize,
    pub trust: Option<bool>,
    #[cfg(not(test))]
    pub waiting: bool,
}

pub(super) fn host(url: &str) -> &str {
    crate::http::parse_url(url).map_or("Site", |a| a.host)
}
impl Site {
    fn new(url: &str) -> Self {
        let mut page = Browser::default();
        page.go(url);
        Self {
            origin: url.into(),
            page,
            offset: 0,
            trust: None,
            #[cfg(not(test))]
            waiting: false,
        }
    }
    pub fn inside(&self) -> bool {
        if let (Ok(a), Ok(b)) = (
            crate::http::parse_url(&self.origin),
            crate::http::parse_url(self.page.url()),
        ) {
            return a.host.eq_ignore_ascii_case(b.host) && a.port == b.port && a.tls == b.tls;
        }
        false
    }
}
impl Utilities {
    pub(super) fn find_site(&self, url: &str) -> Option<usize> {
        self.sites
            .iter()
            .position(|o| o.as_ref().is_some_and(|s| s.origin == url))
    }
}
impl Desktop {
    fn reserve_site(&mut self, url: &str) -> Option<usize> {
        let i = self.tools.sites.iter().position(Option::is_none)?;
        self.tools.sites[i] = Some(Box::new(Site::new(url)));
        Some(i)
    }
    pub(super) fn launch_site(&mut self, index: usize, sys: &System) {
        let Some(url) = self.user.sites().get(index).cloned() else {
            return;
        };
        let existing = self.tools.find_site(&url);
        let Some(i) = existing.or_else(|| self.reserve_site(&url)) else {
            return;
        };
        self.open(ws::SITES[i], sys);
        if existing.is_none() {
            self.fetch_site(i);
        }
        crate::log!("ORBIT app aberto");
    }
    pub(super) fn forget_site(&mut self, url: &str) {
        if let Some(i) = self.tools.find_site(url) {
            self.drop_site(i);
            self.windows.command(ws::SITES[i], Control::Close);
        }
        for paused in &mut self.paused {
            paused.forget_site(url);
        }
    }
    pub(super) fn drop_site(&mut self, i: usize) {
        #[cfg(not(test))]
        if self.owner == Some(i) {
            if let Some(net) = self.network.as_mut() {
                net.cancel();
            }
            self.owner = None;
        }
        self.tools.sites[i] = None;
    }
    pub(super) fn fetch_site(&mut self, i: usize) {
        let Some(site) = self.tools.sites[i].as_mut() else {
            return;
        };
        site.offset = 0;
        site.trust = None;
        #[cfg(not(test))]
        if let Some(net) = self.network.as_mut() {
            if self.owner == Some(i) {
                net.cancel();
                self.owner = None;
            }
            site.page.loading();
            site.waiting = true;
        }
    }
    #[cfg(not(test))]
    pub(super) fn poll_web(&mut self) -> bool {
        let Some(net) = self.network.as_mut() else {
            return false;
        };
        if let Some(dirty) = net.device_tick(&mut self.office) {
            return dirty;
        }
        if self.office.waiting {
            self.office.waiting = false;
            self.office.notice = "Operação interrompida";
        }
        if !net.busy() {
            self.owner = self
                .tools
                .sites
                .iter()
                .position(|s| s.as_ref().is_some_and(|v| v.waiting));
            if let Some(site) = self.owner.and_then(|i| self.tools.sites[i].as_mut()) {
                site.waiting = false;
                net.open(&mut site.page);
            }
        }
        if let Some(site) = self.owner.and_then(|i| self.tools.sites[i].as_mut()) {
            let repaint = net.poll(&mut site.page, &mut site.trust);
            if !net.busy() {
                self.owner = None;
            }
            repaint
        } else {
            net.poll(&mut self.tools.web, &mut self.tools.verified_tls)
        }
    }
    #[cfg(not(test))]
    pub(super) fn web_request(&mut self) {
        if let Some(net) = self.network.as_mut() {
            if let Some(site) = self.owner.take().and_then(|i| self.tools.sites[i].as_mut()) {
                // Um GET do site interrompido pelo usuário volta à fila.
                site.waiting = net.cancel();
            }
            net.open(&mut self.tools.web);
        }
    }
    pub(super) fn site_key(&mut self, i: usize, key: u8) -> bool {
        let Some(s) = self.tools.sites[i].as_mut() else {
            return false;
        };
        let update = match key {
            0x8d => s.page.reload(),
            8 | 0x86 if s.page.can_back() => s.page.back(),
            0x87 if s.page.can_forward() => s.page.forward(),
            0x84 => {
                s.offset = s.offset.saturating_sub(1);
                return true;
            }
            0x85 => {
                s.offset = (s.offset + 1).min(s.page.page().rows().len().saturating_sub(1));
                return true;
            }
            _ => false,
        };
        if update {
            self.fetch_site(i)
        }
        update
    }
    pub(super) fn site_tile(&self, i: usize) -> Rect {
        let rank = self.tools.sites[..i].iter().flatten().count() as i32;
        let width = self.bounds().0;
        let right_slots = ((width / 2 - 300) / 42).clamp(0, 4);
        let x = if rank < right_slots {
            width / 2 + 304 + rank * 42
        } else if rank < right_slots * 2 {
            width / 2 - 336 - (rank - right_slots) * 42
        } else {
            return Rect::default();
        };
        rect(x, self.dock_y() + 13, 32, 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duas_janelas_e_orbit_sem_compartilhar_historico_ou_foco() {
        let sys = System {
            board: &crate::apps::Board::default(),
            firmware: "UEFI",
            pool: 65536,
            virtio: false,
            edu: false,
        };
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        let a = "https://a.test/";
        let b = "https://b.test/";
        d.user.toggle_site(a).unwrap();
        d.user.toggle_site(b).unwrap();
        d.open(Navegador, &sys);
        d.tools.web.go("seven://ajuda");
        d.browser_ready();
        d.launch_site(0, &sys);
        d.launch_site(1, &sys);
        assert_eq!(d.windows.top(), Some(Site2));
        assert_eq!(d.tools.orbit.tabs.len(), 1);
        let s = d.tools.sites[0].as_mut().unwrap();
        s.page.go("https://a.test/info");
        assert!(s.inside());
        s.page.go("https://a.test:8443/fora");
        assert!(!s.inside());
        assert!(d.site_key(0, 8));
        d.launch_site(0, &sys);
        assert_eq!(
            d.tools.sites[0].as_ref().unwrap().page.url(),
            "https://a.test/info"
        );
        assert_eq!(d.windows.top(), Some(Site1));
        assert_eq!(d.menu(832, 725), Some(Site1));
        d.close(Site1, &sys);
        assert_eq!(d.windows.top(), Some(Site2));
        assert_eq!(d.tools.web.url(), "seven://ajuda");
        assert_eq!(d.tools.sites[1].as_ref().unwrap().page.url(), b);
        d.switch(1, &sys);
        d.forget_site(b);
        d.switch(0, &sys);
        assert_eq!(d.windows.top(), Some(Navegador));
        assert!(d.tools.find_site(b).is_none());
        d.search.push(b'b');
        d.search.push(b'.');
        assert_eq!(d.results(&sys)[0], Some(Item::Site(1)));
    }
}
