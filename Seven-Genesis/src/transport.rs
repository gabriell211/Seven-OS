//! Uma interface IPv4, um cliente DHCP e uma sessão TCP solicitada pelo navegador.
//! As consultas são limitadas por rodada e não esperam respostas da rede.
#![forbid(unsafe_code)]
extern crate alloc;

use self::alloc::{vec, vec::Vec};
use crate::{net_card::Card, net_device::Adapter};
use smoltcp::{
    config::DNS_MAX_SERVER_COUNT,
    iface::{Config, Interface, PollIngressSingleResult, SocketHandle, SocketSet, SocketStorage},
    socket::{dhcpv4, dns, tcp},
    time::Instant,
    wire::{DnsQueryType, EthernetAddress, IpAddress, IpCidr, Ipv4Address, Ipv4Cidr},
};

const BUFFER: usize = 32 * 1024;
const INGRESS_LIMIT: usize = 12;
type Check = Result<(), &'static str>;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Lease {
    address: Ipv4Cidr,
    router: Option<Ipv4Address>,
    servers: [IpAddress; DNS_MAX_SERVER_COUNT],
    count: usize,
}

fn unicast(addr: &Ipv4Address) -> bool {
    !addr.is_unspecified() && !addr.is_multicast() && !addr.is_broadcast() && !addr.is_loopback()
}

impl Lease {
    fn from_dhcp(config: dhcpv4::Config<'_>) -> Option<Self> {
        if !unicast(&config.address.address()) {
            return None;
        }
        let mut servers = [IpAddress::Ipv4(Ipv4Address::UNSPECIFIED); DNS_MAX_SERVER_COUNT];
        let mut count = 0;
        for ip in config
            .dns_servers
            .into_iter()
            .filter(unicast)
            .take(servers.len())
        {
            servers[count] = IpAddress::Ipv4(ip);
            count += 1;
        }
        Some(Self {
            address: config.address,
            router: config.router.filter(unicast),
            servers,
            count,
        })
    }
}

