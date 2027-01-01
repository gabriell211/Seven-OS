//! Expansão de variáveis em argumentos. Substituições não são recursivas.
#![forbid(unsafe_code)]
use crate::console::Line;
use core::fmt::Write;
#[derive(Default)]
pub struct Values([(Line, Line); 6]);

fn identifier(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ')
}

fn calc(s: &str) -> Option<i64> {
    let mut args = s.split_ascii_whitespace();
    let a: i64 = args.next()?.parse().ok()?;
    let op = args.next()?;
    let b: i64 = args.next()?.parse().ok()?;
    if args.next().is_some() {
        return None;
    }
    match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        "=" => Some((a == b) as i64),
        ">" => Some((a > b) as i64),
        "<" => Some((a < b) as i64),
        _ => None,
    }
}

impl Values {
    pub fn expand(&self, text: &str) -> Option<Line> {
        let mut result = Line::default();
        let mut input = text;
        while let Some((s, rest)) = input.split_once('$') {
            result.write_str(s).ok()?;
            let after = rest.trim_start_matches(identifier);
            let n = rest.len() - after.len();
            if n == 0 {
                return None;
            }
            let v = self.0.iter().find(|(key, _)| key.text() == &rest[..n])?;
            result.write_str(v.1.text()).ok()?;
            input = after;
        }
        result.write_str(input).ok()?;
        Some(result)
    }

    pub fn run(&mut self, cmd: &str, args: &str, mut out: impl FnMut(&str)) -> bool {
        match cmd {
            "expr" => match calc(args) {
                Some(n) => out(Line::format(format_args!("{n}")).text()),
                None => out("Conta inválida. Use expr 7 * 6"),
            },
            "seq" => {
                let mut a = args.split_ascii_whitespace();
                if let (Some(Ok(x)), Some(Ok(y)), None) = (
                    a.next().map(str::parse::<i32>),
                    a.next().map(str::parse::<i32>),
                    a.next(),
                ) {
                    if x <= y && y.abs_diff(x) < 12 {
                        for n in x..=y {
                            out(Line::format(format_args!("{n}")).text())
                        }
                        return true;
                    }
                }
                out("Use seq início fim, até 12 números");
            }
            "get-variable" if args.is_empty() => {
                for (k, v) in &self.0 {
                    if !k.text().is_empty() {
                        out(Line::format(format_args!("{}={}", k.text(), v.text())).text());
                    }
                }
            }
            "get-variable" | "set-variable" | "remove-variable" => {
                let (key, value) = args.split_once(' ').unwrap_or((args, ""));
                if key.is_empty()
                    || key.chars().count() > 16
                    || !key.chars().all(identifier)
                    || key.chars().count() + value.chars().count() > 47
                    || ((cmd == "set-variable") == value.is_empty())
                {
                    out("Nome ou valor inválido");
                    return true;
                }
                let idx = self.0.iter().position(|(k, _)| k.text() == key);
                if cmd == "set-variable" {
                    match idx.or_else(|| self.0.iter().position(|(k, _)| k.text().is_empty())) {
                        None => out("Limite de 6 variáveis"),
                        Some(i) => self.0[i] = (Line::from(key), Line::from(value)),
                    }
                } else if let Some(i) = idx {
                    if cmd == "get-variable" {
                        out(self.0[i].1.text())
                    } else {
                        self.0[i] = Default::default()
                    }
                } else {
                    out("Variável ausente")
                }
            }
            _ => return false,
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_arithmetic() {
        assert_eq!(calc("7 * 6"), Some(42));
        assert_eq!(calc("7 / 0"), None);
        assert_eq!(calc("9223372036854775807 + 1"), None);
    }
    #[test]
    fn expands_once() {
        let mut v = Values::default();
        v.run("set-variable", "a sete", |_| panic!());
        assert_eq!(v.expand("$a $a!").unwrap().text(), "sete sete!");
        assert!(v.expand("teste $ausente").is_none());
        v.run("remove-variable", "a", |_| panic!());
        assert!(v.expand("$a").is_none());
    }

    #[test]
    fn expande_nome_acentuado_sem_quebrar_utf8() {
        let mut v = Values::default();
        v.run("set-variable", "estação verão", |_| panic!());
        assert_eq!(v.expand("é $estação!").unwrap().text(), "é verão!");
        assert!(v.expand("$esta").is_none());
        v.run("remove-variable", "estação", |_| panic!());
        assert!(v.expand("$estação").is_none());
    }
}
