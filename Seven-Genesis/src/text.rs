//! Filtros de texto do terminal. Cada chamada a print entrega uma linha sem LF.
#![forbid(unsafe_code)]

use core::fmt::{self, Write};

pub(crate) const ROWS: usize = 12;
pub(crate) const COLS: usize = 48;
// Cada caractere imprimível do teclado Latin-1 ocupa até dois bytes UTF-8.
pub(crate) const MAX_BYTES: usize = 2 * COLS;
const TOO_WIDE: &str = "Resultado excede 48 caracteres.";
const BAD_INPUT: &str = "Use até 12 linhas de 48 caracteres.";
type Check<T> = Result<T, &'static str>;

struct Line {
    bytes: [u8; MAX_BYTES],
    len: usize,
    columns: usize,
}

impl Line {
    fn new() -> Self {
        Self {
            bytes: [0; MAX_BYTES],
            len: 0,
            columns: 0,
        }
    }

    fn text(&self) -> Check<&str> {
        core::str::from_utf8(&self.bytes[..self.len]).map_err(|_| BAD_INPUT)
    }
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len.checked_add(s.len()).ok_or(fmt::Error)?;
        let columns = self.columns + s.chars().count();
        if columns > COLS {
            return Err(fmt::Error);
        }
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        self.columns = columns;
        Ok(())
    }
}

pub(crate) fn printable(s: &str) -> bool {
    s.len() <= MAX_BYTES
        && s.chars().count() <= COLS
        && s.chars().all(|c| matches!(c, ' '..='~' | '\u{a0}'..='ÿ'))
}

fn same_group(a: &str, b: &str) -> bool {
    let lower = |c: char| match c {
        'À'..='Ö' | 'Ø'..='Þ' => char::from(c as u8 + 32),
        _ => c.to_ascii_lowercase(),
    };
    a.chars().map(lower).eq(b.chars().map(lower))
}

fn number(s: &str) -> Option<usize> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn pair(args: &str) -> Option<(&str, &str)> {
    let mut parts = args.split_ascii_whitespace();
    let result = (parts.next()?, parts.next()?);
    parts.next().is_none().then_some(result)
}

fn group(lines: &[&str], print: &mut dyn FnMut(&str)) -> Check<()> {
    // Reserva duas colunas para a contagem e uma para o espaço.
    if lines.iter().any(|s| s.chars().count() > COLS - 3) {
        return Err(TOO_WIDE);
    }
    for (i, name) in lines.iter().enumerate() {
        if lines[..i].iter().any(|s| same_group(s, name)) {
            continue;
        }
        let count = lines[i..].iter().filter(|s| same_group(s, name)).count();
        let mut output = Line::new();
        write!(output, "{count:>2} {name}").map_err(|_| TOO_WIDE)?;
        print(output.text()?);
    }
    Ok(())
}

