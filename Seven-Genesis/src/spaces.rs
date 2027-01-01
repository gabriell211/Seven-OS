//! Estado de sessão por mesa. Preferências, documento de notas e a mídia
//! pertencem ao usuário. Histórico, entrada e janelas pertencem a cada espaço.
#![forbid(unsafe_code)]
use super::*;

pub(super) const TITLES: [&str; 5] = [
    "Pessoal",
    "Desenvolvimento",
    "Jogos",
    "Espaço 4",
    "Espaço 5",
];

pub(super) struct Session {
    tools: Utilities,
    shell: Shell,
    windows: Windows,
    search: Text<24>,
    calc: Calculator,
    hidden: bool,
}
impl Session {
    pub(super) fn new(w: i32, h: i32) -> Self {
        Self {
            tools: Utilities::default(),
            shell: Shell::default(),
            windows: Windows::new(w, h),
            search: Text::default(),
            calc: Calculator::default(),
            hidden: false,
        }
    }

    pub(super) fn forget_site(&mut self, url: &str) {
        if let Some(i) = self.tools.find_site(url) {
            self.tools.sites[i] = None;
            self.windows.command(ws::SITES[i], Control::Close);
        }
    }
    fn exchange(
        &mut self,
        shell: &mut Shell,
        windows: &mut Windows,
        search: &mut Text<24>,
        calc: &mut Calculator,
        hidden: &mut bool,
    ) {
        use core::mem::swap;
        swap(&mut self.shell, shell);
        if self.shell.fs.prepared {
            swap(&mut self.shell.fs, &mut shell.fs);
        }
        swap(&mut self.windows, windows);
        swap(&mut self.search, search);
        swap(&mut self.calc, calc);
        swap(&mut self.hidden, hidden);
    }
}

