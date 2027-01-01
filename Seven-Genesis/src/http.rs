//! Mensagens HTTP para o Seven Browser. O transporte, o DNS e a validação
//! de certificados ficam a cargo do chamador. Nenhuma função abre conexões.
#![forbid(unsafe_code)]

use alloc::{borrow::Cow, string::String};
use core::net::{Ipv4Addr, Ipv6Addr};
use encoding_rs::{Decoder, DecoderResult, Encoding, UTF_8, WINDOWS_1252};

pub const MAX_RESPONSE: usize = 64 * 1024;
const MAX_HEADERS: usize = 16 * 1024;
const MAX_URL: usize = 2048;
const BAD_URL: &str = "Endereço HTTP inválido";
const BAD_HEADER: &str = "Cabeçalho HTTP inválido";
const BAD_CHUNK: &str = "Bloco HTTP inválido";
const TOO_LARGE: &str = "Resposta HTTP acima de 64 KiB";
const INCOMPLETE: &str = "Resposta HTTP incompleta";
const ENCODING: &str = "Texto inválido ou codificação da página não suportada";
type Check<T> = Result<T, &'static str>;

#[derive(Debug, PartialEq, Eq)]
pub struct Url<'a> {
    pub host: &'a str,
    pub port: u16,
    pub tls: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Response<'a> {
    Page(Cow<'a, str>),
    Redirect(&'a str),
}

fn valid_dns(host: &str) -> bool {
    let name = host.strip_suffix('.').unwrap_or(host);
    if name.is_empty() || name.len() > 253 {
        return false;
    }
    if name.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return host.parse::<Ipv4Addr>().is_ok();
    }
    name.split('.').all(|s| {
        (1..=63).contains(&s.len())
            && !s.starts_with('-')
            && !s.ends_with('-')
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    })
}

fn authority(value: &str, tls: bool) -> Check<Url<'_>> {
    let (host, rest) = if let Some(v6) = value.strip_prefix('[') {
        let (host, rest) = v6.split_once(']').ok_or(BAD_URL)?;
        host.parse::<Ipv6Addr>().map_err(|_| BAD_URL)?;
        (host, rest)
    } else {
        let (host, rest) = value.split_at(value.find(':').unwrap_or(value.len()));
        if !valid_dns(host) {
            return Err(BAD_URL);
        }
        (host, rest)
    };
    let port = if rest.is_empty() {
        if tls {
            443
        } else {
            80
        }
    } else {
        let digits = rest.strip_prefix(':').ok_or(BAD_URL)?;
        if !(1..=5).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BAD_URL);
        }
        digits
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .ok_or(BAD_URL)?
    };
    Ok(Url { host, port, tls })
}

// Mantém os escapes no alvo da requisição. Fragmentos são locais.
fn target(path: &str) -> Check<&str> {
    let (resource, fragment) = path.split_once('#').unwrap_or((path, ""));
    for part in [resource, fragment] {
        let mut bytes = part.bytes();
        while let Some(c) = bytes.next() {
            if c == b'%' {
                let hi = char::from(bytes.next().ok_or(BAD_URL)?)
                    .to_digit(16)
                    .ok_or(BAD_URL)?;
                let lo = char::from(bytes.next().ok_or(BAD_URL)?)
                    .to_digit(16)
                    .ok_or(BAD_URL)?;
                if matches!(hi * 16 + lo, 0..=31 | 127) {
                    return Err(BAD_URL);
                }
            } else if !c.is_ascii_alphanumeric() && !b"-._~!$&'()*+,;=:@/?".contains(&c) {
                return Err(BAD_URL);
            }
        }
    }
    Ok(resource)
}

fn split_authority(s: &str) -> (&str, &str) {
    s.split_at(s.find(['/', '?', '#']).unwrap_or(s.len()))
}

fn parts(url: &str) -> Check<(Url<'_>, &str, &str)> {
    if url.len() > MAX_URL || !url.is_ascii() {
        return Err(BAD_URL);
    }
    let (scheme, rest) = url.split_once("://").ok_or(BAD_URL)?;
    let tls = scheme.eq_ignore_ascii_case("https");
    if !tls && !scheme.eq_ignore_ascii_case("http") {
        return Err(BAD_URL);
    }
    let (host, path) = split_authority(rest);
    Ok((authority(host, tls)?, host, target(path)?))
}

