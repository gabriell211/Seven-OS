//! Duplo clique PS/2 e USB. A área clicável e o desenho usam a mesma geometria.
use crate::{
    apps::EXT,
    console::{Line, Shell, System},
    display,
    keyboard::Input,
    serial::{in8, out8},
};

fn ticks() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}
/// Mede 10 ms pelo canal 2 do PIT, com o alto-falante desligado, e restaura
/// o controle da porta 0x61. Não depende das interrupções do temporizador.
pub fn click_interval() -> u64 {
    let count = 11932u16.to_le_bytes();
    unsafe {
        let saved = in8(0x61);
        out8(0x61, saved & !3);
        out8(0x43, 0xb0);
        out8(0x42, count[0]);
        out8(0x42, count[1]);
        let start = ticks();
        out8(0x61, (saved & !3) | 1);
        let mut measured = None;
        for _ in 0..200000 {
            if in8(0x61) & 0x20 != 0 {
                measured = Some(ticks().wrapping_sub(start));
                break;
            }
            core::hint::spin_loop()
        }
        out8(0x61, saved);
        measured
            .filter(|n| (100_000..=200_000_000).contains(n))
            .and_then(|n| n.checked_mul(60))
            .unwrap_or(1_500_000_000)
    }
}

#[derive(Default)]
struct Click {
    previous: Option<(usize, usize, usize, u64)>,
    down: bool,
}
impl Click {
    fn press(&mut self, index: usize, x: usize, y: usize, time: u64, interval: u64) -> bool {
        if let Some((old, px, py, t)) = self.previous.take() {
            if old == index
                && x.abs_diff(px) <= 6
                && y.abs_diff(py) <= 6
                && time.wrapping_sub(t) <= interval
            {
                return true;
            }
        }
        self.previous = Some((index, x, y, time));
        false
    }
}

use crate::{
    canvas::{rect, Rect},
    memory::{self, Dma},
    personal::{Personal, Text},
    wallpaper,
    workspace::{
        self as ws,
        App::{self, *},
        Calculator, Control, Windows, DOCK,
    },
};
#[path = "folders.rs"]
mod folders;
#[path = "settings.rs"]
mod settings;
#[path = "site.rs"]
mod site;
#[path = "spaces.rs"]
mod spaces;
#[path = "surface.rs"]
mod surface;
#[path = "user_panel.rs"]
mod user_panel;
#[path = "welcome.rs"]
mod welcome;

