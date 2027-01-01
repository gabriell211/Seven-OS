//! Cliente TLS sem bloqueio para uma conexão HTTP/1.1 já estabelecida.
//! Nenhum dado de aplicação é exposto antes da validação pelo rustls.
//! O chamador fornece UTC na abertura, controla o prazo da requisição e
//! drena read() entre chamadas a poll(). Não há sessões nem 0-RTT.
#![forbid(unsafe_code)]

extern crate alloc;
use self::alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
use crate::transport::Net;
use core::time::Duration;
use rustls::{
    client::{Resumption, UnbufferedClientConnection},
    pki_types::{ServerName, UnixTime},
    time_provider::TimeProvider,
    unbuffered::ConnectionState,
    CertificateError, ClientConfig, Error, RootCertStore,
};

type Result<T> = core::result::Result<T, &'static str>;
const RECORD: usize = 16 * 1024;
const WIRE: usize = RECORD + 2048;
const INPUT: usize = 64 * 1024;
const TRUNCATED: &str = "Conexão TLS interrompida.";

#[derive(Debug)]
struct Clock(UnixTime);
impl TimeProvider for Clock {
    fn current_time(&self) -> Option<UnixTime> {
        Some(self.0)
    }
}

fn failure(error: Error) -> &'static str {
    use CertificateError::*;
    match error {
        Error::InvalidCertificate(Expired | ExpiredContext { .. }) => "Certificado vencido.",
        Error::InvalidCertificate(NotValidYet | NotValidYetContext { .. }) => {
            "Certificado ainda não válido."
        }
        Error::InvalidCertificate(NotValidForName | NotValidForNameContext { .. }) => {
            "Certificado não corresponde ao site."
        }
        Error::InvalidCertificate(UnknownIssuer) => "Emissor do certificado não confiável.",
        Error::InvalidCertificate(_) => "Certificado do site inválido.",
        Error::FailedToGetRandomBytes => "Fonte de aleatoriedade indisponível.",
        Error::FailedToGetCurrentTime => "Relógio indisponível.",
        _ => "Falha na conexão segura.",
    }
}

fn connect(host: &str, unix_secs: u64) -> Result<UnbufferedClientConnection> {
    if unix_secs == 0 {
        return Err("Relógio indisponível.");
    }
    let clock = Clock(UnixTime::since_unix_epoch(Duration::from_secs(unix_secs)));
    let name = ServerName::try_from(host)
        .map_err(|_| "Nome de servidor inválido.")?
        .to_owned();
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[cfg(genesis_lab_ca)]
    let roots = {
        // Só a imagem especial de testes recebe a raiz adicional. A validação
        // do nome, validade e assinatura do servidor continua obrigatória.
        let mut lab = roots;
        let der = include_bytes!(env!("GENESIS_LAB_CA_DER"));
        lab.add(rustls::pki_types::CertificateDer::from(der.as_slice()))
            .map_err(|_| "Raiz do laboratório inválida.")?;
        lab
    };
    // O alvo sem sistema operacional usa ring, sem grupos pós-quânticos.
    #[allow(deprecated, reason = "provedor ring do kernel com rustls 0.23")]
    let provider = rustls::crypto::ring::default_provider();
    let mut config = ClientConfig::builder_with_details(Arc::new(provider), Arc::new(clock))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(failure)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    config.resumption = Resumption::disabled();
    UnbufferedClientConnection::new(Arc::new(config), name).map_err(failure)
}

pub struct Stream {
    tls: UnbufferedClientConnection,
    input: Box<[u8]>,
    begin: usize,
    end: usize,
    wire: Box<[u8]>,
    sent: usize,
    encoded: usize,
    tx: Vec<u8>,
    rx: Vec<u8>,
    pos: usize,
    ready: bool,
    closing: bool,
    finished: bool,
    error: Option<&'static str>,
}

impl Stream {
    pub fn new(host: &str, unix_secs: u64) -> Result<Self> {
        Ok(Self {
            tls: connect(host, unix_secs)?,
            input: vec![0; INPUT].into_boxed_slice(),
            begin: 0,
            end: 0,
            wire: vec![0; WIRE].into_boxed_slice(),
            sent: 0,
            encoded: 0,
            tx: Vec::with_capacity(RECORD),
            rx: Vec::with_capacity(RECORD),
            pos: 0,
            ready: false,
            closing: false,
            finished: false,
            error: None,
        })
    }

