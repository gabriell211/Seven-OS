//! Uma navegação por vez. O PIT devolve o controle à interface entre lotes.
//! Nenhum cookie, credencial, URL ou conteúdo do usuário segue para a serial.
#![forbid(unsafe_code)]
use crate::{
    browser::Browser,
    http::{self, Response},
    net_card,
    secure_stream::Stream,
    timer,
    transport::{self, Net},
};
use alloc::{boxed::Box, vec};

type Result<T> = core::result::Result<T, &'static str>;
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Address,
    Connect,
    #[cfg(genesis_lab_ca)]
    Tunnel,
    Fetch,
}

pub struct Client {
    net: Net,
    job: Option<crate::office::Job>,
    tls: Option<Stream>,
    request: Box<[u8]>,
    response: Box<[u8]>,
    sent: usize,
    len: usize,
    received: usize,
    phase: Phase,
    deadline: i64,
    redirects: u8,
    online: bool,
    linked: bool,
}

impl Client {
    pub fn new(card: net_card::Card) -> Option<Self> {
        let mut seed = [0u8; 8];
        if getrandom::getrandom(&mut seed).is_err() {
            crate::log!("REDE indisponivel fonte=RDRAND");
            return None;
        }
        Some(Self {
            job: None,
            net: transport::new(card, u64::from_ne_bytes(seed)),
            tls: None,
            request: vec![0; 4096].into_boxed_slice(),
            response: vec![0; http::MAX_RESPONSE].into_boxed_slice(),
            sent: 0,
            len: 0,
            received: 0,
            phase: Phase::Idle,
            deadline: 0,
            redirects: 0,
            online: false,
            linked: false,
        })
    }