impl Desktop {
    pub(super) fn space_panel(&self) -> Rect {
        let (w, h) = self.bounds();
        let height = (h - 140).min(if self.count == 3 { 438 } else { 550 });
        rect(
            (w + 19) / 38,
            if self.look().raised {
                ((h - height) / 2).max(109)
            } else {
                ((h - height) / 2 - 2).min(h - height - 100)
            },
            304,
            height,
        )
    }
    pub(super) fn card(&self, index: usize) -> Rect {
        let r = self.space_panel();
        let n = self.count as i32;
        let step = (r.h - 50) / n;
        rect(r.x + 11, r.y + 49 + index as i32 * step, r.w - 22, step - 9)
    }
    pub(super) fn plus(&self) -> Rect {
        let r = self.space_panel();
        rect(r.right() - 48, r.y + 10, 32, 28)
    }
    pub(super) fn toggle_spaces(&mut self) {
        self.overview = !self.overview;
        self.calendar = false;
        self.click.previous = None;
        self.windows.motion(0, 0, false);
        crate::log!("ESPACOS aberto={}", self.overview);
    }
    pub(super) fn show_desk(&mut self) {
        self.overview = false;
        self.calendar = false;
        self.click.previous = None;
        self.windows.motion(0, 0, false);
        if self.windows.top().is_some() {
            self.hidden = !self.hidden;
            crate::log!("MESA oculta={}", self.hidden);
        }
    }
    pub(super) fn switch(&mut self, index: usize, sys: &System) {
        if index >= self.count {
            return;
        }
        self.overview = false;
        self.calendar = false;
        self.click.previous = None;
        self.windows.motion(0, 0, false);
        if index != self.active {
            #[cfg(not(test))]
            if self.network.as_mut().is_some_and(|net| net.cancel()) {
                let b = if let Some(site) =
                    self.owner.take().and_then(|i| self.tools.sites[i].as_mut())
                {
                    &mut site.page
                } else {
                    &mut self.tools.web
                };
                b.show_error("Visita interrompida ao trocar de espaço. Recarregue a página.");
            }
            #[cfg(not(test))]
            for site in self.tools.sites.iter_mut().flatten() {
                if site.waiting {
                    site.waiting = false;
                    site.page
                        .show_error("Recarregue a página ao voltar ao espaço.");
                }
            }
            for slot in [self.active, index] {
                core::mem::swap(&mut self.paused[slot].tools, &mut self.tools);
                self.paused[slot].exchange(
                    &mut self.shell,
                    &mut self.windows,
                    &mut self.search,
                    &mut self.calc,
                    &mut self.hidden,
                );
            }
            self.active = index;
            self.prepare_home();
            self.windows.top_dock(self.look().raised);
            self.reset_config();
            if index == 1 && !self.developed {
                self.developed = true;
                self.open(App::Terminal, sys);
            }
            self.paint_background();
        }
        crate::log!("ESPACO ativo={} total={}", self.active + 1, self.count);
    }
    fn add_space(&mut self, sys: &System) {
        if self.count < TITLES.len() {
            self.count += 1;
            self.switch(self.count - 1, sys);
        }
    }
    pub(super) fn overview_key(&mut self, key: u8, sys: &System) {
        match key {
            27 => self.toggle_spaces(),
            b'1'..=b'5' => self.switch((key - b'1') as usize, sys),
            b'+' | b'=' => self.add_space(sys),
            9 => self.switch((self.active + 1) % self.count, sys),
            10 | 13 => self.switch(self.active, sys),
            _ => {}
        }
    }
    pub(super) fn overview_press(&mut self, p: (i32, i32), sys: &System) {
        if self.plus().hit(p) {
            self.add_space(sys);
        } else if let Some(i) = (0..self.count).find(|&i| self.card(i).hit(p)) {
            self.switch(i, sys);
        } else if !self.space_panel().hit(p) {
            self.toggle_spaces();
        }
    }
    pub(super) fn clock_box(&self) -> Rect {
        let (w, _) = self.bounds();
        rect(w - 358, 47, 342, 146)
    }
    pub(super) fn has_clock(&self) -> bool {
        !self.user.hide_clock && !self.clock.hour().is_empty()
    }
    pub(super) fn status_bar(&self) -> Rect {
        let (w, _) = self.bounds();
        let width = if self.has_clock() { 224 } else { 158 };
        rect(w - 16 - width, 9, width, 30)
    }
    pub(super) fn shortcut(&self, left: bool) -> Rect {
        let (w, _) = self.bounds();
        rect(
            w / 2 + if left { -271 } else { 206 },
            self.dock_y() + 9,
            if left { 38 } else { 24 },
            38,
        )
    }
    pub(super) fn control_press(&mut self, p: (i32, i32), sys: &System) -> bool {
        if rect(16, 9, 121, 30).hit(p) || self.shortcut(true).hit(p) {
            self.toggle_spaces();
            return true;
        }
        if self.shortcut(false).hit(p) {
            self.show_desk();
            return true;
        }
        let status = self.status_bar();
        if status.hit(p) && self.has_clock() && (status.x + 113..status.x + 179).contains(&p.0) {
            self.calendar = !self.calendar;
            self.overview = false;
            self.click.previous = None;
            crate::log!("CALENDARIO aberto={}", self.calendar);
            return true;
        }
        if self.calendar {
            self.calendar = false;
            if self.clock_box().hit(p) {
                return true;
            }
        }
        if status.hit(p) && (status.x + 53..status.x + 113).contains(&p.0) {
            self.click.previous = None;
            self.setting(2);
            return true;
        }
        if self.output.is_some() && status.hit(p) && p.0 < status.x + 53 {
            self.open(Ajustes, sys);
            self.cfg.select(0);
            return true;
        }
        if let Some(a) = self.menu(p.0, p.1) {
            self.open(a, sys);
            return true;
        }
        if self.overview {
            self.overview_press(p, sys);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mesas_separam_janelas_e_linhas_de_terminal() {
        let board = crate::apps::Board::default();
        let sys = System {
            board: &board,
            firmware: "BIOS",
            pool: 65536,
            virtio: false,
            edu: false,
        };
        let mut desk = Desktop::new(1024, 768, u64::MAX, Personal::default());
        for k in [0x13, b'p', 0x17, b'2', b'x', 0x17, b'1'] {
            desk.key(k, &sys);
        }
        assert_eq!(desk.shell.contents().1, "p");
        for k in [0x17, b'2', 0x17, b'3'] {
            desk.key(k, &sys);
        }
        assert_eq!(desk.windows.top(), None);
        desk.key(0x17, &sys);
        desk.key(b'2', &sys);
        assert_eq!(desk.shell.contents().1, "x");
        for _ in 0..3 {
            desk.key(0x17, &sys);
            desk.key(b'+', &sys);
        }
        assert_eq!(desk.count, 5);
        assert!(desk.overview);
        assert_eq!(desk.active, 4);
        desk.key(27, &sys);
        assert!(!desk.overview);
        desk.key(0x17, &sys);
        desk.key(b'1', &sys);
        desk.key(0x18, &sys);
        assert!(desk.hidden);
        desk.key(0x18, &sys);
        assert!(!desk.hidden);
        assert_eq!(desk.shell.contents().1, "p");
    }
    #[test]
    fn alvos_sem_sobreposicao() {
        for (w, h) in [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1280, 720),
            (1366, 768),
        ] {
            let mut desk = Desktop::new(w as usize, h as usize, 1, Personal::default());
            for n in 3..=5 {
                desk.count = n;
                let r = desk.space_panel();
                assert!(r.y >= 40 && r.bottom() <= h - 90);
                assert!(desk.card(n - 1).bottom() <= r.bottom() - 5);
                assert!(desk.card(0).y > desk.plus().bottom());
                assert!((0..n).all(|i| desk.card(i).h >= 48));
            }
            assert!(desk.target(0).y >= 40);
            assert!(desk.target(2).bottom() <= h - 89);
            assert!((0..2).all(|i| desk.target(i).bottom() <= desk.target(i + 1).y));
        }
    }
}