#[derive(Clone, Copy)]
enum Session {
    Idle,
    Resolving(dns::QueryHandle, u16),
    Connecting,
    Stream,
    Failed(&'static str),
}

pub struct Net {
    device: Adapter,
    iface: Interface,
    sockets: SocketSet<'static>,
    dhcp: SocketHandle,
    dns: SocketHandle,
    tcp: SocketHandle,
    lease: Option<Lease>,
    session: Session,
    port: u16,
    carrier: bool,
}

/// Uma vez no boot. Os buffers pertencem à pilha durante toda a vida do kernel.
pub fn new(card: Card, seed: u64) -> Net {
    let mut device = Adapter::new(card);
    let mut config = Config::new(EthernetAddress(device.mac()).into());
    config.random_seed = seed;
    let iface = Interface::new(config, &mut device, Instant::from_millis(0));
    let storage = (0..3)
        .map(|_| SocketStorage::EMPTY)
        .collect::<Vec<_>>()
        .leak();
    let mut sockets = SocketSet::new(storage);
    let dhcp = sockets.add(dhcpv4::Socket::new());
    let dns = sockets.add(dns::Socket::new(&[], vec![None].leak()));
    let buffer = || tcp::SocketBuffer::new(vec![0u8; BUFFER].leak());
    let tcp = sockets.add(tcp::Socket::new(buffer(), buffer()));
    Net {
        device,
        iface,
        sockets,
        dhcp,
        dns,
        tcp,
        lease: None,
        session: Session::Idle,
        port: 0xc000 | seed as u16,
        carrier: false,
    }
}

fn valid_name(host: &str) -> bool {
    let name = host.strip_suffix('.').unwrap_or(host);
    name.len() <= 253
        && name.bytes().any(|b| b.is_ascii_alphabetic())
        && name.split('.').all(|s| {
            (1..=63).contains(&s.len())
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl Net {
    pub fn renew(&mut self) {
        self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).reset();
        self.configure(None);
    }

    pub fn details(&self) -> [crate::console::Line; 3] {
        use crate::console::Line;
        let Some(lease) = self.lease else {
            return core::array::from_fn(|_| Line::from("Indisponível"));
        };
        [
            Line::format(format_args!("{}", lease.address)),
            lease.router.map_or_else(
                || Line::from("Ausente"),
                |ip| Line::format(format_args!("{ip}")),
            ),
            if lease.count > 0 {
                Line::format(format_args!("{}", lease.servers[0]))
            } else {
                Line::from("Ausente")
            },
        ]
    }

    pub fn linked(&self) -> bool {
        self.device.link()
    }

    /// Uma concessão sem servidor DNS ainda permite destinos IPv4 numéricos.
    pub fn ready(&self) -> bool {
        self.lease.is_some() && self.linked()
    }

    fn tcp(&self) -> &tcp::Socket<'static> {
        self.sockets.get(self.tcp)
    }

    fn configure(&mut self, lease: Option<Lease>) {
        if self.lease == lease {
            return;
        }
        // Uma renovação com a mesma configuração mantém a sessão ativa.
        // Se o endereço mudou, não reaproveitar a conexão ou a consulta antiga.
        match self.session {
            Session::Resolving(..) | Session::Connecting => {
                self.stop();
                self.session = Session::Failed("A configuração de rede mudou");
            }
            Session::Stream => {
                // Mesmo após abortar, smoltcp ainda permite drenar a fila RX.
                self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
            }
            _ => {}
        }
        self.lease = lease;
        self.iface.update_ip_addrs(|addrs| {
            addrs.clear();
            if let Some(l) = lease {
                let _ = addrs.push(IpCidr::Ipv4(l.address));
            }
        });
        self.iface.routes_mut().remove_default_ipv4_route();
        if let Some(router) = lease.and_then(|l| l.router) {
            let _ = self.iface.routes_mut().add_default_ipv4_route(router);
        }
        let servers = lease.as_ref().map_or(&[][..], |l| &l.servers[..l.count]);
        self.sockets
            .get_mut::<dns::Socket>(self.dns)
            .update_servers(servers);
    }

    /// ms é o tempo monotônico em milissegundos, contado desde o boot.
    pub fn poll(&mut self, ms: i64) {
        let carrier = self.linked();
        if self.carrier != carrier {
            self.carrier = carrier;
            self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).reset();
            self.configure(None);
        }
        if !carrier {
            return;
        }
        let now = Instant::from_millis(ms);
        for _ in 0..INGRESS_LIMIT {
            if matches!(
                self.iface
                    .poll_ingress_single(now, &mut self.device, &mut self.sockets),
                PollIngressSingleResult::None
            ) {
                break;
            }
        }
        let event = self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).poll();
        if let Some(event) = event {
            let lease = match event {
                dhcpv4::Event::Configured(config) => Lease::from_dhcp(config),
                dhcpv4::Event::Deconfigured => None,
            };
            self.configure(lease);
        }
        if let Session::Resolving(query, port) = self.session {
            self.resolve(query, port);
        }
        self.iface
            .poll_egress(now, &mut self.device, &mut self.sockets);
        if matches!(self.session, Session::Connecting) {
            match self.tcp().state() {
                tcp::State::Established | tcp::State::CloseWait => self.session = Session::Stream,
                tcp::State::Closed => self.session = Session::Failed("Conexão TCP recusada"),
                _ => {}
            }
        }
    }

    /// Inicia a resolução ou o handshake e retorna sem bloquear.
    pub fn start(&mut self, host: &str, port: u16) -> Check {
        self.stop();
        let result = self.begin(host, port);
        if let Err(reason) = result {
            self.session = Session::Failed(reason);
        }
        result
    }