    pub fn connected(&self) -> bool {
        self.ready && !self.closing && !self.closed()
    }
    pub fn closed(&self) -> bool {
        self.finished || self.error.is_some()
    }

    /// Enfileira até um registro. O envio efetivo ocorre no próximo poll().
    pub fn write(&mut self, buf: &[u8]) -> usize {
        if !self.connected() {
            return 0;
        }
        let n = buf.len().min(RECORD - self.tx.len());
        self.tx.extend_from_slice(&buf[..n]);
        n
    }
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let n = buf.len().min(self.rx.len() - self.pos);
        buf[..n].copy_from_slice(&self.rx[self.pos..self.pos + n]);
        self.pos += n;
        if self.pos == self.rx.len() {
            self.rx.clear();
            self.pos = 0;
        }
        n
    }

    pub fn poll(&mut self, net: &mut Net) -> Result<()> {
        if let Some(e) = self.error {
            return Err(e);
        }
        if !self.finished && self.rx.is_empty() {
            if let Err(e) = self.advance(net) {
                self.error = Some(e);
                self.rx.clear();
                return Err(e);
            }
        }
        Ok(())
    }

    fn advance(&mut self, net: &mut Net) -> Result<()> {
        // Ceder periodicamente o controle à mesa, mesmo com a rede sempre pronta.
        for _ in 0..24 {
            // Nunca passar ao próximo estado antes de escoar os bytes
            // já codificados. Uma escrita parcial preserva o sufixo exato.
            if self.sent < self.encoded {
                let n = net.write(&self.wire[self.sent..self.encoded]);
                self.sent += n;
                if self.sent < self.encoded {
                    if net.closed() {
                        if !self.closing {
                            return Err(TRUNCATED);
                        }
                        self.finished = true;
                    }
                    return Ok(());
                }
                self.sent = 0;
                self.encoded = 0;
            }
            let status = self
                .tls
                .process_tls_records(&mut self.input[self.begin..self.end]);
            let mut discard = status.discard;
            let mut receive = false;
            match status.state.map_err(failure)? {
                ConnectionState::EncodeTlsData(mut part) => {
                    self.encoded = part
                        .encode(&mut self.wire)
                        .map_err(|_| "Registro TLS grande demais.")?;
                }
                // Toda saída gerada por encode() já foi aceita pelo TCP.
                ConnectionState::TransmitTlsData(done) => done.done(),
                ConnectionState::BlockedHandshake => receive = true,
                ConnectionState::WriteTraffic(mut writer) => {
                    if self.closing {
                        self.encoded = writer
                            .queue_close_notify(&mut self.wire)
                            .map_err(|_| "Falha ao fechar TLS.")?;
                    } else {
                        self.ready = true;
                        if self.tx.is_empty() {
                            receive = true;
                        } else {
                            self.encoded = writer
                                .encrypt(&self.tx, &mut self.wire)
                                .map_err(|_| "Falha ao proteger a mensagem.")?;
                            self.tx.clear();
                        }
                    }
                }
                ConnectionState::ReadTraffic(mut reader) => {
                    if let Some(record) = reader.next_record() {
                        let record = record.map_err(failure)?;
                        if record.payload.len() > RECORD {
                            return Err("Resposta TLS grande demais.");
                        }
                        discard = discard.checked_add(record.discard).ok_or(TRUNCATED)?;
                        self.rx.extend_from_slice(record.payload);
                        self.ready = true;
                    }
                }
                ConnectionState::PeerClosed => {
                    self.closing = true;
                    self.finished = net.closed();
                }
                ConnectionState::Closed => self.finished = true,
                _ => return Err("Estado TLS sem suporte."),
            }
            // O rustls conserva os offsets do fragmento ainda incompleto.
            if discard > self.end - self.begin {
                return Err(TRUNCATED);
            }
            self.begin += discard;
            if self.finished || !self.rx.is_empty() {
                return Ok(());
            }
            if receive {
                if self.end == INPUT || self.begin == self.end {
                    self.input.copy_within(self.begin..self.end, 0);
                    self.end -= self.begin;
                    self.begin = 0;
                }
                if self.end == INPUT {
                    return Err("Negociação TLS grande demais.");
                }
                let n = net.read(&mut self.input[self.end..]);
                if n == 0 {
                    // EOF sem close_notify não comprova o fim da resposta.
                    return if net.closed() { Err(TRUNCATED) } else { Ok(()) };
                }
                self.end += n;
            }
        }
        Ok(())
    }
}
