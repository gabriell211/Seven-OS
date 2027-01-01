//! Referências de caracteres HTML. Os dados vêm das tabelas do Gecko
//! em third_party/gecko, extraídas por tools/gecko_chars.py.
#![forbid(unsafe_code)]

use core::cmp::Ordering;

// 32 substituições Windows-1252, 2231 trios (início, UTF-16, UTF-16),
// um último deslocamento e os nomes ASCII em ordem lexicográfica.
const COUNT: usize = 2231;
const INDEX: usize = 32 * 2;
const NAMES: usize = INDEX + COUNT * 6 + 2;
static DATA: &[u8; 30093] = include_bytes!(concat!(env!("OUT_DIR"), "/gecko_chars.bin"));

fn unit(pos: usize) -> u16 {
    u16::from_le_bytes([DATA[pos], DATA[pos + 1]])
}

fn name(i: usize) -> &'static [u8] {
    let pos = INDEX + 6 * i;
    &DATA[NAMES + unit(pos) as usize..NAMES + unit(pos + 6) as usize]
}

fn lookup(key: &[u8]) -> Option<(usize, char, Option<char>)> {
    let (mut low, mut high) = (0, COUNT);
    while low < high {
        let i = (low + high) / 2;
        match name(i).cmp(key) {
            Ordering::Less => low = i + 1,
            Ordering::Greater => high = i,
            Ordering::Equal => {
                let pos = INDEX + 6 * i;
                let mut chars = char::decode_utf16([unit(pos + 2), unit(pos + 4)]);
                let first = chars.next()?.ok()?;
                let second = chars.next().transpose().ok()?.filter(|&c| c != '\0');
                return Some((key.len(), first, second));
            }
        }
    }
    None
}

fn numeric(raw: &[u8]) -> Option<(usize, char, Option<char>)> {
    let hex = matches!(raw.get(1), Some(b'x' | b'X'));
    let radix = if hex { 16 } else { 10 };
    let start = 1 + usize::from(hex);
    let mut n = start;
    let mut value = 0u32;
    while let Some(&byte) = raw.get(n) {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'A'..=b'F' if hex => byte - b'A' + 10,
            b'a'..=b'f' if hex => byte - b'a' + 10,
            _ => break,
        };
        // Consumir todos os dígitos mesmo ao exceder o intervalo Unicode.
        value = value.saturating_mul(radix).saturating_add(u32::from(digit));
        n += 1;
    }
    if n == start {
        return None;
    }
    n += usize::from(raw.get(n) == Some(&b';'));
    let code = match value {
        0 => return Some((n, char::REPLACEMENT_CHARACTER, None)),
        0x80..=0x9f => u32::from(unit((value as usize - 0x80) * 2)),
        _ => value,
    };
    Some((
        n,
        char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER),
        None,
    ))
}

