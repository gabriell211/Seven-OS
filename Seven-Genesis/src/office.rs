//! Uma fila paralela e até quatro dispositivos IP por sessão.
//! Nenhum documento é enviado por detecção ou durante a inicialização.
use crate::personal::Text;
use alloc::{format, vec, vec::Vec};
use core::net::Ipv4Addr;
#[path = "scan.rs"]
mod scan;
#[cfg(not(test))]
use crate::{
    serial::{in8, out8},
    transport::Net,
};
pub use scan::Image;
const LPT: u16 = 0x378;
const INVALID: &str = "Resposta inválida";
const MAX: usize = 384 * 1024;
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Kind {
    #[default]
    Both,
    Print,
    Scan,
}
#[derive(Clone, Copy, Default)]
pub struct Device {
    pub ip: Option<Ipv4Addr>,
    pub kind: Kind,
    pub letter: bool,
    pub status: &'static str,
}
impl Device {
    pub fn name(&self) -> &'static str {
        match (self.ip, self.kind) {
            (None, _) => "Impressora local",
            (_, Kind::Both) => "Multifuncional",
            (_, Kind::Print) => "Impressora IP",
            (_, Kind::Scan) => "Scanner IP",
        }
    }
    pub fn prints(&self) -> bool {
        self.kind != Kind::Scan
    }
    pub fn scans(&self) -> bool {
        self.ip.is_some() && self.kind != Kind::Print
    }
    pub fn connection(&self) -> crate::console::Line {
        self.ip
            .map(|i| crate::console::Line::format(format_args!("{i}")))
            .unwrap_or_else(|| crate::console::Line::from("PCL · LPT1"))
    }
    pub fn paper(&self) -> &'static str {
        if self.letter {
            "Carta"
        } else {
            "A4"
        }
    }
}
#[derive(Default)]
pub struct Office {
    pub local: bool,
    pub waiting: bool,
    pub address: Text<15>,
    pub editing: bool,
    pub devices: [Device; 5],
    pub selected: usize,
    pub primary: usize,
    pub active: usize,
    pub removing: bool,
    pub confirm: bool,
    pub notice: &'static str,
    pub preview: Option<Image>,
}
impl Office {
    pub fn list(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.devices.len()).filter(|i| {
            if *i == 0 {
                self.local
            } else {
                self.devices[*i].ip.is_some()
            }
        })
    }
    pub fn printer(&self) -> Option<&Device> {
        self.list()
            .find(|&i| i == self.primary && self.devices[i].prints())
            .map(|i| &self.devices[i])
    }
    fn repair(&mut self) {
        if self.printer().is_none() {
            let first = self.list().find(|&i| self.devices[i].prints()).unwrap_or(0);
            self.primary = first;
        }
    }
    pub fn cycle_kind(&mut self) {
        let dev = &mut self.devices[self.selected];
        if dev.ip.is_none() {
            return;
        }
        dev.kind = match dev.kind {
            Kind::Both => Kind::Print,
            Kind::Print => Kind::Scan,
            Kind::Scan => Kind::Both,
        };
        self.preview = None;
        self.repair();
    }
    pub fn finish(&mut self, notice: &'static str) {
        self.waiting = false;
        self.notice = notice;
        self.devices[self.active].status = notice;
    }
    pub fn set_address(&mut self) {
        let Ok(ip) = self.address.string().parse::<Ipv4Addr>() else {
            self.notice = "IPv4 inválido";
            return;
        };
        if !ip.is_private() || matches!(ip.octets()[3], 0 | 255) {
            self.notice = "Use um IPv4 privado";
            return;
        }
        if self.devices.iter().any(|d| d.ip == Some(ip)) {
            self.notice = "IP já adicionado";
            return;
        }
        let Some(index) = (1..5).find(|&i| self.devices[i].ip.is_none()) else {
            self.notice = "Lista cheia";
            return;
        };
        self.devices[index] = Device {
            ip: Some(ip),
            ..Default::default()
        };
        self.editing = false;
        self.repair();
        self.notice = "Dispositivo adicionado";
    }
    pub fn remove(&mut self) {
        if self.selected == 0 {
            return;
        }
        self.devices[self.selected] = Device::default();
        self.repair();
        self.removing = false;
        self.preview = None;
        self.selected = 0;
        self.notice = "Dispositivo removido";
    }
    #[cfg(not(test))]
    pub fn detect(&mut self) {
        // Ler o estado, sem pulso de seleção ou envio de dados.
        let status = unsafe { in8(LPT + 1) };
        self.local = status != 0xff && status & 0x18 == 0x18;
        if self.local {
            crate::log!("IMPRESSORA porta=LPT1");
        }
    }
}
fn latin(text: &str) -> impl Iterator<Item = u8> + '_ {
    text.chars().map(|c| match c {
        '\n' | ' '..='~' | '\u{a0}'..='ÿ' => c as u8,
        _ => b'?',
    })
}
fn pcl(text: &str, letter: bool) -> Vec<u8> {
    let mut out = b"\x1bE".to_vec();
    out.extend_from_slice(if letter { b"\x1b&l2A" } else { b"\x1b&l26A" });
    out.extend_from_slice(b"\x1b(0N\x1b(s0p10h12v0s0b3T");
    let mut col = 0;
    for c in latin(text) {
        if c == 10 || col >= 75 {
            out.extend_from_slice(b"\r\n");
            col = 0;
        }
        if c != 10 {
            out.push(c);
            col += 1;
        }
    }
    out.extend_from_slice(b"\x0c\x1bE");
    out
}
#[cfg(not(test))]
pub fn local(text: &str, letter: bool) -> &'static str {
    let wait = || {
        let start = crate::timer::millis();
        for _ in 0..100_000 {
            let s = unsafe { in8(LPT + 1) };
            if s == 255 || s & 0x38 != 0x18 {
                return false;
            }
            if s & 128 != 0 {
                return true;
            }
            if crate::timer::millis() - start > 60 {
                break;
            }
        }
        false
    };
    for b in pcl(text, letter) {
        if !wait() {
            return "Falha na porta LPT1";
        }
        unsafe {
            out8(LPT + 2, 12);
            out8(LPT, b);
            out8(LPT + 2, 13);
            out8(LPT + 2, 12);
        }
    }
    if !wait() {
        return "Envio incompleto";
    }
    crate::log!("IMPRESSORA envio=LPT1");
    "Enviado à porta LPT1"
}
fn attr(v: &mut Vec<u8>, tag: u8, name: &str, value: &str) {
    v.push(tag);
    for s in [name, value] {
        v.extend_from_slice(&(s.len() as u16).to_be_bytes());
        v.extend_from_slice(s.as_bytes());
    }
}
fn ipp(ip: Ipv4Addr, text: &str, letter: bool) -> Vec<u8> {
    use core::fmt::Write;
    let mut v = vec![1, 1, 0, 2, 0, 0, 0, 1, 1];
    attr(&mut v, 71, "attributes-charset", "utf-8");
    attr(&mut v, 72, "attributes-natural-language", "pt-br");
    attr(
        &mut v,
        69,
        "printer-uri",
        &format!("ipp://{ip}:631/ipp/print"),
    );
    attr(&mut v, 73, "document-format", "application/postscript");
    v.push(2);
    attr(
        &mut v,
        68,
        "media",
        if letter {
            "na_letter_8.5x11in"
        } else {
            "iso_a4_210x297mm"
        },
    );
    v.push(3);
    let (w, h) = if letter { (612, 792) } else { (595, 842) };
    let mut ps=format!("%!PS-Adobe-3.0\n<< /PageSize [{w} {h}] >> setpagedevice\n/Courier findfont dup length dict begin {{ 1 index /FID ne {{def}} {{pop pop}} ifelse }} forall /Encoding ISOLatin1Encoding def currentdict end /Latin exch definefont 11 scalefont setfont\n");
    let mut y = h - 48;
    let mut col = 0;
    // Hexadecimal evita interpretar texto da nota como código PostScript.
    for b in latin(text).chain([10]) {
        if col == 74 || b == 10 {
            if col != 0 {
                ps.push_str("> show\n");
            }
            col = 0;
            y -= 15;
            if b == 10 {
                continue;
            }
        }
        if col == 0 {
            if y < 48 {
                ps.push_str("showpage\n");
                y = h - 48;
            }
            let _ = write!(ps, "48 {y} moveto <");
        }
        let _ = write!(ps, "{b:02x}");
        col += 1;
    }
    ps.push_str("showpage\n%%EOF\n");
    v.extend_from_slice(ps.as_bytes());
    v
}
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?><scan:ScanSettings xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm"><pwg:Version>2.0</pwg:Version><scan:Intent>Preview</scan:Intent><pwg:ScanRegions><pwg:ScanRegion><pwg:Height>3300</pwg:Height><pwg:Width>2400</pwg:Width><pwg:XOffset>0</pwg:XOffset><pwg:YOffset>0</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions><pwg:DocumentFormat>image/png</pwg:DocumentFormat><pwg:InputSource>Platen</pwg:InputSource><scan:ColorMode>Grayscale8</scan:ColorMode><scan:XResolution>75</scan:XResolution><scan:YResolution>75</scan:YResolution></scan:ScanSettings>"#;
#[derive(PartialEq, Clone, Copy)]
enum Stage {
    Print,
    Scan,
    Fetch,
}
type Check<T> = Result<T, &'static str>;
pub struct Job {
    ip: Ipv4Addr,
    stage: Stage,
    deadline: i64,
    request: Vec<u8>,
    pos: usize,
    response: Vec<u8>,
}
fn path(location: &str, ip: Ipv4Addr) -> Check<&str> {
    let value = location
        .strip_prefix(&format!("http://{ip}:80"))
        .or_else(|| location.strip_prefix(&format!("http://{ip}")))
        .unwrap_or(location);
    let id = value.strip_prefix("/eSCL/ScanJobs/").ok_or(INVALID)?;
    if id.is_empty()
        || id.len() > 96
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(INVALID);
    }
    Ok(value)
}
type Reply<'a> = (u16, &'a str, &'a str, &'a [u8]);
fn response(buf: &[u8]) -> Check<Option<Reply<'_>>> {
    let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if buf.len() < 4096 {
            Ok(None)
        } else {
            Err(INVALID)
        };
    };
    if end > 4096 {
        return Err(INVALID);
    }
    let mut headers = core::str::from_utf8(&buf[..end])
        .map_err(|_| INVALID)?
        .split("\r\n");
    let mut status = headers.next().ok_or(INVALID)?.split_ascii_whitespace();
    if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
        return Err(INVALID);
    }
    let code = status
        .next()
        .ok_or(INVALID)?
        .parse::<u16>()
        .map_err(|_| INVALID)?;
    let (mut len, mut location, mut mime) = (None, "", "");
    for line in headers {
        let (key, value) = line.split_once(':').ok_or(INVALID)?;
        let value = value.trim();
        if key.eq_ignore_ascii_case("Transfer-Encoding") {
            return Err(INVALID);
        }
        if key.eq_ignore_ascii_case("Content-Length") {
            if len.is_some() {
                return Err(INVALID);
            }
            len = Some(value.parse::<usize>().map_err(|_| INVALID)?);
        }
        if key.eq_ignore_ascii_case("Location") {
            location = value;
        }
        if key.eq_ignore_ascii_case("Content-Type") {
            mime = value.split(';').next().unwrap_or("");
        }
    }
    let len = len.ok_or(INVALID)?;
    let body = &buf[end + 4..];
    if len > MAX - end - 4 || body.len() > len {
        return Err(INVALID);
    }
    Ok((body.len() == len).then_some((code, location, mime, body)))
}
#[cfg(not(test))]
impl Job {
    fn send(&mut self, net: &mut Net, route: &str, mime: &str, body: &[u8]) -> Check<()> {
        let method = if body.is_empty() { "GET" } else { "POST" };
        let port = if self.stage == Stage::Print { 631 } else { 80 };
        let mut bytes = format!(
            "{method} {route} HTTP/1.1\r\nHost: {}:{port}\r\nConnection: close\r\n",
            self.ip
        );
        if !body.is_empty() {
            bytes.push_str(&format!(
                "Content-Type: {mime}\r\nContent-Length: {}\r\n",
                body.len()
            ));
        }
        bytes.push_str("\r\n");
        self.request = bytes.into_bytes();
        self.request.extend_from_slice(body);
        self.pos = 0;
        self.response.clear();
        net.start(&self.ip.to_string(), port)
    }
    pub fn start(net: &mut Net, ip: Ipv4Addr, note: Option<&str>, letter: bool) -> Check<Self> {
        let mut j = Self {
            ip,
            stage: Stage::Scan,
            deadline: crate::timer::millis() + 30000,
            request: Vec::new(),
            pos: 0,
            response: Vec::new(),
        };
        if let Some(text) = note {
            j.stage = Stage::Print;
            j.send(net, "/ipp/print", "application/ipp", &ipp(ip, text, letter))?;
        } else {
            j.send(net, "/eSCL/ScanJobs", "text/xml", XML.as_bytes())?;
        }
        Ok(j)
    }
    pub fn step(&mut self, net: &mut Net, office: &mut Office) -> Check<bool> {
        let now = crate::timer::millis();
        net.poll(now);
        if now >= self.deadline {
            return Err("Tempo esgotado");
        }
        if let Some(e) = net.error() {
            return Err(e);
        }
        self.pos += net.write(&self.request[self.pos..]);
        let mut bytes = [0u8; 4096];
        let n = net.read(&mut bytes);
        if n == 0 && !net.closed() {
            return Ok(false);
        }
        if self.response.len() + n > MAX {
            return Err("Prévia muito grande");
        }
        self.response.extend_from_slice(&bytes[..n]);
        let Some((code, location, mime, body)) = response(&self.response)? else {
            return if net.closed() {
                Err(INVALID)
            } else {
                Ok(false)
            };
        };
        if self.pos != self.request.len() {
            return Err(INVALID);
        }
        match self.stage {
            Stage::Scan if code == 201 => {
                let url = format!("{}/NextDocument", path(location, self.ip)?);
                self.stage = Stage::Fetch;
                self.send(net, &url, "", &[])?;
                Ok(false)
            }
            Stage::Fetch if code == 200 && mime == "image/png" => {
                let img = scan::decode(body).ok_or("Formato incompatível")?;
                crate::log!("SCANNER imagem={}x{}", img.w, img.h);
                office.preview = Some(img);
                office.notice = "Prévia recebida";
                Ok(true)
            }
            Stage::Print
                if code == 200
                    && mime == "application/ipp"
                    && body.len() >= 9
                    && matches!(body[0], 1 | 2)
                    && body[2] == 0
                    && body[4..8] == [0, 0, 0, 1]
                    && body.last() == Some(&3) =>
            {
                crate::log!("IMPRESSORA envio=IPP");
                office.notice = "Aceito pela impressora";
                Ok(true)
            }
            _ => Err("Pedido recusado"),
        }
    }
}
#[cfg(not(test))]
use alloc::string::ToString;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferencias_independentes_e_retorno_ao_padrao() {
        let mut o = Office::default();
        for ip in ["10.0.0.1", "10.0.0.2", "10.0.0.2", "8.8.8.8"] {
            o.address = Default::default();
            for b in ip.bytes() {
                o.address.push(b);
            }
            o.set_address();
        }
        assert_eq!(o.list().count(), 2);
        assert_eq!(o.primary, 1);
        o.selected = 1;
        o.devices[1].letter = true;
        o.cycle_kind();
        o.cycle_kind();
        assert_eq!(o.primary, 2);
        assert_eq!(o.printer().unwrap().paper(), "A4");
        o.selected = 2;
        o.remove();
        assert!(o.printer().is_none());
        o.selected = 1;
        o.cycle_kind();
        assert_eq!(o.printer().unwrap().paper(), "Carta");
    }
    #[test]
    fn recusa_redirecionamento_e_tamanho_duplo() {
        let ip = "10.0.2.90".parse().unwrap();
        assert!(path("http://10.0.2.90/eSCL/ScanJobs/abc-1", ip).is_ok());
        for s in [
            "http://10.0.2.91/eSCL/ScanJobs/1",
            "/eSCL/ScanJobs/..",
            "/eSCL/ScanJobs/1\r\nX",
            "/eSCL/ScanJobs/",
        ] {
            assert!(path(s, ip).is_err());
        }
        assert!(
            response(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nx")
                .is_err()
        );
    }
    #[test]
    fn impressao_nao_interpreta_comandos() {
        let data = ipp("192.168.1.2".parse().unwrap(), ") showpage (", false);
        assert!(!data.windows(12).any(|x| x == b") showpage ("));
        assert!(pcl("ação\x1b", true).ends_with(b"a\xe7\xe3o?\x0c\x1bE"));
    }
}