pub fn parse_url(url: &str) -> Result<Url<'_>, &'static str> {
    Ok(parts(url)?.0)
}

/// Formata um GET em forma de origem. Para HTTPS, envie somente pelo
/// transporte TLS autenticado para o host devolvido por parse_url.
pub fn request(url: &str, buffer: &mut [u8]) -> Result<usize, &'static str> {
    let (_, host, path) = parts(url)?;
    let fields = [
        "GET ",
        if path.starts_with('/') { "" } else { "/" },
        path,
        " HTTP/1.1\r\nHost: ",
        host,
        "\r\nUser-Agent: SevenBrowser\r\nAccept: text/html\r\n",
        "Accept-Encoding: identity\r\nAccept-Language: pt-BR\r\nConnection: close\r\n\r\n",
    ];
    let total = fields.iter().map(|s| s.len()).sum::<usize>();
    if total > buffer.len() {
        return Err("Sem espaço para a requisição HTTP");
    }
    let mut end = 0;
    for part in fields {
        buffer[end..end + part.len()].copy_from_slice(part.as_bytes());
        end += part.len();
    }
    Ok(total)
}

// O chamador resolve referências relativas contra a URL da resposta e
// decide se deve seguir o redirecionamento. Não reinterpretamos credenciais.
fn location(s: &str) -> Check<&str> {
    if s.is_empty() || s.len() > MAX_URL || !s.is_ascii() {
        return Err(BAD_URL);
    }
    if let Some(rest) = s.strip_prefix("//") {
        let (host, path) = split_authority(rest);
        authority(host, false)?;
        target(path)?;
    } else if split_authority(s).0.contains(':') {
        parse_url(s)?;
    } else {
        target(s)?;
    }
    Ok(s)
}

fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t'])
}

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn field(line: &str) -> Check<(&str, &str)> {
    let (key, value) = line.split_once(':').ok_or(BAD_HEADER)?;
    if !token(key) || !value.bytes().all(|b| matches!(b, b'\t' | 32..=126)) {
        return Err(BAD_HEADER);
    }
    Ok((key, trim(value)))
}

fn supported(encoding: &'static Encoding) -> bool {
    encoding == UTF_8 || encoding == WINDOWS_1252
}

fn check_mime(value: &str) -> Check<&'static Encoding> {
    let mut parts = value.split(';');
    if !trim(parts.next().ok_or(BAD_HEADER)?).eq_ignore_ascii_case("text/html") {
        return Err("Tipo de conteúdo diferente de HTML");
    }
    let mut charset = None;
    for item in parts {
        let (key, value) = item.split_once('=').ok_or(BAD_HEADER)?;
        let (key, value) = (trim(key), trim(value));
        let value = value
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(value);
        if !token(key) || !token(value) {
            return Err(BAD_HEADER);
        }
        if key.eq_ignore_ascii_case("charset") {
            if charset.is_some() {
                return Err(ENCODING);
            }
            // Rótulos da Web, incluindo latin1 e ISO-8859-1 como Windows-1252.
            let encoding = Encoding::for_label(value.as_bytes()).ok_or(ENCODING)?;
            if !supported(encoding) {
                return Err(ENCODING);
            }
            charset = Some(encoding);
        }
    }
    Ok(charset.unwrap_or(UTF_8))
}

fn status(line: &str) -> Check<bool> {
    let (version, rest) = line.split_once(' ').ok_or(BAD_HEADER)?;
    let code = rest.split_once(' ').map_or(rest, |(code, _)| code);
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1")
        || !rest.bytes().all(|c| matches!(c, b'\t' | 32..=126))
        || code.len() != 3
        || !code.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(BAD_HEADER);
    }
    match code.parse::<u16>().map_err(|_| BAD_HEADER)? {
        200 | 203 => Ok(false),
        301 | 302 | 303 | 307 | 308 => Ok(true),
        204 => Err("HTTP 204 sem conteúdo"),
        206 => Err("HTTP 206 com conteúdo parcial"),
        304 => Err("HTTP 304 sem página em cache"),
        400 => Err("HTTP 400 requisição inválida"),
        401 => Err("HTTP 401 autenticação exigida"),
        403 => Err("HTTP 403 acesso negado"),
        404 => Err("HTTP 404 página não encontrada"),
        429 => Err("HTTP 429 limite de requisições"),
        500 => Err("HTTP 500 erro do servidor"),
        502 => Err("HTTP 502 resposta inválida do servidor"),
        503 => Err("HTTP 503 serviço indisponível"),
        504 => Err("HTTP 504 tempo de espera esgotado"),
        code if code / 100 == 4 => Err("O servidor recusou a requisição HTTP"),
        code if code / 100 == 5 => Err("O servidor não concluiu a requisição HTTP"),
        _ => Err("Código HTTP não suportado"),
    }
}