    pub fn details(&self) -> [crate::console::Line; 3] {
        self.net.details()
    }
    pub fn renew(&mut self) -> bool {
        if self.busy() || !self.net.linked() {
            return false;
        }
        self.net.renew();
        self.online = false;
        crate::log!("REDE renovar DHCP");
        true
    }
    pub fn status(&self) -> &'static str {
        if self.online {
            "Ethernet · IPv4"
        } else if self.linked {
            "Obtendo endereço"
        } else {
            "Cabo desconectado"
        }
    }

    pub fn device(
        &mut self,
        ip: core::net::Ipv4Addr,
        note: Option<&str>,
        letter: bool,
    ) -> Result<()> {
        if self.busy() {
            return Err("Rede em uso");
        }
        self.job = Some(crate::office::Job::start(&mut self.net, ip, note, letter)?);
        Ok(())
    }
    pub fn device_tick(&mut self, office: &mut crate::office::Office) -> Option<bool> {
        let job = self.job.as_mut()?;
        match job.step(&mut self.net, office) {
            Ok(false) => return Some(false),
            Err(reason) => {
                office.notice = reason;
                crate::log!("MULTIFUNCIONAL falha");
            }
            Ok(true) => {}
        }
        self.net.stop();
        self.job = None;
        office.finish(office.notice);
        Some(true)
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.phase != Phase::Idle
    }
    pub fn cancel(&mut self) -> bool {
        if self.job.take().is_none() && self.phase == Phase::Idle {
            return false;
        }
        self.net.stop();
        self.tls = None;
        self.phase = Phase::Idle;
        self.request.fill(0);
        self.response.fill(0);
        true
    }
    pub fn open(&mut self, b: &mut Browser) {
        self.cancel();
        if http::parse_url(b.url()).is_ok() {
            b.loading();
            self.deadline = timer::millis() + 30_000;
            self.redirects = 0;
            self.phase = Phase::Address;
        }
    }

    pub fn poll(&mut self, b: &mut Browser, trust: &mut Option<bool>) -> bool {
        let now = timer::millis();
        self.net.poll(now);
        let linked = self.net.linked();
        let online = self.net.ready();
        let changed = self.online != online || self.linked != linked;
        if online != self.online {
            crate::log!("REDE ipv4={}", if online { "ativo" } else { "inativo" });
        }
        self.linked = linked;
        self.online = online;
        if self.phase == Phase::Idle {
            return changed;
        }
        match self.step(now, b, trust) {
            Ok(dirty) => dirty || changed,
            Err(reason) => {
                self.cancel();
                *trust = None;
                crate::log!("INTERNET erro {reason}");
                b.show_error(reason);
                true
            }
        }
    }

    fn prepare(&mut self, b: &Browser) -> Result<()> {
        let url = http::parse_url(b.url())?;
        if url.tls {
            let now = crate::clock::unix_time().ok_or("Relógio indisponível.")?;
            self.tls = Some(Stream::new(url.host, now)?);
        }
        self.sent = 0;
        self.received = 0;
        self.len = http::request(b.url(), &mut self.request)?;
        self.phase = Phase::Fetch;
        Ok(())
    }

    fn step(&mut self, now: i64, b: &mut Browser, trust: &mut Option<bool>) -> Result<bool> {
        if now >= self.deadline {
            return Err("O site demorou a responder.");
        }
        if !self.linked {
            return Err("Cabo de rede desconectado.");
        }
        if self.phase == Phase::Address {
            if !self.online {
                return Ok(false);
            }
            let url = http::parse_url(b.url())?;
            #[cfg(genesis_lab_ca)]
            if let Some(proxy) = option_env!("GENESIS_LAB_PROXY") {
                if !url.tls || url.port != 443 || url.host != "example.com" {
                    return Err("Site fora do ensaio de rede.");
                }
                let (host, port) = proxy.split_once(':').ok_or("Proxy de teste inválido.")?;
                self.net
                    .start(host, port.parse().map_err(|_| "Porta de teste inválida.")?)?;
            } else {
                self.net.start(url.host, url.port)?;
            }
            #[cfg(not(genesis_lab_ca))]
            self.net.start(url.host, url.port)?;
            self.phase = Phase::Connect;
        }
        if let Some(reason) = self.net.error() {
            return Err(reason);
        }
        if self.phase == Phase::Connect {
            if !self.net.connected() {
                return Ok(false);
            }
            #[cfg(genesis_lab_ca)]
            if option_env!("GENESIS_LAB_PROXY").is_some() {
                self.sent = 0;
                self.received = 0;
                self.phase = Phase::Tunnel;
            }
            if self.phase == Phase::Connect {
                self.prepare(b)?;
            }
        }
        #[cfg(genesis_lab_ca)]
        if self.phase == Phase::Tunnel {
            const TUNNEL: &[u8] =
                b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n";
            self.sent += self.net.write(&TUNNEL[self.sent..]);
            self.received += self.net.read(&mut self.response[self.received..4096]);
            let data = &self.response[..self.received];
            if !data.ends_with(b"\r\n\r\n") {
                if self.net.closed() || self.received == 4096 {
                    return Err("Proxy de teste indisponível.");
                }
                return Ok(false);
            }
            if !data.starts_with(b"HTTP/1.1 200 ") && !data.starts_with(b"HTTP/1.0 200 ") {
                return Err("Conexão recusada pelo proxy de teste.");
            }
            self.prepare(b)?;
        }
        let pending = &self.request[self.sent..self.len];
        let buf = &mut self.response[self.received..];
        let (n, eof) = if let Some(t) = self.tls.as_mut() {
            t.poll(&mut self.net)?;
            if t.connected() {
                self.sent += t.write(pending);
            }
            (t.read(buf), t.closed())
        } else {
            self.sent += self.net.write(pending);
            (self.net.read(buf), self.net.closed())
        };
        if n == 0 && !eof {
            return Ok(false);
        }
        if self.sent != self.len {
            return Err("O site interrompeu a solicitação.");
        }
        self.received += n;
        match http::response(&mut self.response[..self.received], eof)? {
            None if self.received == http::MAX_RESPONSE => Err("A resposta excedeu 64 KiB."),
            None => Ok(false),
            Some(Response::Redirect(location)) => {
                if self.redirects >= 3 {
                    return Err("Redirecionamentos em excesso.");
                }
                b.redirect(location)?;
                self.cancel();
                self.redirects += 1;
                self.phase = Phase::Address;
                Ok(true)
            }
            Some(Response::Page(page)) => {
                b.receive_html(&page);
                let tls = self.tls.is_some();
                *trust = Some(tls);
                crate::log!(
                    "INTERNET pagina tls={tls} bytes={} linhas={}",
                    page.len(),
                    b.page().rows().len()
                );
                self.cancel();
                Ok(true)
            }
        }
    }
}
