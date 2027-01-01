//! Apps de site do Orbit. O registro contém só o endereço aprovado pelo usuário.
//! O carregamento segue a mesma política do leitor. Nunca há execução no boot.
#![forbid(unsafe_code)]
use super::*;

impl OrbitLayout {
    pub(super) fn install_icon(self) -> Rect {
        self.button(7).offset(-31, 0)
    }
    fn dialog(self) -> Rect {
        rect(self.r.cx() - 222, self.r.y + (self.r.h - 246) / 2, 444, 246)
    }
    fn confirm_button(self, yes: bool) -> Rect {
        let d = self.dialog();
        rect(
            d.right() - if yes { 132 } else { 254 },
            d.bottom() - 53,
            112,
            36,
        )
    }
}

impl Desktop {
    pub(super) fn site_installed(&self) -> bool {
        self.user.sites().iter().any(|u| u == self.tools.web.url())
    }
    fn can_install(&self) -> bool {
        let t = &self.tools;
        let u = t.web.url();
        let mut rest = u;
        for _ in 0..3 {
            rest = &rest[fit(Small, rest, 388).len()..];
        }
        rest.is_empty()
            && Personal::valid_site(u)
            && crate::http::parse_url(u).is_ok_and(|a| t.verified_tls == Some(a.tls))
            && t.web.has_document()
    }
    pub(super) fn show_install_icon(&self, l: OrbitLayout) -> bool {
        l.address().w >= 260
            && !self.tools.web.editing()
            && self.can_install()
            && !self.site_installed()
    }
    fn manage_sites(&self) -> bool {
        self.tools.web.is_home() && !self.user.sites().is_empty()
    }
    pub(super) fn install_label(&self) -> &'static str {
        if self.site_installed() {
            "Desinstalar app"
        } else if self.manage_sites() {
            "Apps instalados"
        } else {
            "Instalar página como app"
        }
    }
    pub(super) fn remove_site(&mut self, i: usize) {
        if let Some(url) = self.user.sites().get(i) {
            self.tools.orbit.pending_site = Some((url.clone(), true));
            self.tools.orbit.panel = Menu::Install;
            crate::log!("ORBIT confirmar app");
        }
    }
    pub(super) fn offer_install(&mut self) {
        let url = self.tools.web.url();
        if self.manage_sites() {
            self.tools.orbit.panel = Menu::Apps;
        } else if self.site_installed() || self.can_install() {
            self.tools.orbit.pending_site = Some((String::from(url), self.site_installed()));
            self.tools.web.blur();
            self.tools.orbit.panel = Menu::Install;
            crate::log!("ORBIT confirmar app");
        } else if crate::http::parse_url(url).is_err() {
            self.tools.orbit.notice("Abra um site antes de instalar.");
        } else if !Personal::valid_site(url) {
            self.tools
                .orbit
                .notice("Use uma URL curta sem pesquisa ou fragmento.");
        } else {
            self.tools
                .orbit
                .notice("A página precisa carregar antes da instalação.");
        }
    }
    pub(in crate::desktop::surface::browser_ui) fn decide_install(&mut self, yes: bool) {
        if self.tools.orbit.panel != Menu::Install {
            return;
        }
        self.tools.orbit.panel = Menu::None;
        let Some((url, removing)) = self.tools.orbit.pending_site.take() else {
            return;
        };
        if !yes {
            return;
        }
        if removing != self.user.sites().contains(&url)
            || (!removing && (url != self.tools.web.url() || !self.can_install()))
        {
            self.tools.orbit.notice("A página mudou. Tente de novo.");
            return;
        }
        match self.user.toggle_site(&url) {
            Err(message) => self.tools.orbit.notice(message),
            Ok(()) if removing => {
                self.forget_site(&url);
                crate::log!("ORBIT app removido");
            }
            Ok(()) => {
                crate::log!("ORBIT app instalado");
            }
        }
    }
    pub(super) fn install_press(&mut self, l: OrbitLayout, pos: (i32, i32)) {
        if l.confirm_button(true).hit(pos) {
            self.decide_install(true);
        } else if l.confirm_button(false).hit(pos) || !l.dialog().hit(pos) {
            self.decide_install(false);
        }
    }
    pub(super) fn draw_install(&self, c: &mut Canvas, p: &Palette, l: OrbitLayout, on: bool) {
        let r = l.dialog();
        let Some((address, removing)) = self.tools.orbit.pending_site.as_ref() else {
            return;
        };
        let url = address.as_str();
        let removing = *removing;
        let Ok(addr) = crate::http::parse_url(url) else {
            return;
        };
        c.glass(l.r.inset(1), 18, 0x020a1a, 104);
        c.shadow(r, 19);
        c.flat(r, 19, p.edge);
        c.flat(r.inset(1), 18, p.pane);
        logo(c, Orbit, r.x + 18, r.y + 16, 48);
        c.text(
            r.x + 80,
            r.y + 16,
            Title,
            p.ink,
            if removing {
                "Desinstalar app?"
            } else {
                "Instalar página como app?"
            },
        );
        c.text(
            r.x + 80,
            r.y + 47,
            Small,
            p.sub,
            if removing {
                "O atalho sairá da área de trabalho."
            } else {
                "Adicionar à área de trabalho e à busca."
            },
        );
        c.flat(rect(r.x + 17, r.y + 79, r.w - 34, 77), 11, p.tile);
        let mut rest = url;
        for i in 0..3 {
            let piece = fit(Small, rest, r.w - 56);
            c.text(r.x + 28, r.y + 87 + 20 * i, Small, p.ink, piece);
            rest = &rest[piece.len()..];
        }
        let info = if removing {
            "A página atual continuará aberta."
        } else {
            match (addr.tls, self.user.writable()) {
                (true, true) => "HTTPS verificado · Salvar no perfil local",
                (true, false) => "HTTPS verificado · Somente nesta sessão",
                (false, true) => "HTTP sem proteção · Salvar no perfil local",
                (false, false) => "HTTP sem proteção · Somente nesta sessão",
            }
        };
        c.text(
            r.x + 22,
            r.y + 165,
            Small,
            if addr.tls || removing || self.user.contrast {
                p.sub
            } else if self.light() {
                0x893800
            } else {
                0xffbb70
            },
            info,
        );
        for yes in [false, true] {
            let q = l.confirm_button(yes);
            let hot = on && self.pointer && q.hit(self.position);
            let color = if yes { p.accent } else { p.tile };
            pill(
                c,
                q,
                if hot { mix(color, p.ink, 32) } else { color },
                if yes { p.on } else { p.ink },
                if !yes {
                    "Cancelar"
                } else if removing {
                    "Remover"
                } else {
                    "Instalar"
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remover_pela_casa_sem_conexao_e_recusar_confirmacao_obsoleta() {
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        let url = "https://example.org/";
        d.user.toggle_site(url).unwrap();
        assert_eq!(d.install_label(), "Apps instalados");
        d.offer_install();
        assert!(d.tools.orbit.panel == Menu::Apps);
        d.remove_site(0);
        d.decide_install(false);
        assert_eq!(d.user.sites().len(), 1);
        d.remove_site(0);
        d.decide_install(true);
        assert!(d.user.sites().is_empty() && d.tools.web.is_home());
        d.visit(url);
        d.tools.web.receive_html("<p>Origem");
        d.tools.verified_tls = Some(true);
        d.offer_install();
        d.tools.web.go("https://example.net/");
        d.tools.web.receive_html("<p>Outro destino");
        d.decide_install(true);
        assert!(d.user.sites().is_empty());
    }
    #[test]
    fn instalar_depende_de_pagina_recebida_e_confirmacao() {
        let mut d = Desktop::new(1024, 768, 600, Personal::default());
        d.offer_install();
        assert!(d.tools.orbit.panel == Menu::Message);
        d.visit("https://example.org/");
        d.offer_install();
        assert!(d.tools.orbit.panel == Menu::Message);
        d.tools.web.receive_html("<h1>Página de teste</h1>");
        d.tools.verified_tls = Some(false);
        d.offer_install();
        assert!(d.tools.orbit.panel == Menu::Message);
        d.tools.verified_tls = Some(true);
        d.offer_install();
        assert!(d.tools.orbit.panel == Menu::Install);
        d.decide_install(false);
        d.decide_install(true);
        assert!(d.user.sites().is_empty());
        d.offer_install();
        d.decide_install(true);
        assert!(d.site_installed());
        d.web_action(3);
        d.visit("seven://ajuda");
        d.change_tab(1, 0);
        assert!(d.site_installed());
        assert_eq!(d.tools.orbit.tabs.len(), 2);
        d.tools.verified_tls = None;
        d.offer_install();
        d.decide_install(true);
        assert!(d.user.sites().is_empty());
        assert_eq!(d.tools.web.url(), "https://example.org/");
    }
}