#[derive(Default)]
struct TrashView {
    index: usize,
    notice: &'static str,
    confirm: bool,
}
#[derive(Default)]
struct Utilities {
    files: folders::View,
    sites: [Option<alloc::boxed::Box<site::Site>>; 4],
    web: crate::browser::Browser,
    orbit: crate::orbit::State,
    verified_tls: Option<bool>,
    scroll: usize,
    trash: TrashView,
}
struct Panel {
    file: usize,
    line: Line,
    status: Option<i32>,
    title: Option<Line>,
}
#[path = "orbit_listen.rs"]
mod orbit_listen;
#[path = "peripherals.rs"]
mod peripherals;
/// Inventário da inicialização. Não confundir enumeração com aceleração.
#[derive(Default)]
pub struct Hardware {
    pub graphics: Option<crate::compat::PciId>,
    pub radeon: bool,
    pub usb: Option<&'static str>,
    pub nic: Option<&'static str>,
    pub keyboard: bool,
    pub mouse: bool,
    pub gamepad: bool,
    pub ps2: bool,
}
impl Hardware {
    fn graphics_name(&self) -> Line {
        let Some(id) = self.graphics else {
            return Line::from("Sem identificação");
        };
        let vendor = match id.vendor {
            0x10de => "NVIDIA",
            0x1002 => "AMD",
            0x8086 => "Intel",
            0x1af4 => "VirtIO",
            0x1234 => "QEMU",
            _ => "PCI",
        };
        Line::format(format_args!(
            "{vendor}  {:04X}:{:04X}",
            id.vendor, id.device
        ))
    }
    fn mouse_name(&self) -> &'static str {
        match (self.ps2, self.mouse) {
            (true, true) => "USB e PS/2",
            (true, false) => "PS/2",
            (false, true) => "USB",
            _ => "Não detectado",
        }
    }
}
pub struct Desktop {
    pub hardware: Hardware,
    pub(crate) office: crate::office::Office,
    voice: Option<orbit_listen::Take>,
    tools: Utilities,
    shell: Shell,
    cfg: settings::Config,
    overview: bool,
    active: usize,
    count: usize,
    paused: [spaces::Session; 5],
    developed: bool,
    hidden: bool,
    calendar: bool,
    click: Click,
    position: (i32, i32),
    size: (usize, usize),
    interval: u64,
    showing: Option<Panel>,
    pointer: bool,
    user: Personal,
    #[cfg(not(test))]
    network: Option<crate::internet::Client>,
    #[cfg(not(test))]
    owner: Option<usize>,
    output: Option<crate::audio::Output>,
    audible_level: u8,
    clock: crate::clock::Clock,
    last_time: Option<u64>,
    motion: crate::orbit_motion::Motion,
    setup: crate::installer::Installer,
    welcome: Option<welcome::Wizard>,
    entry: crate::auth::Input,
    new_pin: Option<crate::auth::Verifier>,
    limit: crate::auth::Limit,
    logout: bool,
    windows: Windows,
    search: Text<24>,
    calc: Calculator,
    background: Option<Dma>,
}
fn search_hit(label: &str, term: &str) -> bool {
    term.is_empty()
        || label
            .as_bytes()
            .windows(term.len())
            .any(|s| s.eq_ignore_ascii_case(term.as_bytes()))
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Application(App),
    Site(usize),
    File(usize),
}
impl Desktop {
    pub fn new(w: usize, h: usize, interval: u64, user: Personal) -> Self {
        crate::log!("ORBIT atalhos={}", user.sites().len());
        let mut desk = Self {
            hardware: Hardware::default(),
            office: Default::default(),
            voice: None,
            tools: Utilities::default(),
            shell: Shell::default(),
            cfg: settings::Config::default(),
            overview: false,
            active: 0,
            count: 3,
            paused: core::array::from_fn(|_| spaces::Session::new(w as i32, h as i32)),
            developed: false,
            hidden: false,
            calendar: false,
            click: Click::default(),
            position: ((w / 2) as i32, (h / 2) as i32),
            size: (w, h),
            interval,
            showing: None,
            pointer: false,
            #[cfg(not(test))]
            network: None,
            #[cfg(not(test))]
            owner: None,
            output: None,
            audible_level: 40,
            user,
            clock: Default::default(),
            last_time: None,
            motion: Default::default(),
            setup: Default::default(),
            welcome: None,
            entry: Default::default(),
            new_pin: None,
            limit: Default::default(),
            logout: false,
            windows: Windows::new(w as i32, h as i32),
            search: Text::default(),
            calc: Calculator::default(),
            background: memory::dma_alloc(w * h * 4),
        };
        desk.windows.top_dock(desk.look().raised);
        desk.paint_background();
        desk
    }
    #[cfg(not(test))]
    pub fn attach_net(&mut self, card: Option<crate::net_card::Card>) {
        self.network = card.and_then(crate::internet::Client::new);
    }
    fn net_status(&self) -> &'static str {
        #[cfg(not(test))]
        if let Some(client) = &self.network {
            return client.status();
        }
        "Indisponível"
    }
    pub fn lock_screen(&mut self) {
        self.office.confirm = false;
        self.cancel_voice();
        self.motion.cancel();
        self.windows.motion(0, 0, false);
        self.cfg.slider = None;
        self.cfg.people = Default::default();
        self.click.previous = None;
        self.pointer = false;
        self.logout = false;
        self.welcome_stage(welcome::Step::Unlock);
        self.paint_background();
    }
    fn session_action(&mut self, leave: bool) {
        if self.user.pin.is_none() {
            return;
        }
        if leave {
            self.logout = true;
            self.motion.cancel();
            self.cancel_voice();
            crate::log!("SESSAO confirmar saida");
        } else {
            crate::log!("SESSAO bloqueada");
            self.lock_screen();
        }
    }
    fn exit_session(&mut self) {
        if !self.logout {
            return;
        }
        #[cfg(not(test))]
        {
            if let Some(net) = &mut self.network {
                net.cancel();
            }
            self.owner = None;
        }
        let (w, h) = self.bounds();
        self.tools = Default::default();
        self.shell = Default::default();
        self.search = Default::default();
        self.calc = Default::default();
        self.office = crate::office::Office {
            local: self.office.local,
            ..Default::default()
        };
        self.user.clear_session();
        self.showing = None;
        self.active = 0;
        self.count = 3;
        self.calendar = false;
        self.overview = false;
        self.developed = false;
        self.hidden = false;
        self.windows = Windows::new(w, h);
        self.windows.top_dock(self.look().raised);
        for session in &mut self.paused {
            *session = spaces::Session::new(w, h);
        }
        self.reset_config();
        crate::log!("SESSAO encerrada");
        self.lock_screen();
    }
    fn exit_button(&self, leave: bool) -> Rect {
        let (w, h) = self.bounds();
        rect(w / 2 + if leave { 8 } else { -204 }, h / 2 + 36, 196, 44)
    }
    pub fn time(&mut self) -> bool {
        if self.limit.waiting() && self.limit.expire(ticks(), self.interval) {
            if let Some(wizard) = &mut self.welcome {
                wizard.pin_notice = "";
            }
            return true;
        }
        // A mídia só repinta por entrada ou troca de etapa. Não há sessão,
        // tráfego do navegador nem captura de áudio durante a instalação.
        if self.setup.media.is_some() || self.welcome.is_some() {
            return false;
        }
        #[cfg(not(test))]
        let page = self.poll_web();
        #[cfg(test)]
        let page = false;
        if let Some(audio) = self.output.as_mut() {
            audio.poll();
        }
        let page = self.voice_poll() || page;
        let now = ticks();
        if self
            .last_time
            .is_some_and(|last| now.wrapping_sub(last) < self.interval.saturating_mul(2))
        {
            return page;
        }
        self.last_time = Some(now);
        let before = self.light();
        let changed = self.clock.refresh();
        let repaint = before != self.light();
        if repaint {
            self.paint_background();
        }
        if changed {
            crate::log!("RELOGIO {} {}", self.clock.hour(), self.clock.date());
        }
        page || repaint || changed && !self.user.hide_clock
    }
    /// A ISO de instalação não cria uma sessão interativa de usuário.
    pub fn setup_media(
        &mut self,
        template: Option<crate::install_media::Image<'static>>,
        ready: bool,
        recovered: bool,
        ambiguous: bool,
    ) {
        self.setup.gpt = self.user.large_disk();
        self.setup.ports = self.user.ports();
        self.setup.lock(
            template,
            ready
                && self.user.target()
                && (!self.user.large_disk() || template.and_then(|t| t.gpt()).is_some()),
            recovered,
            !self.full(),
        );
        self.paint_background();
        if ambiguous && self.full() {
            self.setup.ambiguous = true;
            self.setup.phase = crate::installer::Phase::Unavailable;
            crate::log!("INSTALADOR origem ambigua");
        } else if self.full() {
            self.setup.opening = Some((ticks(), 0));
            crate::log!("INSTALADOR abertura=inicio");
        }
    }
    pub fn offer(&mut self, template: Option<crate::install_media::Image<'static>>) {
        if self.full() && self.user.target() {
            self.setup.ports = self.user.ports();
            self.setup.start(template);
        }
    }
    pub fn finish_install(&mut self, mut paint: impl FnMut(&Self)) -> bool {
        if self.setup.phase != crate::installer::Phase::Busy {
            return false;
        }
        // O destino permanece de posse exclusiva do instalador. A composição
        // recebe apenas o andamento da cópia enquanto o disco está ocupado.
        let mut task = self.setup;
        let mut user = core::mem::take(&mut self.user);
        let changed = task.run(&mut user, &mut |item| {
            self.setup.progress = Some(item);
            if self.setup.gpt && item.percent == 0 {
                crate::log!("INSTALADOR GPT etapa={}", item.pass);
            }
            paint(self);
        });
        self.user = user;
        self.setup = task;
        changed
    }
    pub fn br(&self) -> bool {
        self.setup.media.is_some() || self.user.br
    }
    pub fn attach_audio(&mut self, output: Option<crate::audio::Output>) {
        self.output = output;
        if let Some(level) = self.user.volume.filter(|v| *v > 0) {
            self.audible_level = level;
        }
    }
    fn paint_background(&mut self) {
        let (w, h) = self.size;
        let look = self.look();
        let light = self.light();
        if let Some(buf) = self.background.as_mut() {
            // A alocação é exclusiva do desktop e nunca é anunciada a um dispositivo.
            let pixels = unsafe { core::slice::from_raw_parts_mut(buf.ptr().cast::<u32>(), w * h) };
            if self.setup.media.is_some() || self.welcome.is_some() {
                wallpaper::horizon(pixels, w, h, w);
            } else {
                Self::fill(pixels, w, h, w, light, self.active, look);
            }
        }
    }
    fn fill(
        pixels: &mut [u32],
        w: usize,
        h: usize,
        pitch: usize,
        light: bool,
        active: usize,
        look: crate::personal::Look,
    ) {
        if look.paper != 0 {
            crate::scenery::draw(pixels, w, h, pitch, look.paper);
        } else if look.theme == 0 && (active == 1 || active == 3) {
            wallpaper::waves(pixels, w, h, pitch, light);
        } else {
            wallpaper::draw(pixels, w, h, pitch, light && look.theme == 0);
        }
    }
    fn full(&self) -> bool {
        self.size.0 >= 640 && self.size.1 >= 480
    }
    fn bounds(&self) -> (i32, i32) {
        (self.size.0 as i32, self.size.1 as i32)
    }
    fn desktop_files_visible(&self) -> bool {
        self.hidden || !matches!(self.windows.top(), Some(Ajustes | Navegador))
    }
    fn site_target(&self, index: usize) -> Rect {
        let spacing = (((self.size.1 as i32) - 144) / 4).min(94);
        rect(20, 70 + spacing * index as i32, 130, 80)
    }
    fn target(&self, idx: usize) -> Rect {
        let (w, h) = self.bounds();
        let spacing = ((h - 146) / 3).min(128);
        rect(
            w - 162,
            (h - 45) / 2 + (idx as i32 - 1) * spacing - 55,
            156,
            spacing.min(115),
        )
    }
    fn results(&self, sys: &System) -> [Option<Item>; 6] {
        let mut items = [None; 6];
        let term = self.search.string();
        let mut count = 0;
        for app in &DOCK[1..] {
            if count < items.len()
                && (search_hit(app.name(), term)
                    || *app == Navegador
                        && (search_hit("Navegador", term) || search_hit("Seven Browser", term)))
            {
                items[count] = Some(Item::Application(*app));
                count += 1;
            }
        }
        for (i, url) in self.user.sites().iter().enumerate() {
            if count < items.len() && search_hit(site::host(url), term) {
                items[count] = Some(Item::Site(i));
                count += 1;
            }
        }
        let files = sys.board.lines();
        for (idx, (name, size)) in files.items.into_iter().enumerate() {
            if count < 6 && size != "Sem arquivo" && search_hit(name, term) {
                items[count] = Some(Item::File(idx));
                count += 1;
            }
        }
        items
    }
    fn open(&mut self, a: App, sys: &System) {
        self.office.confirm = false;
        self.hidden = false;
        self.calendar = false;
        self.overview = false;
        if a == Ajustes && !self.windows.get(a).running {
            self.reset_config();
        }
        if a != Lixeira {
            self.tools.trash.confirm = false;
        }
        if a == Lixeira {
            self.tools.trash.index = self
                .tools
                .trash
                .index
                .min(self.shell.trash_count().saturating_sub(1));
        }
        if a == Terminal && !self.shell.visible() {
            self.shell.key(10, sys);
        }
        if a == Busca {
            self.search = Text::default();
        }
        self.click.previous = None;
        let opening = a == Navegador && !self.windows.get(a).running;
        if a != Navegador
            && matches!(
                self.tools.orbit.panel,
                crate::orbit::Panel::More | crate::orbit::Panel::Install
            )
        {
            self.tools.orbit.panel = crate::orbit::Panel::None;
        }
        self.windows.open(a);
        crate::log!("JANELA {}", a.name());
        if opening && self.motion_allowed() {
            self.motion.play(ticks());
        }
    }
    fn motion_allowed(&self) -> bool {
        self.full()
            && self.welcome.is_none()
            && !self.logout
            && !self.user.contrast
            && !self.hidden
            && !self.calendar
            && !self.overview
            && self.showing.is_none()
            && self.setup.phase == crate::installer::Phase::Off
            && self.windows.top() == Some(Navegador)
            && !self.tools.web.editing()
            && self.tools.orbit.panel == crate::orbit::Panel::None
            && self.tools.web.is_home()
    }
    pub fn animate(&mut self) -> bool {
        if let Some((start, frame)) = self.setup.opening {
            // interval mede 600 ms no contador do processador. O tempo,
            // em vez do número de quadros, governa a trajetória.
            let t = (ticks().wrapping_sub(start).saturating_mul(375) / self.interval.max(1))
                .min(1000) as u32;
            if t >= 1000 {
                self.setup.finish_opening();
                return true;
            }
            if t >= frame + 16 {
                self.setup.opening = Some((start, t));
                return true;
            }
            return false;
        }
        if !self.motion.running() {
            return false;
        }
        if !self.motion_allowed() {
            self.motion.cancel();
            return true;
        }
        self.motion.advance(ticks(), self.interval)
    }
    fn close(&mut self, a: App, sys: &System) {
        if a == Ajustes {
            self.cfg.people = Default::default();
        }
        if a == Arquivos {
            self.tools.files = Default::default();
        }
        if a == Terminal && self.shell.visible() {
            self.shell.key(27, sys);
        }
        if a == Notas {
            self.office.confirm = false;
            self.user.save();
        }
        if a == Calculadora {
            self.calc = Calculator::default();
        }
        if let Some(i) = a.site_index() {
            self.drop_site(i);
        }
        if a == Navegador {
            self.motion.cancel();
            #[cfg(not(test))]
            if let Some(net) = self.network.as_mut().filter(|_| self.owner.is_none()) {
                net.cancel();
            }
            self.tools.verified_tls = None;
            self.tools.web = Default::default();
            self.tools.orbit.close();
            self.tools.scroll = 0;
        } else if a == Lixeira {
            self.tools.trash = Default::default();
        }
        self.windows.command(a, Control::Close);
        self.click.previous = None;
        crate::log!("FECHAR {}", a.name());
    }
    fn setting(&mut self, index: usize) {
        match index {
            0 => {
                self.user.light = !self.light();
                self.user.looks[self.active].theme = 0;
                self.cfg.draft.theme = 0;
                self.paint_background();
                crate::log!("TEMA claro={}", self.user.light);
            }
            1 => {
                self.user.contrast = !self.user.contrast;
                crate::log!("CONTRASTE ativo={}", self.user.contrast);
            }
            2 => {
                self.user.br = !self.user.br;
                crate::log!("TECLADO br={}", self.user.br);
            }
            3 => {
                self.user.hide_clock = !self.user.hide_clock;
                crate::log!("MOSTRAR_RELOGIO {}", !self.user.hide_clock);
            }
            _ => return,
        }
        self.user.dirty = true;
        self.user.save();
    }
    fn file(&mut self, idx: usize, sys: &System) {
        self.pointer = false;
        self.click.previous = None;
        let ext = EXT[idx];
        self.showing = Some(match sys.board.launch(ext, true) {
            Ok((status, line, title)) => {
                if let Some(t) = title {
                    crate::log!("DIALOGO titulo={} texto={}", t.text(), line.text());
                }
                if title.is_none() {
                    crate::log!("DUPLO {ext} retorno={status} texto={}", line.text());
                }
                Panel {
                    file: idx,
                    line,
                    status: Some(status),
                    title,
                }
            }
            Err(reason) => {
                crate::log!("DUPLO {ext} REJEITADO {reason}");
                Panel {
                    file: idx,
                    line: Line::from(reason),
                    status: None,
                    title: None,
                }
            }
        });
    }
    fn confirm(&mut self, sys: &System) {
        if let Some(panel) = &mut self.showing {
            if panel.title.take().is_some() {
                match sys.board.answer() {
                    Ok((status, line)) => {
                        panel.status = Some(status);
                        panel.line = line;
                    }
                    Err(reason) => {
                        crate::log!("DUPLO exe REJEITADO {reason}");
                        panel.status = None;
                        panel.line = Line::from(reason);
                        return;
                    }
                }
                crate::log!(
                    "DUPLO exe retorno={} texto={}",
                    panel.status.unwrap_or(1),
                    panel.line.text()
                );
                return;
            }
        }
        self.showing = None;
        crate::log!("PAINEL_FECHADO");
    }
    fn select(&mut self, item: Item, sys: &System) {
        if !self.hidden && self.windows.top() == Some(Busca) {
            self.close(Busca, sys);
        }
        match item {
            Item::Application(a) => self.open(a, sys),
            Item::Site(i) => self.launch_site(i, sys),
            Item::File(i) => self.file(i, sys),
        }
    }
    fn key(&mut self, key: u8, sys: &System) -> bool {
        self.pointer = false;
        self.click.previous = None;
        if self.welcome.is_some() {
            self.welcome_key(key);
            return true;
        }
        if self.setup.media.is_some() {
            let (w, h) = self.bounds();
            self.setup.key(self.setup.panel(w, h), key);
            return true;
        }
        if self.logout {
            match key {
                27 => self.logout = false,
                10 | 13 => self.exit_session(),
                _ => (),
            }
            return true;
        }
        if matches!(
            key,
            crate::keyboard::LOCK_SESSION | crate::keyboard::CONFIRM_LOGOUT
        ) {
            self.session_action(key == crate::keyboard::CONFIRM_LOGOUT);
            return true;
        }
        if self.voice.is_some() {
            if matches!(key, 10 | 13) {
                self.submit_voice();
                return true;
            }
            if key == 32 {
                self.stop_voice();
                return true;
            }
            self.cancel_voice();
            if key == 27 {
                return true;
            }
        }
        if !self.hidden
            && !self.overview
            && self.showing.is_none()
            && !self.calendar
            && self.setup.phase == crate::installer::Phase::Off
            && (key == 8 || (0x84..=0x87).contains(&key) || key == 0x8d)
        {
            if let Some(i) = self.windows.top().and_then(App::site_index) {
                return self.site_key(i, key);
            }
        }
        if key == crate::keyboard::PRINT || self.office.confirm {
            if self.windows.top() == Some(Notas)
                && self.showing.is_none()
                && !self.hidden
                && !self.overview
                && !self.calendar
                && self.setup.phase == crate::installer::Phase::Off
            {
                if key == crate::keyboard::PRINT {
                    self.prepare_print();
                } else if matches!(key, 10 | 13) {
                    self.send_note();
                } else if key == 27 {
                    self.office.confirm = false;
                    self.office.notice = "Cancelado";
                }
                return true;
            }
            self.office.confirm = false;
            if key == crate::keyboard::PRINT {
                return false;
            }
        }
        if (0x80..=0x98).contains(&key) {
            if !self.hidden
                && !self.overview
                && self.showing.is_none()
                && !self.calendar
                && self.setup.phase == crate::installer::Phase::Off
                && self.windows.top() == Some(Navegador)
            {
                return self.utility_key(Navegador, key);
            }
            return false;
        }
        if self.setup.phase != crate::installer::Phase::Off {
            if key == 27 {
                self.setup.dismiss();
            }
            return true;
        }
        if self.showing.is_some() {
            if matches!(key, 27 | 10 | 13) {
                self.confirm(sys);
                return true;
            }
            return false;
        }
        if !self.full() {
            return if key == b' ' && !self.shell.visible() {
                sys.board.next()
            } else {
                self.shell.key(key, sys)
            };
        }
        if key == 0x17 {
            self.toggle_spaces();
            return true;
        }
        if key == 0x18 {
            self.show_desk();
            return true;
        }
        if self.calendar {
            self.calendar = false;
            if key == 27 {
                return true;
            }
        }
        if matches!(key, 0x19 | 0x1a) {
            self.open(if key == 0x19 { Navegador } else { Lixeira }, sys);
            return true;
        }
        if (0x11..=0x16).contains(&key) {
            self.open(DOCK[(key - 0x11) as usize], sys);
            return true;
        }
        if self.overview {
            self.overview_key(key, sys);
            return true;
        }
        if self.hidden && key == 27 {
            self.show_desk();
            return true;
        }
        if key == 9 {
            self.tools.trash.confirm = false;
            self.hidden = false;
            self.windows.cycle();
            return true;
        }
        if let Some(a) = self.windows.top().filter(|_| !self.hidden) {
            if matches!(a, Navegador | Lixeira) && self.utility_key(a, key) {
                return true;
            }
            if a == Ajustes && self.config_key(key) {
                return true;
            }
            if a == Arquivos && self.folder_key(key, sys) {
                return true;
            }
            if key == 27 {
                self.close(a, sys);
                return true;
            }
            match a {
                Terminal => {
                    let change = self.shell.key(key, sys);
                    if !self.shell.visible() {
                        self.windows.command(Terminal, Control::Close);
                    }
                    return change;
                }
                Busca => {
                    if matches!(key, 10 | 13) {
                        if let Some(item) = self.results(sys)[0] {
                            self.select(item, sys);
                        }
                    } else {
                        self.search.push(key);
                    }
                }
                Notas => {
                    if key == 0x1c {
                        self.user.save();
                    } else if self.user.push_note(key) {
                        if !self.office.waiting {
                            self.office.notice = "";
                        }
                        self.user.dirty = true;
                    }
                }
                Calculadora => self.calc.key(key),
                Ajustes | Navegador | Lixeira | Site1 | Site2 | Site3 | Site4 => return false,
                Arquivos => return false,
            }
        } else {
            match key {
                10 | 13 => self.open(Terminal, sys),
                b' ' => return sys.board.next(),
                33..=126 => {
                    self.open(Busca, sys);
                    self.search.push(key);
                }
                _ => return false,
            }
        }
        true
    }
    fn menu(&self, x: i32, y: i32) -> Option<App> {
        if rect(137, 9, 45, 30).hit((x, y)) {
            return Some(Busca);
        }
        if self.status_bar().hit((x, y)) {
            return Some(Ajustes);
        }
        DOCK.into_iter()
            .find(|a| self.tile(*a).hit((x, y)))
            .or_else(|| {
                (0..4)
                    .find(|&i| self.tools.sites[i].is_some() && self.site_tile(i).hit((x, y)))
                    .map(|i| ws::SITES[i])
            })
    }
    fn pick(&mut self, idx: usize, source: usize, sys: &System) {
        let (x, y) = self.position;
        if self
            .click
            .press(idx + source, x as usize, y as usize, ticks(), self.interval)
        {
            self.select(Item::File(idx), sys);
        }
    }
    fn press(&mut self, sys: &System) {
        let (x, y) = self.position;
        let (w, h) = self.size;
        let p = (x, y);
        // Uma confirmação anterior perde validade ao mudar de janela.
        if self.windows.at(p) != Some(Notas) || !ws::print_button(self.windows.area(Notas)).hit(p) {
            self.office.confirm = false;
        }
        if self.windows.at(p) != Some(Lixeira) {
            self.tools.trash.confirm = false;
        }
        crate::log!("CLIQUE {x} {y}");
        if matches!(
            self.tools.orbit.panel,
            crate::orbit::Panel::More | crate::orbit::Panel::Install
        ) && self.windows.at(p) != Some(Navegador)
        {
            self.tools.orbit.panel = crate::orbit::Panel::None;
        }
        if self.voice.is_some() && self.voice_press(p) {
            return;
        }
        if self.setup.phase != crate::installer::Phase::Off {
            self.setup.press(self.setup.panel(w as i32, h as i32), p);
            return;
        }
        if let Some(panel) = &self.showing {
            if panel.title.is_none() || self.ok().hit(p) {
                self.confirm(sys);
            }
            return;
        }
        if !self.full() {
            if let Some(idx) = display::hit(w, h, x as usize, y as usize) {
                self.pick(idx, 0, sys);
            }
            return;
        }
        if self.control_press(p, sys) {
            return;
        }
        if let Some(a) = self.windows.at(p).filter(|_| !self.hidden) {
            let r = self.windows.area(a);
            self.windows.open(a);
            if let Some(op) = ws::CONTROLS.into_iter().find(|op| op.hit_area(a, r).hit(p)) {
                if op == Control::Close {
                    self.close(a, sys);
                } else {
                    self.windows.command(a, op);
                    crate::log!("JANELA {} {:?}", a.name(), op);
                }
            } else if a == Arquivos && folders::toolbar(r, p) {
                return self.folder_press(r, p, sys);
            } else if y < r.y + 45 && (a != Navegador || self.orbit_drag(r, p)) {
                self.windows.start(a, x, y);
            } else {
                match a {
                    Busca => {
                        for (i, item) in self.results(sys).into_iter().enumerate() {
                            if let Some(item) = item.filter(|_| ws::search_row(r, i).hit(p)) {
                                match item {
                                    Item::File(idx) => self.pick(idx, 6, sys),
                                    _ => self.select(item, sys),
                                }
                                return;
                            }
                        }
                    }
                    Arquivos => return self.folder_press(r, p, sys),
                    Navegador | Lixeira => self.utility_press(a, r, p),
                    Ajustes => self.config_press(p, sys),
                    Notas => {
                        if ws::print_button(r).hit(p) {
                            if self.office.confirm {
                                self.send_note();
                            } else {
                                self.prepare_print();
                            }
                        } else if self.office.confirm {
                            self.office.confirm = false;
                            self.office.notice = "Cancelado";
                        } else if self.user.writable() && ws::save_button(r).hit(p) {
                            self.user.save();
                        }
                    }
                    Calculadora => {
                        for (idx, b) in ws::BUTTONS.into_iter().enumerate() {
                            if ws::button(r, idx).hit(p) {
                                self.calc.key(b);
                            }
                        }
                    }
                    Site1 | Site2 | Site3 | Site4 => self.site_press(a, r, p),
                    Terminal => {}
                }
            }
        } else if let Some(i) = (0..self.user.sites().len())
            .find(|&i| self.desktop_files_visible() && self.site_target(i).hit(p))
        {
            if self
                .click
                .press(30 + i, x as usize, y as usize, ticks(), self.interval)
            {
                self.launch_site(i, sys);
            }
            return;
        } else if let Some(idx) =
            (0..3).find(|i| self.desktop_files_visible() && self.target(*i).hit(p))
        {
            self.pick(idx, 0, sys);
            return;
        } else if !self.hidden && self.windows.top() == Some(Busca) {
            self.close(Busca, sys);
        }
        self.click.previous = None;
    }
    pub fn input(&mut self, event: Input, sys: &System) -> bool {
        let watch = self.user.has_homes()
            && self.welcome.is_none()
            && self.shell.fs.prepared
            && matches!(event, Input::Key(_) | Input::Mouse { left: true, .. });
        let before = watch.then(|| self.shell.fs.clone());
        let changed = self.dispatch(event, sys);
        if let Some(previous) = before.filter(|_| self.welcome.is_none()) {
            let tree = self.shell.fs.snapshot();
            if tree != previous.snapshot() && self.user.save_tree(tree).is_err() {
                self.shell.fs = previous;
                self.cfg.notice = "Não foi possível gravar";
                self.tools.files.notice = "Não foi possível gravar";
                self.tools.trash.notice = "Não foi possível gravar";
                self.shell.storage_error();
                crate::log!("PESSOAS gravacao recusada");
            }
        }
        changed
    }
    fn dispatch(&mut self, event: Input, sys: &System) -> bool {
        match event {
            Input::Key(k) => self.key(k, sys),
            Input::Mouse { dx, dy, left } => {
                let (w, h) = self.bounds();
                let press = left && !self.click.down;
                self.click.down = left;
                if self.setup.media.is_none() && !self.full() && self.shell.visible() {
                    return false;
                }
                let x = (self.position.0 + dx).clamp(0, w - 1);
                let y = (self.position.1 + dy).clamp(0, h - 1);
                self.position = (x, y);
                self.pointer |= dx != 0 || dy != 0 || press;
                if self.welcome.is_some() {
                    if press {
                        self.welcome_click();
                    }
                    return press || dx != 0 || dy != 0;
                }
                if self.setup.media.is_some() {
                    if press {
                        crate::log!("CLIQUE {x} {y}");
                        self.setup.press(self.setup.panel(w, h), self.position);
                    }
                    return press || dx != 0 || dy != 0;
                }
                if self.logout {
                    if press && self.exit_button(true).hit(self.position) {
                        self.exit_session();
                    } else if press && self.exit_button(false).hit(self.position) {
                        self.logout = false;
                    }
                    return true;
                }
                if self.cfg.slider.is_some() {
                    self.adjust(x, !left);
                    return true;
                }
                self.windows.motion(x, y, left);
                if press {
                    self.press(sys);
                }
                press || dx != 0 || dy != 0
            }
        }
    }
    fn ok(&self) -> Rect {
        let (w, h) = self.bounds();
        rect(w / 2 - 56, h / 2 + 45, 112, 38)
    }
    pub fn render(&self, screen: &mut [u32], pitch: usize, sys: &System) {
        let (w, h) = self.size;
        if !self.full() && !self.logout && self.setup.media.is_none() && self.welcome.is_none() {
            self.shell.render(screen, w, h, pitch, sys);
            if let Some(msg) = &self.showing {
                display::result(
                    screen,
                    w,
                    h,
                    pitch,
                    (msg.file, sys.board.lines().items[msg.file].0),
                    msg.line.text(),
                    msg.status,
                );
            }
        } else {
            if let Some(buf) = &self.background {
                // O cache só é modificado por paint_background com acesso exclusivo.
                let from = unsafe { core::slice::from_raw_parts(buf.ptr().cast::<u32>(), w * h) };
                if pitch == w {
                    screen[..w * h].copy_from_slice(from);
                } else {
                    for (dst, src) in screen.chunks_mut(pitch).zip(from.chunks(w)) {
                        dst[..w].copy_from_slice(src);
                    }
                }
            } else if self.setup.media.is_some() || self.welcome.is_some() {
                wallpaper::horizon(screen, w, h, pitch);
            } else {
                Self::fill(screen, w, h, pitch, self.light(), self.active, self.look());
            }
            let mut canvas = crate::canvas::Canvas::new(screen, pitch, w, h);
            self.scene(&mut canvas, sys);
            let dim = 100 - self.look().brightness;
            if dim != 0 {
                canvas.glass(rect(0, 0, w as i32, h as i32), 0, 0, dim as u32 * 256 / 100);
            }
        }
        if self.pointer && (self.full() || !self.shell.visible()) {
            let mut c = crate::canvas::Canvas::new(screen, pitch, w, h);
            if self.setup.large_pointer {
                crate::icons::large_pointer(&mut c, self.position.0, self.position.1);
                return;
            }
            crate::icons::paint(
                &mut c,
                crate::icons::Icon::Cursor,
                self.position.0,
                self.position.1,
                18,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tempo_distancia_e_arquivo() {
        let mut c = Click::default();
        assert!(!c.press(0, 50, 50, 0, 600));
        assert!(!c.press(0, 50, 50, 700, 600));
        assert!(!c.press(0, 100, 50, 800, 600));
        assert!(!c.press(1, 100, 50, 900, 600));
        assert!(c.press(1, 101, 51, 1000, 600));
        assert!(!c.press(1, 101, 51, 1100, 600));
    }

    fn environment<'a>(board: &'a crate::apps::Board<'a>) -> System<'a> {
        System {
            board,
            firmware: "BIOS",
            pool: 65536,
            virtio: true,
            edu: false,
        }
    }

    #[test]
    fn dois_cliques_abrem_apenas_a_pasta_escolhida() {
        let board = crate::apps::Board::default();
        let sys = environment(&board);
        let mut d = Desktop::new(1024, 768, u64::MAX, Personal::default());
        d.shell.fs.add_folder("Documentos").unwrap();
        d.open(Arquivos, &sys);
        d.key(b'h', &sys);
        let r = d.windows.area(Arquivos);
        for grid in [false, true] {
            let b = folders::cell(r, 0, grid);
            d.position = (b.cx(), b.y + 20);
            d.press(&sys);
            assert_eq!(d.tools.files.path, "/");
            d.press(&sys);
            assert_eq!(d.tools.files.path, "/Documentos");
            d.key(8, &sys);
            d.key(b'v', &sys);
        }
    }

    #[test]
    fn iso_sem_mesa_em_tela_normal_e_compacta() {
        let board = crate::apps::Board::default();
        let sys = environment(&board);
        for (w, h) in [(320, 200), (800, 600)] {
            let mut d = Desktop::new(w, h, 600, Personal::default());
            d.setup_media(None, false, true, false);
            assert!(!d.time());
            for key in [0x13, 0x19, 27, 10, 13, 0x17, 0x18, 0x80] {
                d.input(Input::Key(key), &sys);
                assert_eq!(d.setup.phase, crate::installer::Phase::Menu);
                assert!(d.windows.top().is_none());
                assert!(!d.shell.visible());
            }
            let mut surface = vec![0; w * h];
            d.render(&mut surface, w, &sys);
            assert!(surface.iter().any(|p| *p != 0));
            if d.full() {
                for left in [true, false] {
                    d.input(
                        Input::Mouse {
                            dx: 0,
                            dy: if left { 189 } else { 0 },
                            left,
                        },
                        &sys,
                    );
                }
                assert_eq!(d.setup.phase, crate::installer::Phase::Recovery);
                d.render(&mut surface, w, &sys);
                assert!(!d.shell.visible());
            }
        }
    }

    #[test]
    fn gerencia_foco_sem_misturar_entrada_e_atalhos() {
        let board = crate::apps::Board::default();
        let sys = environment(&board);
        let mut desk = Desktop::new(800, 600, 600, Personal::default());
        for key in [
            0x14, b'a', 0xe7, 0xe3, b'o', 0x15, b'6', b'*', b'7', 10, 9, 10, b'!',
        ] {
            desk.input(Input::Key(key), &sys);
        }
        assert_eq!(desk.windows.top(), Some(Notas));
        assert_eq!(desk.calc.display().text(), "42");
        assert_eq!(desk.user.note.string(), "ação\n!");
        assert!(!desk.shell.visible());
        for key in [0x13, b'l', b's', 0x14, 8, 9] {
            desk.input(Input::Key(key), &sys);
        }
        assert_eq!(desk.user.note.string(), "ação\n");
        assert_eq!(desk.shell.contents().1, "ls");
        desk.open(Terminal, &sys);
        desk.key(27, &sys);
        assert_eq!(desk.shell.contents().1, "");
        assert!(!desk.windows.get(Terminal).running);
        assert!(desk.windows.get(Notas).running);
    }
    #[test]
    fn aplicativos_e_teclado_de_fabrica() {
        let board = crate::apps::Board::default();
        let sys = environment(&board);
        let mut desk = Desktop::new(1280, 720, 1, Personal::default());
        assert!(desk.br());
        for (x, app) in [(530, Navegador), (898, Lixeira)] {
            let r = desk.tile(app);
            assert_eq!(r.cx(), x);
            assert_eq!(desk.menu(x, 676), Some(app));
        }
        desk.key(0x11, &sys);
        for ch in b"navega" {
            desk.key(*ch, &sys);
        }
        desk.key(13, &sys);
        assert_eq!(desk.windows.top(), Some(Navegador));
        assert_eq!(desk.tools.web.page().title(), "Início");
        desk.key(0x13, &sys);
        for ch in "set-content ação.html <h1>Pão</h1>\n".chars() {
            desk.key(ch as u8, &sys);
        }
        desk.key(0x19, &sys);
        for ch in "arquivo:///ação.html\n".chars() {
            desk.key(ch as u8, &sys);
        }
        assert_eq!(desk.tools.web.page().title(), "Pão");
        desk.key(0x13, &sys);
        for ch in "rm ação.html\n".chars() {
            desk.key(ch as u8, &sys);
        }
        desk.key(0x1a, &sys);
        assert_eq!(desk.shell.trash_count(), 1);
        desk.switch(1, &sys);
        assert_eq!(desk.shell.trash_count(), 0);
        assert_eq!(desk.tools.web.page().title(), "Início");
        desk.switch(0, &sys);
        assert_eq!(desk.tools.web.page().title(), "Pão");
        assert_eq!(desk.windows.top(), Some(Lixeira));
        desk.key(13, &sys);
        assert_eq!(desk.shell.read_local("/ação.html"), Some("<h1>Pão</h1>"));
    }
    #[test]
    fn mudar_superficie_exige_novo_duplo_clique() {
        let mut board = crate::apps::Board::default();
        board.start(include_bytes!("../tests/windows/janela.exe"));
        let sys = environment(&board);
        let mut desk = Desktop::new(1024, 768, u64::MAX, Personal::default());
        desk.pick(1, 0, &sys);
        desk.pick(1, 3, &sys);
        assert!(desk.showing.is_none());
        desk.pick(1, 3, &sys);
        assert_eq!(
            desk.showing
                .as_ref()
                .unwrap()
                .title
                .as_ref()
                .unwrap()
                .text(),
            "Janela Win64"
        );
        desk.key(0x14, &sys);
        assert!(desk.windows.top().is_none());
        desk.key(10, &sys);
        assert_eq!(desk.showing.as_ref().unwrap().status, Some(1));
        desk.key(27, &sys);
        assert!(desk.showing.is_none());
        desk.key(0x11, &sys);
        for ch in b"EXE" {
            desk.key(*ch, &sys);
        }
        assert_eq!(desk.results(&sys)[0], Some(Item::File(1)));
        desk.key(10, &sys);
        assert!(desk.showing.is_some());
        assert!(desk.windows.top().is_none());
    }
    #[test]
    fn notas_utf8_e_janelas_recortadas_em_modo_compacto() {
        let board = crate::apps::Board::default();
        let sys = environment(&board);
        let mut desk = Desktop::new(640, 480, 600, Personal::default());
        let mut pixels = vec![0x12345678; 648 * 481];
        for c in 0..480 {
            assert!(desk.user.note.push(if c % 20 == 0 { 10 } else { 0xe7 }));
        }
        for app in DOCK {
            desk.open(app, &sys);
            desk.windows.command(app, Control::Maximize);
        }
        desk.render(&mut pixels, 648, &sys);
        assert!(pixels
            .chunks(648)
            .all(|r| r[640..].iter().all(|x| *x == 0x12345678)));
        assert!(pixels[648 * 480..].iter().all(|x| *x == 0x12345678));
        for _ in 0..480 {
            assert!(desk.user.note.push(8));
        }
        assert!(desk.user.note.string().is_empty());
    }
}