    fn begin(&mut self, host: &str, port: u16) -> Check {
        if !self.linked() {
            return Err("Cabo de rede desconectado");
        }
        let lease = self.lease.ok_or("Aguardando IPv4 por DHCP")?;
        if port == 0 {
            return Err("Porta TCP inválida");
        }
        if let Ok(ip) = host.parse::<Ipv4Address>() {
            return self.connect(ip, port);
        }
        if !valid_name(host) {
            return Err("Nome de servidor inválido");
        }
        if lease.count == 0 {
            return Err("DHCP sem servidor DNS");
        }
        let socket = self.sockets.get_mut::<dns::Socket>(self.dns);
        let query = socket
            .start_query(self.iface.context(), host, DnsQueryType::A)
            .map_err(|_| "Não foi possível iniciar o DNS")?;
        self.session = Session::Resolving(query, port);
        Ok(())
    }

    fn resolve(&mut self, query: dns::QueryHandle, port: u16) {
        let socket = self.sockets.get_mut::<dns::Socket>(self.dns);
        // O próprio smoltcp libera a vaga ao entregar o resultado definitivo.
        let ip = match socket.get_query_result(query) {
            Err(dns::GetQueryResultError::Pending) => return,
            Err(dns::GetQueryResultError::Failed) => None,
            Ok(addresses) => addresses.into_iter().find_map(|addr| match addr {
                IpAddress::Ipv4(ip) if unicast(&ip) => Some(ip),
                _ => None,
            }),
        };
        let result = ip
            .ok_or("DNS sem resposta IPv4")
            .and_then(|ip| self.connect(ip, port));
        if let Err(reason) = result {
            self.session = Session::Failed(reason);
        }
    }

    fn connect(&mut self, ip: Ipv4Address, port: u16) -> Check {
        let network = self.lease.ok_or("Sem endereço IPv4")?;
        if !unicast(&ip) || network.address.broadcast() == Some(ip) {
            return Err("Destino IPv4 inválido");
        }
        if !network.address.contains_addr(&ip) && network.router.is_none() {
            return Err("Sem rota para o servidor");
        }
        // Uma porta nova no intervalo dinâmico 49152..=65535 por tentativa.
        let local = self.port;
        self.port = self.port.wrapping_add(1) | 0xc000;
        self.sockets
            .get_mut::<tcp::Socket>(self.tcp)
            .connect(self.iface.context(), (ip, port), local)
            .map_err(|_| "Não foi possível iniciar o TCP")?;
        self.session = Session::Connecting;
        Ok(())
    }

    pub fn connected(&self) -> bool {
        matches!(self.session, Session::Stream) && self.tcp().may_recv()
    }

    pub fn error(&self) -> Option<&'static str> {
        match self.session {
            Session::Failed(reason) => Some(reason),
            Session::Stream
                if self.tcp().state() == tcp::State::Closed && !self.tcp().can_recv() =>
            {
                Some("Conexão TCP interrompida")
            }
            _ => None,
        }
    }

    pub fn closed(&self) -> bool {
        match self.session {
            Session::Resolving(..) | Session::Connecting => false,
            Session::Stream => !self.tcp().may_recv(),
            Session::Idle | Session::Failed(_) => true,
        }
    }

    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        if !matches!(self.session, Session::Stream) || !self.tcp().can_recv() {
            return 0;
        }
        self.sockets
            .get_mut::<tcp::Socket>(self.tcp)
            .recv_slice(buf)
            .unwrap_or(0)
    }

    pub fn write(&mut self, buf: &[u8]) -> usize {
        if !self.connected() || !self.tcp().can_send() {
            return 0;
        }
        self.sockets
            .get_mut::<tcp::Socket>(self.tcp)
            .send_slice(buf)
            .unwrap_or(0)
    }

    pub fn stop(&mut self) {
        if let Session::Resolving(query, _) = self.session {
            self.sockets
                .get_mut::<dns::Socket>(self.dns)
                .cancel_query(query);
        }
        self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
        self.session = Session::Idle;
    }
}