#[derive(Default)]
struct Headers<'a> {
    length: Option<usize>,
    chunked: bool,
    redirect: Option<&'a str>,
    charset: Option<&'static Encoding>,
}

fn headers(raw: &[u8]) -> Check<Headers<'_>> {
    let mut lines = core::str::from_utf8(raw)
        .map_err(|_| BAD_HEADER)?
        .split("\r\n");
    let redirect = status(lines.next().ok_or(BAD_HEADER)?)?;
    let mut headers = Headers::default();
    let mut mime = None;
    let mut encoding = false;
    let mut destination = None;
    for line in lines {
        let (key, value) = field(line)?;
        if key.eq_ignore_ascii_case("Content-Length") {
            if headers.length.is_some() || !value.bytes().all(|c| c.is_ascii_digit()) {
                return Err(BAD_HEADER);
            }
            headers.length = Some(value.parse().map_err(|_| BAD_HEADER)?);
        } else if key.eq_ignore_ascii_case("Transfer-Encoding") {
            if headers.chunked || !value.eq_ignore_ascii_case("chunked") {
                return Err("Transferência HTTP não suportada");
            }
            headers.chunked = true;
        } else if key.eq_ignore_ascii_case("Content-Encoding") {
            if encoding || !value.eq_ignore_ascii_case("identity") {
                return Err("Codificação de conteúdo não suportada");
            }
            encoding = true;
        } else if key.eq_ignore_ascii_case("Content-Type") {
            if mime.replace(value).is_some() {
                return Err(BAD_HEADER);
            }
        } else if key.eq_ignore_ascii_case("Location") && destination.replace(value).is_some() {
            return Err(BAD_HEADER);
        }
    }
    if headers.chunked && headers.length.is_some() {
        return Err("Comprimento HTTP ambíguo");
    }
    if redirect {
        headers.redirect = Some(location(
            destination.ok_or("Redirecionamento sem destino")?,
        )?);
    } else {
        headers.charset = Some(check_mime(mime.ok_or("Tipo de conteúdo ausente")?)?);
    }
    Ok(headers)
}

fn line(data: &[u8]) -> Check<Option<(&str, usize)>> {
    let Some(n) = data.iter().position(|b| matches!(*b, b'\r' | b'\n')) else {
        return if data.len() > MAX_HEADERS {
            Err(BAD_CHUNK)
        } else {
            Ok(None)
        };
    };
    if n > MAX_HEADERS || data[n] != b'\r' {
        return Err(BAD_CHUNK);
    }
    match data.get(n + 1) {
        Some(b'\n') => Ok(Some((
            core::str::from_utf8(&data[..n]).map_err(|_| BAD_CHUNK)?,
            n + 2,
        ))),
        Some(_) => Err(BAD_CHUNK),
        None => Ok(None),
    }
}

fn chunk_length(line: &str) -> Check<usize> {
    let mut parts = line.split(';');
    let number = parts.next().ok_or(BAD_CHUNK)?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(BAD_CHUNK);
    }
    for extension in parts {
        let (name, value) = match extension.split_once('=') {
            Some((key, arg)) => (key, Some(trim(arg))),
            None => (extension, None),
        };
        if !token(trim(name)) {
            return Err(BAD_CHUNK);
        }
        if let Some(v) = value {
            let quoted = v.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            if !token(v)
                && !quoted.is_some_and(|v| {
                    v.bytes()
                        .all(|b| matches!(b, 32..=126) && !matches!(b, b'"' | b'\\'))
                })
            {
                return Err(BAD_CHUNK);
            }
        }
    }
    usize::from_str_radix(number, 16).map_err(|_| TOO_LARGE)
}