/// Recebe o texto logo depois de '&'. Devolve a quantidade de bytes
/// consumidos (sem '&') e um ou dois escalares Unicode, sem alocação.
pub fn reference(s: &str, attribute: bool) -> Option<(usize, char, Option<char>)> {
    let raw = s.as_bytes();
    match raw.first()? {
        b'#' => return numeric(raw),
        b'A'..=b'Z' | b'a'..=b'z' => {}
        _ => return None,
    }
    // A tabela inclui o ponto e vírgula. O maior nome com ele mede 32
    // bytes. Sem ele, somente os 106 nomes legados (até 6 bytes) valem.
    let n = raw
        .iter()
        .take(31)
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    if raw.get(n) == Some(&b';') {
        if let Some(found) = lookup(&raw[..=n]) {
            return Some(found);
        }
    }
    for len in (2..=n.min(6)).rev() {
        // Em atributos, nem um prefixo mais curto poderá ser aceito se
        // terminar antes de '=' ou de outra letra ou algarismo ASCII.
        if attribute
            && raw
                .get(len)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'=')
        {
            return None;
        }
        if let Some(found) = lookup(&raw[..len]) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_os_nomes_e_pares_da_tabela() {
        let (mut legacy, mut double, mut supplementary) = (0, 0, 0);
        for i in 0..COUNT {
            let key = core::str::from_utf8(name(i)).unwrap();
            let (used, first, second) = reference(key, false).unwrap();
            assert_eq!(used, key.len());
            assert_eq!(reference(key, true), Some((used, first, second)));
            legacy += usize::from(!key.ends_with(';'));
            double += usize::from(second.is_some());
            supplementary += usize::from(first.len_utf16() == 2);
            let mut units = [0; 2];
            first.encode_utf16(&mut units);
            if let Some(ch) = second {
                units[1] = ch as u16;
            }
            let pos = INDEX + i * 6;
            assert_eq!(units, [unit(pos + 2), unit(pos + 4)]);
            if i > 0 {
                assert!(name(i - 1) < name(i));
            }
        }
        assert_eq!((legacy, double, supplementary), (106, 93, 133));
    }

    #[test]
    fn escalares_e_prefixo_mais_longo() {
        for (s, expected) in [
            ("AElig;!", "Æ"),
            ("lt;:", "<"),
            ("gt", ">"),
            ("Afr;", "𝔄"),
            ("NotEqualTilde;", "≂\u{338}"),
            ("fjlig;", "fj"),
            ("CounterClockwiseContourIntegral;", "∳"),
            ("notin;x", "∉"),
            ("notit;", "¬"),
            ("notin", "¬"),
            ("amp=1", "&"),
        ] {
            let (_, a, b) = reference(s, false).unwrap();
            assert_eq!(core::iter::once(a).chain(b).collect::<String>(), expected);
        }
        assert_eq!(reference("notit;", false), Some((3, '¬', None)));
        assert_eq!(reference("amp;ç", false), Some((4, '&', None)));
        assert_eq!(
            reference("NotEqualTilde;!", false),
            Some((14, '≂', Some('\u{338}')))
        );
        for s in ["", ";", "&gt;", "Desconhecida;", "é", "NotEqualTilde"] {
            assert_eq!(reference(s, false), None);
        }
    }

    #[test]
    fn atributos_preservam_ambiguidades() {
        for s in ["amp=1", "AMPX;", "notit;", "copy9", "notin"] {
            assert!(reference(s, false).is_some());
            assert_eq!(reference(s, true), None);
        }
        assert_eq!(reference("lt=", false), Some((2, '<', None)));
        assert_eq!(reference("amp;=", true), Some((4, '&', None)));
        assert_eq!(reference("ampç", true), Some((3, '&', None)));
        assert_eq!(reference("copy!", true), Some((4, '©', None)));
    }

    #[test]
    fn numeros_decimais_hexadecimais_e_substituicoes() {
        for (s, n, ch) in [
            ("#65;x", 4, 'A'),
            ("#65=", 3, 'A'),
            ("#x41p", 4, 'A'),
            ("#X1f642;!", 8, '🙂'),
            ("#x10FFFF;", 9, '\u{10ffff}'),
            ("#128;", 5, '€'),
            ("#x81", 4, '\u{81}'),
            ("#x9F", 4, 'Ÿ'),
            ("#13", 3, '\r'),
            ("#0", 2, '�'),
            ("#xD800;", 7, '�'),
            ("#x110000;", 9, '�'),
            ("#1114112", 8, '�'),
        ] {
            assert_eq!(reference(s, true), Some((n, ch, None)), "{s}");
        }
        for s in ["#", "#x", "#X;", "#;", "#-1", "#+2", "#xg", "#é"] {
            assert_eq!(reference(s, false), None);
        }
        let long = format!("#x{};!", "f".repeat(8192));
        assert_eq!(reference(&long, false), Some((8195, '�', None)));
    }
}