fn apply(command: &str, args: &str, input: &str, print: &mut dyn FnMut(&str)) -> Check<()> {
    if input.len() > ROWS * (MAX_BYTES + 1) || !printable(args) {
        return Err(BAD_INPUT);
    }
    let mut storage = [""; ROWS];
    let mut count = 0;
    for line in input.split_terminator('\n') {
        if !printable(line) || count == ROWS {
            return Err(BAD_INPUT);
        }
        storage[count] = line;
        count += 1;
    }
    let lines = &mut storage[..count];
    let arg = args.trim();
    match command {
        "sort" if arg.is_empty() => {
            lines.sort_unstable();
            for &line in lines.iter() {
                print(line);
            }
        }
        "uniq" if arg.is_empty() => {
            for (index, &line) in lines.iter().enumerate() {
                if index == 0 || line != lines[index - 1] {
                    print(line);
                }
            }
        }
        "head" | "tail" => {
            let n = if arg.is_empty() {
                10
            } else {
                number(arg).ok_or("Informe uma quantidade inteira sem sinal.")?
            }
            .min(count);
            let range = if command == "head" {
                0..n
            } else {
                count - n..count
            };
            for &line in &lines[range] {
                print(line);
            }
        }
        "grep" => {
            if arg.is_empty() {
                return Err("Uso: grep TEXTO");
            }
            for &line in lines.iter() {
                if line.contains(arg) {
                    print(line);
                }
            }
        }
        "cut" => {
            const USAGE: &str = "Uso: cut INÍCIO FIM (de 1 a 48)";
            let (left, right) = pair(arg).ok_or(USAGE)?;
            let start = number(left).ok_or(USAGE)?;
            let end = number(right).ok_or(USAGE)?;
            if start == 0 || start > end || end > COLS {
                return Err(USAGE);
            }
            for &line in lines.iter() {
                let offset = |n| line.char_indices().nth(n).map_or(line.len(), |(i, _)| i);
                print(&line[offset(start - 1)..offset(end)]);
            }
        }
        "tr" | "rev" => {
            let replace = if command == "tr" {
                const USAGE: &str = "Uso: tr A B (um caractere por argumento)";
                let (from, to) = pair(arg).ok_or(USAGE)?;
                if from.chars().count() != 1 || to.chars().count() != 1 {
                    return Err(USAGE);
                }
                Some((
                    from.chars().next().ok_or(USAGE)?,
                    to.chars().next().ok_or(USAGE)?,
                ))
            } else if arg.is_empty() {
                None
            } else {
                return Err("Este comando não recebe argumentos.");
            };
            for &line in lines.iter() {
                let mut result = Line::new();
                if let Some((from, to)) = replace {
                    for ch in line.chars() {
                        result
                            .write_char(if ch == from { to } else { ch })
                            .map_err(|_| TOO_WIDE)?;
                    }
                } else {
                    for ch in line.chars().rev() {
                        result.write_char(ch).map_err(|_| TOO_WIDE)?;
                    }
                }
                print(result.text()?);
            }
        }
        "measure-object" if arg.is_empty() => {
            let words = input.split_ascii_whitespace().count();
            let bytes = input.len();
            let mut result = Line::new();
            write!(result, "Linhas {count} | Palavras {words} | Bytes {bytes}")
                .map_err(|_| TOO_WIDE)?;
            print(result.text()?);
        }
        "join-string" => {
            let mut result = Line::new();
            for (index, &line) in lines.iter().enumerate() {
                if index > 0 {
                    result.write_str(args).map_err(|_| TOO_WIDE)?;
                }
                result.write_str(line).map_err(|_| TOO_WIDE)?;
            }
            print(result.text()?);
        }
        "group-object" if arg.is_empty() => group(lines, print)?,
        _ => return Err("Este comando não recebe argumentos."),
    }
    Ok(())
}