// O BOM e um caractere UTF-8 podem atravessar vários blocos. Validamos
// incrementalmente sem alocar nem alterar o buffer parcial. A contagem é em
// bytes de saída, porque um byte da página pode virar até três em UTF-8.
struct Validator {
    decoder: Decoder,
    remaining: usize,
}

impl Validator {
    fn feed(&mut self, mut input: &[u8], last: bool) -> Check<()> {
        let mut scratch = [0u8; 512];
        loop {
            let (result, read, written) =
                self.decoder
                    .decode_to_utf8_without_replacement(input, &mut scratch, last);
            // new_decoder detecta o BOM e poderia trocar para UTF-16.
            if !supported(self.decoder.encoding()) {
                return Err(ENCODING);
            }
            self.remaining = self.remaining.checked_sub(written).ok_or(TOO_LARGE)?;
            match result {
                DecoderResult::InputEmpty => return Ok(()),
                DecoderResult::OutputFull if read != 0 => input = &input[read..],
                _ => return Err(ENCODING),
            }
        }
    }
}

// A primeira passagem é somente de leitura, incluindo terminadores e campos
// finais. A segunda só copia para a esquerda e preserva os blocos por ler.
fn chunks(
    body: &mut [u8],
    budget: usize,
    charset: Option<&'static Encoding>,
    copy: bool,
) -> Check<Option<usize>> {
    let mut validator = charset.map(|encoding| Validator {
        decoder: encoding.new_decoder(),
        remaining: budget,
    });
    let mut read = 0;
    let mut written = 0;
    loop {
        let Some((row, len)) = line(&body[read..])? else {
            return Ok(None);
        };
        let n = chunk_length(row)?;
        read += len;
        if n == 0 {
            break;
        }
        // Dois bytes após o bloco e, no mínimo, o encerramento 0 CRLF CRLF.
        if n > budget.saturating_sub(read + 7) {
            return Err(TOO_LARGE);
        }
        let end = read + n;
        let Some(delimiter) = body.get(end..end + 2) else {
            return Ok(None);
        };
        if delimiter != b"\r\n" {
            return Err(BAD_CHUNK);
        }
        if copy {
            body.copy_within(read..end, written);
        } else if let Some(v) = &mut validator {
            v.feed(&body[read..end], false)?;
        }
        read = end + 2;
        written += n;
    }
    if let Some(v) = &mut validator {
        v.feed(&[], true)?;
        if v.remaining < body.len() - written {
            return Err(TOO_LARGE);
        }
    }
    let start = read;
    loop {
        let Some((row, len)) = line(&body[read..])? else {
            return Ok(None);
        };
        read += len;
        if read - start > MAX_HEADERS {
            return Err(BAD_HEADER);
        }
        if row.is_empty() {
            break;
        }
        let (key, _) = field(row)?;
        if [
            "Content-Length",
            "Transfer-Encoding",
            "Content-Encoding",
            "Content-Type",
            "Location",
            "Connection",
            "Host",
            "Trailer",
        ]
        .iter()
        .any(|k| key.eq_ignore_ascii_case(k))
        {
            return Err(BAD_HEADER);
        }
    }
    if read != body.len() {
        return Err("Dados após a resposta HTTP");
    }
    Ok(Some(written))
}

// O BOM inicial UTF-8 prevalece sobre o rótulo do servidor. Exigimos
// texto válido e nunca substituímos bytes inválidos silenciosamente.
fn decode<'a>(bytes: &'a [u8], charset: &'static Encoding, budget: usize) -> Check<Cow<'a, str>> {
    let (encoding, skip) = Encoding::for_bom(bytes).unwrap_or((charset, 0));
    let bytes = &bytes[skip..];
    if !supported(encoding) {
        return Err(ENCODING);
    }
    if encoding == UTF_8 || bytes.is_ascii() {
        return UTF_8
            .decode_without_bom_handling_and_without_replacement(bytes)
            .ok_or(ENCODING);
    }

    // O decodificador Windows-1252 exige até três posições livres para
    // emitir o próximo caractere, mesmo que só precise gravar um byte.
    let mut text = String::new();
    text.try_reserve_exact((bytes.len() * 3).min(budget + 2))
        .map_err(|_| "Sem memória para decodificar a página")?;
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let (result, read) = decoder.decode_to_string_without_replacement(bytes, &mut text, true);
    if result == DecoderResult::OutputFull || text.len() > budget {
        return Err(TOO_LARGE);
    }
    if result != DecoderResult::InputEmpty || read != bytes.len() {
        return Err(ENCODING);
    }
    Ok(Cow::Owned(text))
}

