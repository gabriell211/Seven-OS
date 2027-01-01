//! Adaptação Ethernet para smoltcp 0.14. Os tokens nunca expõem a memória DMA.
#![forbid(unsafe_code)]
use crate::net_card::Card;
use smoltcp::{
    phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken},
    time::Instant,
};

// Cabeçalho Ethernet e MTU IPv4. O FCS é responsabilidade do controlador.
const MTU: usize = 14 + 1500;

pub struct Adapter {
    card: Card,
    incoming: [u8; MTU],
    outgoing: [u8; MTU],
}

impl Adapter {
    pub fn new(card: Card) -> Self {
        Self {
            card,
            incoming: [0; MTU],
            outgoing: [0; MTU],
        }
    }

    pub fn mac(&self) -> [u8; 6] {
        self.card.mac()
    }

    pub fn link(&self) -> bool {
        self.card.link()
    }
}

pub struct Received<'a>(&'a [u8]);

pub struct Transmit<'a> {
    card: &'a mut Card,
    buffer: &'a mut [u8; MTU],
}

impl Device for Adapter {
    type RxToken<'a> = Received<'a>;
    type TxToken<'a> = Transmit<'a>;

    fn receive(&mut self, _: Instant) -> Option<(Received<'_>, Transmit<'_>)> {
        let n = self.card.receive(&mut self.incoming)?;
        let rx = Received(&self.incoming[..n]);
        let tx = Transmit {
            card: &mut self.card,
            buffer: &mut self.outgoing,
        };
        Some((rx, tx))
    }

    fn transmit(&mut self, _: Instant) -> Option<Transmit<'_>> {
        self.link().then_some(Transmit {
            card: &mut self.card,
            buffer: &mut self.outgoing,
        })
    }

    fn capabilities(&self) -> DeviceCapabilities {
        // Por padrão, a pilha gera e verifica os checksums IPv4, TCP, UDP e ICMP.
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ethernet;
        caps.max_transmission_unit = MTU;
        caps.max_burst_size = Some(4);
        caps
    }
}

impl RxToken for Received<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}

impl TxToken for Transmit<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        // A pilha dimensiona o quadro segundo a MTU anunciada. Nunca enviar
        // parte de um quadro ou bytes remanescentes da transmissão anterior.
        let Some(frame) = self.buffer.get_mut(..len) else {
            return f(&mut []);
        };
        frame.fill(0);
        let result = f(frame);
        // TxToken devolve apenas o resultado de f. Uma falha local equivale
        // à perda do pacote, sem repetir a operação dentro deste token.
        let _ = self.card.send(frame);
        result
    }
}