/// Comandos desconhecidos são devolvidos ao despachante sem imprimir nada.
pub fn filter(command: &str, args: &str, input: &str, print: &mut dyn FnMut(&str)) -> bool {
    if !matches!(
        command,
        "sort"
            | "uniq"
            | "head"
            | "tail"
            | "grep"
            | "cut"
            | "tr"
            | "rev"
            | "measure-object"
            | "join-string"
            | "group-object"
    ) {
        return false;
    }
    if let Err(message) = apply(command, args, input, print) {
        print(message);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(command: &str, args: &str, input: &str) -> Vec<String> {
        let mut out = Vec::new();
        assert!(filter(command, args, input, &mut |line| {
            assert!(printable(line));
            out.push(line.to_owned());
        }));
        assert!(out.len() <= ROWS);
        out
    }

    #[test]
    fn order_and_select() {
        let sample = "z\na\na\nz\n";
        assert_eq!(run("sort", "", sample), ["a", "a", "z", "z"]);
        assert_eq!(run("uniq", "", sample), ["z", "a", "z"]);
        assert_eq!(run("head", "2", sample), ["z", "a"]);
        assert_eq!(run("tail", "2", sample), ["a", "z"]);
        assert!(run("head", "0", sample).is_empty());
        assert_eq!(run("tail", "", &"x\n".repeat(12)).len(), 10);
        assert_eq!(run("tail", "55", sample).len(), 4);
        assert_eq!(run("grep", "a.*", "abb\na.*c\nA.*c"), ["a.*c"]);
    }

    #[test]
    fn character_filters() {
        assert_eq!(run("cut", "2 3", "abcde\nx\n\nfg"), ["bc", "", "", "g"]);
        assert_eq!(run("tr", "o 0", "Ola\nfoo"), ["Ola", "f00"]);
        assert_eq!(run("rev", "", "abc\n1 2"), ["cba", "2 1"]);
        assert_eq!(run("cut", "48 48", &"z".repeat(48)), ["z"]);
    }

    #[test]
    fn filtros_por_caractere_e_limites_utf8() {
        assert_eq!(run("rev", "", "maçã"), ["ãçam"]);
        assert_eq!(run("tr", "a ã", "açaí"), ["ãçãí"]);
        assert_eq!(run("tr", "é e", "café"), ["cafe"]);
        assert_eq!(run("cut", "2 3", "ação\nã\nçê\n"), ["çã", "", "ê"]);
        assert_eq!(run("group-object", "", "AÇÃO\nação"), [" 2 AÇÃO"]);
        let full = "ê".repeat(COLS);
        assert_eq!(run("tr", "x ê", &"x".repeat(COLS)), [full.as_str()]);
        assert_eq!(run("join-string", "", &format!("{full}\nx")), [TOO_WIDE]);
        assert_eq!(run("rev", "", &"é".repeat(COLS + 1)), [BAD_INPUT]);
    }

    #[test]
    fn grouped_and_aggregated() {
        assert_eq!(run("group-object", "", "x\ny\nX"), [" 2 x", " 1 y"]);
        assert_eq!(run("join-string", ", ", "a\nb\nc\n"), ["a, b, c"]);
        assert_eq!(run("join-string", "", "ab\ncd"), ["abcd"]);
        assert_eq!(
            run("measure-object", "", "a b\n\nc\n"),
            ["Linhas 3 | Palavras 3 | Bytes 7"]
        );
        assert_eq!(
            run("measure-object", "", ""),
            ["Linhas 0 | Palavras 0 | Bytes 0"]
        );
    }

    #[test]
    fn bounds_and_no_control_sequences() {
        for bad in [
            "ok\n\x1b[0m",
            "a\r",
            "f€",
            &"a".repeat(49),
            &"a\n".repeat(13),
        ] {
            assert_eq!(run("sort", "", bad), [BAD_INPUT]);
        }
        assert_eq!(run("tr", "a \x7f", "a"), [BAD_INPUT]);
        assert_eq!(
            run("join-string", ",", &format!("x\n{}", "z".repeat(47))),
            [TOO_WIDE]
        );
        assert_eq!(
            run("group-object", "", &format!("a\n{}", "x".repeat(46))),
            [TOO_WIDE]
        );
        let full = format!("{}\n", "x ".repeat(24)).repeat(12);
        assert_eq!(
            run("measure-object", "", &full),
            ["Linhas 12 | Palavras 288 | Bytes 588"]
        );
    }

    #[test]
    fn no_alias_or_evaluation() {
        assert!(!filter("select-string", "", "abc", &mut |_| panic!()));
        assert_eq!(run("grep", "$(hi)", "abc\n$(hi)"), ["$(hi)"]);
        for (name, args) in [
            ("cut", "0 1"),
            ("cut", "2 1"),
            ("cut", "1 49"),
            ("tr", "xy z"),
            ("tr", "a b c"),
            ("tail", "-1"),
            ("head", "999999999999999999999999999"),
            ("rev", "x"),
            ("grep", ""),
        ] {
            assert_eq!(run(name, args, "a\nb").len(), 1);
        }
    }
}