fn waiting<T>(eof: bool) -> Check<Option<T>> {
    if eof {
        Err(INCOMPLETE)
    } else {
        Ok(None)
    }
}

/// Recebe os bytes acumulados de uma única resposta. Em Ok(None) o
/// chamador pode acrescentar mais bytes ao mesmo buffer. Só uma página
/// chunked completa e válida é compactada no lugar.
pub fn response(data: &mut [u8], eof: bool) -> Result<Option<Response<'_>>, &'static str> {
    if data.len() > MAX_RESPONSE {
        return Err(TOO_LARGE);
    }
    let Some(end) = data.windows(4).position(|s| s == b"\r\n\r\n") else {
        if data.len() >= MAX_HEADERS {
            return Err(BAD_HEADER);
        }
        return waiting(eof);
    };
    let head_size = end + 4;
    if head_size > MAX_HEADERS {
        return Err(BAD_HEADER);
    }
    let (prefix, body) = data.split_at_mut(head_size);
    let head = headers(&prefix[..end])?;
    let budget = MAX_RESPONSE - head_size;
    let size = if head.chunked {
        let Some(n) = chunks(body, budget, head.charset, false)? else {
            return waiting(eof || body.len() == budget);
        };
        n
    } else if let Some(n) = head.length {
        if n > budget {
            return Err(TOO_LARGE);
        }
        if n < body.len() {
            return Err("Dados após a resposta HTTP");
        }
        if n > body.len() {
            return waiting(eof);
        }
        n
    } else if eof {
        body.len()
    } else {
        return Ok(None);
    };
    if let Some(url) = head.redirect {
        return Ok(Some(Response::Redirect(url)));
    }
    if head.chunked {
        chunks(body, budget, None, true)?;
    }
    let framing = body.len() - size;
    let text = decode(
        &body[..size],
        head.charset.ok_or(ENCODING)?,
        budget - framing,
    )?;
    Ok(Some(Response::Page(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n";
    const CHUNKS: &str = "Transfer-Encoding: chunked\r\n\r\n";

    #[test]
    fn enderecos_e_portas() {
        for (url, host, port, tls) in [
            ("https://exemplo.com.br", "exemplo.com.br", 443, true),
            ("http://localhost?busca=1", "localhost", 80, false),
            ("HTTP://10.0.2.2:8080/", "10.0.2.2", 8080, false),
            ("Https://[::1]:8443/a", "::1", 8443, true),
            ("https://[2001:db8::1]", "2001:db8::1", 443, true),
        ] {
            assert_eq!(parse_url(url), Ok(Url { host, port, tls }));
        }
    }

    #[test]
    fn recusa_enderecos_invalidos() {
        for url in [
            "https:///a",
            "file:///a",
            "https://nome@exemplo",
            "http://u:p@a",
            "http://::1/",
            "http://[exemplo]",
            "http://[::1]x",
            "http://127.0.0.256",
            "http://127.1",
            "http://ab..cd",
            "http://-ab",
            "http://a-.b",
            "https://site:",
            "https://site:+80",
            "https://site:0",
            "https://site:65536",
            "http://site/espaço",
            "http://site/a b",
            "http://site/a\r\nx:y",
            "http://site/%0D%0A",
            "http://site/%00",
            "http://site/%XX",
            "http://site/%a",
            "http://site/\\",
            "http://site/#a#b",
        ] {
            assert_eq!(parse_url(url), Err(BAD_URL), "{url}");
        }
        assert!(parse_url(&format!("http://{}.br", "a".repeat(64))).is_err());
        assert!(parse_url(&format!("https://x/{}", "a".repeat(MAX_URL))).is_err());
    }

    #[test]
    fn requisicao_sem_fragmento_nem_escrita_parcial() {
        let mut data = [0u8; 512];
        let url = "https://[::1]:8443?busca=a%20b#ancora";
        let n = request(url, &mut data).unwrap();
        let message = core::str::from_utf8(&data[..n]).unwrap();
        assert!(message.starts_with("GET /?busca=a%20b HTTP/1.1\r\nHost: [::1]:8443\r\n"));
        assert!(message.contains("\r\nAccept-Encoding: identity\r\n"));
        assert!(message.contains("\r\nAccept-Language: pt-BR\r\n"));
        assert!(message.ends_with("\r\nConnection: close\r\n\r\n"));
        data.fill(42);
        assert!(request(url, &mut data[..n - 1]).is_err());
        assert!(request("https://a/x%00", &mut data).is_err());
        assert_eq!(data, [42; 512]);
        let n = request("http://exemplo.org", &mut data).unwrap();
        assert!(data[..n].starts_with(b"GET / HTTP/1.1\r\nHost: exemplo.org\r\n"));
    }

    fn every_prefix(frame: &[u8], expected: &str) {
        for n in 0..frame.len() {
            let mut partial = frame[..n].to_vec();
            assert_eq!(response(&mut partial, false), Ok(None), "prefixo {n}");
            assert_eq!(partial, &frame[..n]);
            assert!(response(&mut partial, true).is_err(), "fim prematuro {n}");
            assert_eq!(partial, &frame[..n]);
        }
        for eof in [false, true] {
            let mut full = frame.to_vec();
            assert_eq!(
                response(&mut full, eof),
                Ok(Some(Response::Page(Cow::Borrowed(expected))))
            );
        }
    }

    #[test]
    fn tamanho_em_bytes_e_bom() {
        let frame = "HTTP/1.1 200 OK\r\ncontent-type: TEXT/HTML; Charset=\"UTF-8\"\r\n\
            Content-Encoding: identity\r\nContent-Length: 7\r\n\r\n\u{feff}Olá";
        every_prefix(frame.as_bytes(), "Olá");
    }

    fn html(label: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset={label}\r\n")
    }

    fn split_bytes(label: &str, body: &[u8]) -> Vec<u8> {
        let mut frame = format!("{}{CHUNKS}", html(label)).into_bytes();
        for &byte in body {
            frame.extend_from_slice(&[b'1', b'\r', b'\n', byte, b'\r', b'\n']);
        }
        frame.extend_from_slice(b"0\r\n\r\n");
        frame
    }

    #[test]
    fn rotulos_ocidentais_usam_o_mapeamento_da_web() {
        let body = b"<p>\x93A\xe7\xe3o\x94 \x80\x97caf\xe9</p>";
        let expected = "<p>“Ação” €—café</p>";
        for label in ["windows-1252", "\"LaTiN1\"", "ISO-8859-1", "cp1252"] {
            let mut data =
                format!("{}Content-Length: {}\r\n\r\n", html(label), body.len()).into_bytes();
            data.extend_from_slice(body);
            every_prefix(&data, expected);
            every_prefix(&split_bytes(label, body), expected);
            assert!(matches!(
                response(&mut data, false),
                Ok(Some(Response::Page(Cow::Owned(_))))
            ));
        }
    }

    #[test]
    fn todos_os_bytes_ocidentais_conferem_com_e_sem_blocos() {
        let body = (0..=255).collect::<Vec<u8>>();
        let mut raw = format!("{}\r\n", html("windows-1252")).into_bytes();
        raw.extend_from_slice(&body);
        let mut blocks = split_bytes("latin1", &body);
        let Some(Response::Page(text)) = response(&mut raw, true).unwrap() else {
            panic!()
        };
        assert_eq!(text.chars().count(), 256);
        assert_eq!(response(&mut blocks, false), Ok(Some(Response::Page(text))));

        let mut default = format!("{OK}\r\n").into_bytes();
        default.extend_from_slice(&body);
        assert_eq!(response(&mut default, true), Err(ENCODING));
    }

    #[test]
    fn bom_utf8_prevalece_e_apenas_o_primeiro_e_removido() {
        for label in ["utf8", "WINDOWS-1252"] {
            let body = "\u{feff}\u{feff}Ação 🌍";
            let expected = "\u{feff}Ação 🌍";
            let mut data = format!("{}\r\n{body}", html(label)).into_bytes();
            assert_eq!(
                response(&mut data, true),
                Ok(Some(Response::Page(Cow::Borrowed(expected))))
            );
            let mut chunks = split_bytes(label, body.as_bytes());
            every_prefix(&chunks, expected);
            assert!(matches!(
                response(&mut chunks, false),
                Ok(Some(Response::Page(Cow::Borrowed(_))))
            ));
        }
        // Sem BOM completo, a sequência ainda é um texto Windows-1252.
        every_prefix(&split_bytes("latin1", b"\xef\xbb"), "ï»");
        every_prefix(&split_bytes("latin1", b"\xffA"), "ÿA");
    }

    #[test]
    fn rejeita_bom_estranho_ou_utf8_invalido_sem_substituir_bytes() {
        for (label, body) in [
            ("latin1", b"\xff\xfeA\0".as_slice()),
            ("windows-1252", b"\xfe\xff\0A"),
            ("latin1", b"\xef\xbb\xbf\xe7"),
            ("utf-8", b"A\xe7\xe3o"),
            ("UTF8", b"\xe2\x82"),
            ("utf-8", b"\xc0\xaf"),
        ] {
            let mut raw = format!("{}\r\n", html(label)).into_bytes();
            raw.extend_from_slice(body);
            for mut frame in [raw, split_bytes(label, body)] {
                let original = frame.clone();
                assert_eq!(response(&mut frame, true), Err(ENCODING));
                assert_eq!(frame, original);
            }
        }
    }

    #[test]
    fn expansao_em_utf8_respeita_teto_com_cabecalhos_e_blocos() {
        let mut frame = format!("{}\r\n", html("iso-8859-1")).into_bytes();
        let body_size = MAX_RESPONSE - frame.len() - 2;
        frame.resize(frame.len() + body_size - 1, b'a');
        frame.push(0x80);
        let Some(Response::Page(text)) = response(&mut frame, true).unwrap() else {
            panic!()
        };
        assert_eq!(text.len(), body_size + 2);
        assert!(text.ends_with('€'));
        frame.push(b'x');
        assert_eq!(response(&mut frame, true), Err(TOO_LARGE));

        // Um bloco grande exige várias iterações de validação e conversão.
        let mut chunks = format!("{}{CHUNKS}6000\r\n", html("latin1")).into_bytes();
        chunks.resize(chunks.len() + 0x6000, 0x80);
        chunks.extend_from_slice(b"\r\n0\r\n\r\n");
        let original = chunks.clone();
        assert_eq!(response(&mut chunks, false), Err(TOO_LARGE));
        assert_eq!(chunks, original);
        let mut valid = format!("{}{CHUNKS}4000\r\n", html("latin1")).into_bytes();
        valid.resize(valid.len() + 0x4000, 0x80);
        valid.extend_from_slice(b"\r\n0\r\n\r\n");
        let Some(Response::Page(text)) = response(&mut valid, false).unwrap() else {
            panic!()
        };
        assert_eq!(text, "€".repeat(0x4000));
    }

    #[test]
    fn blocos_quebrados_entre_bytes_utf8() {
        let mut frame = format!("{OK}{CHUNKS}2;id=1\r\nOl\r\n").into_bytes();
        for byte in "á🌍".bytes() {
            frame.extend_from_slice(&[b'1', b'\r', b'\n', byte, b'\r', b'\n']);
        }
        frame.extend_from_slice(b"0\r\nX-Info: fim\r\n\r\n");
        every_prefix(&frame, "Olá🌍");
        assert!(response(&mut frame, false).is_ok());
        assert!(frame[OK.len() + CHUNKS.len()..].starts_with("Olá🌍".as_bytes()));
    }

    #[test]
    fn sem_tamanho_aguarda_fim() {
        let mut frame = b"HTTP/1.0 200 OK\r\nContent-Type: text/html\r\n\r\n<p>Oi</p>".to_vec();
        assert_eq!(response(&mut frame, false), Ok(None));
        assert_eq!(
            response(&mut frame, true),
            Ok(Some(Response::Page(Cow::Borrowed("<p>Oi</p>"))))
        );
    }

    #[test]
    fn destinos_sao_devolvidos_sem_seguir() {
        for status in [301, 302, 303, 307, 308] {
            for url in [
                "https://exemplo.org/",
                "//novo.net/a",
                "/p",
                "../outra",
                "?q=x",
            ] {
                let mut data = format!(
                    "HTTP/1.1 {status} Moved\r\nLocation: {url}\r\nContent-Length: 0\r\n\r\n"
                )
                .into_bytes();
                assert_eq!(
                    response(&mut data, false),
                    Ok(Some(Response::Redirect(url)))
                );
            }
        }
        for url in [
            "",
            "javascript:alert()",
            "https://a@b/",
            "ftp://host",
            "//a@b",
            "/%0d",
        ] {
            let mut data = format!("HTTP/1.1 302 Found\r\nLocation: {url}\r\n\r\n").into_bytes();
            assert!(response(&mut data, true).is_err(), "{url}");
        }
    }

    #[test]
    fn rejeita_cabecalhos_ambiguos_e_conteudo_invalido() {
        for fields in [
            "Content-Length: 1\r\nContent-Length: 1",
            "Content-Length: 1\r\nTransfer-Encoding: chunked",
            "Transfer-Encoding: gzip",
            "Content-Encoding: gzip",
            "Content-Type: text/html",
            "Content-Length: 0",
            "Content-Length: +1",
            "Content-Length: 18446744073709551616",
            "X-Invalido : a",
            " Continuacao",
            "X-Test: \0",
            "X-Test: a\nX: b",
        ] {
            let mut data = format!("{OK}{fields}\r\n\r\na").into_bytes();
            assert!(response(&mut data, true).is_err(), "{fields}");
        }
        for mime in [
            "image/png",
            "text/html; charset=shift_jis",
            "text/html; charset=desconhecido",
            "text/html; charset=latin1; charset=UTF-8",
            "text/html; charset=UTF-8; charset=UTF-8",
        ] {
            let mut data = format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\n\r\n").into_bytes();
            assert!(response(&mut data, true).is_err(), "{mime}");
        }
        let mut unknown = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
        assert!(response(&mut unknown, true).is_err());
        let mut missing = b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec();
        assert!(response(&mut missing, false).unwrap_err().contains("404"));
    }

    #[test]
    fn nao_altera_blocos_invalidos() {
        for tail in [
            b"0\r\nHost: a\r\n\r\n".as_slice(),
            b"0\r\n\r\nx",
            b"0\r\n\r",
            b"1\r\n\xc3\r\n0\r\n\r\n",
            b"1\r\n\xf0\r\n1\r\nx\r\n0\r\n\r\n",
            b"1\r\n\xff\r\n0\r\n\r\n",
            b"1\r\nx--0\r\n\r\n",
            b"G\r\n",
            b"1;=x\r\nx\r\n0\r\n\r\n",
            b"ffffffffffffffffffff\r\n",
        ] {
            let mut data = format!("{OK}{CHUNKS}2\r\nOi\r\n").into_bytes();
            data.extend_from_slice(tail);
            let original = data.clone();
            assert!(response(&mut data, true).is_err(), "{tail:?}");
            assert_eq!(data, original);
        }
    }

    #[test]
    fn limite_inclui_cabecalho_e_enquadramento() {
        let mut data = format!("{OK}\r\n").into_bytes();
        let available = MAX_RESPONSE - data.len();
        data.resize(MAX_RESPONSE, b'a');
        let Some(Response::Page(page)) = response(&mut data, true).unwrap() else {
            panic!()
        };
        assert_eq!(page.len(), available);
        data.push(b'a');
        assert_eq!(response(&mut data, true), Err(TOO_LARGE));
        for tail in [
            "Content-Length: 65536\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\n10000\r\n",
        ] {
            let mut data = format!("{OK}{tail}").into_bytes();
            assert_eq!(response(&mut data, false), Err(TOO_LARGE));
        }
        assert!(response(&mut vec![b'A'; MAX_HEADERS], false).is_err());
    }
}
