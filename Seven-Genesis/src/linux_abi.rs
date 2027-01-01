//! ABI x86-64 para processos ELF do Genesis. Nenhum descritor, caminho,
//! endereço de memória ou chamada é repassado para o computador da VM.
#![forbid(unsafe_code)]
use crate::{
    address::Space,
    console::Line,
    image::{Plan, PAGE},
    services::Action,
};
use core::fmt::Write;

type Check<T> = Result<T, &'static str>;
const ID: u64 = 1000;
const BAD_FD: i64 = -9;
const FAULT: i64 = -14;
const INVALID: i64 = -22;
const NOT_SUPPORTED: i64 = -38;
const LIMIT: usize = 4096;

// A pilha tem um vetor de ponteiros terminado em zero por conjunto.
// O limite também vale para uma linha formada exclusivamente de separadores.
pub fn stack(mem: &mut Space, plan: &Plan<'_>, top: u64, name: &str, args: &str) -> Check<u64> {
    const INVALID: &str = "Argumentos de programa inválidos";
    if name.is_empty()
        || name.len() > 96
        || args.len() > 256
        || name.contains('\0')
        || args.contains('\0')
    {
        return Err(INVALID);
    }
    let mut file = name.to_ascii_lowercase();
    if file.ends_with(".elf") && file.len() > 4 {
        file.truncate(file.len() - 4);
    }
    let mut cursor = top;
    let mut push = |text: &str| -> Check<u64> {
        cursor = cursor.checked_sub(text.len() as u64 + 1).ok_or(INVALID)?;
        mem.store(cursor, text.as_bytes())?;
        mem.store(cursor + text.len() as u64, &[0])?;
        Ok(cursor)
    };
    let mut layout = [0u64; 64];
    let executable = push(name)?;
    let file = push(&file)?;
    layout[1] = file;
    let mut argc = 1;
    for arg in args.split_ascii_whitespace() {
        if argc == 16 {
            return Err(INVALID);
        }
        argc += 1;
        layout[argc] = push(arg)?;
    }
    layout[0] = argc as u64;
    let mut i = argc + 2;
    for var in ["TZ=UTC0", "LANG=C"] {
        layout[i] = push(var)?;
        i += 1;
    }
    i += 1;
    let mut aux = |tag: u64, value: u64| {
        layout[i] = tag;
        layout[i + 1] = value;
        i += 2;
    };
    if let Some((address, n)) = plan.phdr {
        aux(3, address);
        aux(4, 56);
        aux(5, n.into());
    }
    aux(6, PAGE);
    aux(7, 0);
    aux(9, plan.entry);
    for id in 11..=14 {
        aux(id, ID);
    }
    aux(17, 100);
    aux(23, 0);
    aux(31, executable);
    // Não declarar aleatoriedade falsa em máquinas sem fonte disponível.
    #[cfg(not(test))]
    {
        let mut seed = [0u8; 16];
        if getrandom::getrandom(&mut seed).is_ok() {
            cursor -= 16;
            mem.store(cursor, &seed)?;
            aux(25, cursor);
        }
    }
    aux(0, 0);
    let sp = cursor.checked_sub(8 * i as u64).ok_or(INVALID)? & !15;
    for (j, value) in layout[..i].iter().enumerate() {
        mem.store(sp + 8 * j as u64, &value.to_le_bytes())?;
    }
    Ok(sp)
}

#[derive(Default)]
pub struct State {
    pub fs: u64,
    end_line: bool,
    signals: u64,
    pending: [u8; 4],
    n: usize,
}
impl State {
    fn append(&mut self, output: &mut Line, data: &[u8]) {
        for &b in data {
            if self.end_line {
                break;
            }
            if matches!(b, b'\n' | b'\r') {
                self.end_line = true;
                break;
            }
            self.pending[self.n] = b;
            self.n += 1;
            let c = match core::str::from_utf8(&self.pending[..self.n]) {
                Ok(s) => s.chars().next().unwrap_or('?'),
                Err(e) if e.error_len().is_none() && self.n < 4 => continue,
                Err(_) => '?',
            };
            self.n = 0;
            let display = match c {
                ' '..='~' | '\u{a0}'..='ÿ' => c,
                '\t' => ' ',
                _ => '?',
            };
            if output.write_char(display).is_err() {
                self.end_line = true;
            }
        }
    }
    fn write(&mut self, mem: &Space, output: &mut Line, ptr: u64, len: usize) -> i64 {
        if len == 0 {
            return 0;
        }
        match mem.read(ptr, len) {
            Ok(data) => {
                self.append(output, data);
                len as i64
            }
            Err(_) => FAULT,
        }
    }
    fn writev(&mut self, mem: &Space, out: &mut Line, ptr: u64, count: u64) -> i64 {
        if count > 64 {
            return INVALID;
        }
        if count == 0 {
            return 0;
        }
        let Ok(iov) = mem.read(ptr, count as usize * 16) else {
            return FAULT;
        };
        let mut sent = 0;
        for entry in iov.as_chunks::<16>().0 {
            let base = u64::from_le_bytes(entry[..8].try_into().unwrap());
            let size = u64::from_le_bytes(entry[8..].try_into().unwrap());
            let n = self.write(mem, out, base, (size as usize).min(LIMIT - sent));
            if n < 0 {
                return if sent == 0 { n } else { sent as i64 };
            }
            sent += n as usize;
            if sent == LIMIT {
                break;
            }
        }
        sent as i64
    }
    pub fn call(
        &mut self,
        mem: &mut Space,
        output: &mut Line,
        pid: u32,
        id: u64,
        args: [u64; 6],
    ) -> Action {
        let [a, b, c, d, e, f] = args;
        let put = |mem: &mut Space, ptr: u64, bytes: &[u8]| {
            if mem.store(ptr, bytes).is_ok() {
                0i64
            } else {
                FAULT
            }
        };
        let result = match id {
            0 if a == 0 => 0, // entrada encerrada, sem ler o console do núcleo
            0 => BAD_FD,
            1 | 20 if !matches!(a, 1 | 2) => BAD_FD,
            1 => self.write(mem, output, b, (c as usize).min(LIMIT)),
            20 => self.writev(mem, output, b, c),
            9 if a == 0 && b != 0 && c == 3 && d == 0x22 && e as u32 == u32::MAX && f == 0 => {
                mem.anonymous(b).map_or(-12, |p| p as i64)
            }
            9 if c == 0 && d == 0x32 && e as u32 == u32::MAX && f == 0 => {
                mem.guard_break(a, b).map_or(INVALID, |p| p as i64)
            }
            9 => INVALID,
            12 => match mem.program_break(a) {
                Ok(p) => p as i64,
                Err(_) => -12,
            },
            14 if d == 8 => {
                let mut updated = self.signals;
                if b != 0 {
                    let Ok(data) = mem.read(b, 8) else {
                        return Action::Return(FAULT as u64);
                    };
                    let mask = u64::from_le_bytes(data.try_into().unwrap());
                    updated = match a {
                        0 => updated | mask,
                        1 => updated & !mask,
                        2 => mask,
                        _ => return Action::Return(INVALID as u64),
                    };
                    // SIGKILL e SIGSTOP não podem ser bloqueados.
                    updated &= !((1 << 8) | (1 << 18));
                }
                if c != 0 && mem.store(c, &self.signals.to_le_bytes()).is_err() {
                    FAULT
                } else {
                    self.signals = updated;
                    0
                }
            }
            14 => INVALID,
            105 | 106 if a as u32 == ID as u32 => 0,
            105 | 106 => -1,
            10 if c == 1 => {
                if mem.protect(a, b).is_ok() {
                    0
                } else {
                    -13
                }
            }
            10 => -13,
            11 => {
                if mem.release(a, b).is_ok() {
                    0
                } else {
                    INVALID
                }
            }
            16 if a > 2 => BAD_FD,
            16 => -25, // saída de texto sem terminal interativo
            39 | 186 => i64::from(pid),
            60 | 231 => return Action::Exit((a & 255) as i32),
            63 => {
                let mut uts = [0u8; 65 * 6];
                for (i, s) in [
                    "Seven Genesis",
                    "seven",
                    env!("CARGO_PKG_VERSION"),
                    "Genesis",
                    "x86_64",
                    "",
                ]
                .iter()
                .enumerate()
                {
                    uts[65 * i..65 * i + s.len()].copy_from_slice(s.as_bytes());
                }
                put(mem, a, &uts)
            }
            // fcntl só consulta os três descritores herdados.
            72 if a > 2 => BAD_FD,
            72 if b == 1 => 0,                 // F_GETFD, nenhum FD_CLOEXEC
            72 if b == 3 => i64::from(a != 0), // F_GETFL, O_RDONLY ou O_WRONLY
            72 => INVALID,
            79 if b < 2 => -34,
            79 => {
                if mem.store(a, b"/\0").is_ok() {
                    2
                } else {
                    FAULT
                }
            }
            96 => {
                if let Some(secs) = crate::clock::unix_time() {
                    let mut tv = [0u8; 16];
                    tv[..8].copy_from_slice(&secs.to_le_bytes());
                    if a != 0 && mem.store(a, &tv).is_err()
                        || b != 0 && mem.store(b, &[0; 8]).is_err()
                    {
                        FAULT
                    } else {
                        0
                    }
                } else {
                    -5
                }
            }
            102 | 104 | 107 | 108 => ID as i64,
            158 if a == 0x1002 => {
                if b != 0 && mem.read(b, 1).is_err() {
                    return Action::Return((-1i64) as u64);
                }
                // No perfil PIE da musl, as realocações precedem a configuração de FS.
                if mem.seal_relocated().is_err() {
                    return Action::Return((-13i64) as u64);
                }
                self.fs = b;
                0
            }
            158 if a == 0x1003 => put(mem, b, &self.fs.to_le_bytes()),
            158 => INVALID,
            // Só há uma thread. Nenhum outro observador sobrevive à saída.
            218 if a == 0 || mem.read(a, 4).is_ok() => i64::from(pid),
            218 => FAULT,
            228 => {
                let mut timespec = [0u8; 16];
                let (seconds, nanos) = match a {
                    0 | 5 => match crate::clock::unix_time() {
                        Some(t) => (t, 0u64),
                        None => return Action::Return((-5i64) as u64),
                    },
                    1 | 6 | 7 => {
                        #[cfg(not(test))]
                        let millis = crate::timer::millis() as u64;
                        #[cfg(test)]
                        let millis = 1234u64;
                        (millis / 1000, millis % 1000 * 1_000_000)
                    }
                    _ => return Action::Return(INVALID as u64),
                };
                timespec[..8].copy_from_slice(&seconds.to_le_bytes());
                timespec[8..].copy_from_slice(&nanos.to_le_bytes());
                put(mem, b, &timespec)
            }
            _ => NOT_SUPPORTED,
        };
        Action::Return(result as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Abi;
    fn image() -> Plan<'static> {
        let mut p = Plan::new(Abi::Linux, 0x400000);
        p.segment(0x400000, &[0xc3], 4096, false, true).unwrap();
        p.segment(0x402250, &[42], 0x4000, true, false).unwrap();
        p.phdr = Some((0x400040, 9));
        p
    }
    fn word(s: &Space, addr: u64) -> u64 {
        u64::from_le_bytes(s.read(addr, 8).unwrap().try_into().unwrap())
    }
    #[test]
    fn argumentos_ambiente_e_vetor_auxiliar() {
        let p = image();
        let mut s = Space::create().unwrap();
        let sp = s.load_command(&p, "BUSYBOX.ELF", "expr 7 * 6").unwrap();
        assert_eq!(sp % 16, 0);
        assert_eq!(word(&s, sp), 5);
        for (i, name) in ["busybox", "expr", "7", "*", "6"].iter().enumerate() {
            let addr = word(&s, sp + 8 * (i as u64 + 1));
            assert_eq!(s.read(addr, name.len()).unwrap(), name.as_bytes());
            assert_eq!(s.read(addr + name.len() as u64, 1).unwrap(), [0]);
        }
        assert_eq!(word(&s, sp + 48), 0);
        assert_eq!(s.read(word(&s, sp + 56), 8).unwrap(), b"TZ=UTC0\0");
        assert_eq!(word(&s, sp + 72), 0);
        let entries: Vec<_> = (0..14)
            .map(|i| (word(&s, sp + 80 + 16 * i), word(&s, sp + 88 + 16 * i)))
            .collect();
        assert!(
            entries.contains(&(3, 0x400040))
                && entries.contains(&(5, 9))
                && entries.contains(&(9, p.entry))
        );
        let execfn = entries.iter().find(|(k, _)| *k == 31).unwrap().1;
        assert_eq!(s.read(execfn, 12).unwrap(), b"BUSYBOX.ELF\0");
        assert!(s
            .load_command(&p, "programa", "1 2 3 4 5 6 7 8 9 a b c d e f g")
            .is_err());
        assert!(s.load_command(&p, "nome\0", "").is_err());
    }
    #[test]
    fn selo_antes_e_depois_da_autorrealocacao() {
        let mut p = image();
        let mut s = Space::create().unwrap();
        p.relro = Some((0x402000, 0x405000));
        s.load(&p).unwrap();
        assert_eq!(s.read(0x402250, 1).unwrap(), [42]);
        assert!(s.store(0x404fff, &[0; 2]).is_err());
        assert!(s.store(0x405000, &[1]).is_ok());
        p.pie_relro = p.relro.take();
        s.load(&p).unwrap();
        assert!(s.protect(0x403000, 4096).is_err());
        s.store(0x402250, &[33]).unwrap();
        s.protect(0x402000, 0x3000).unwrap();
        assert!(s.store(0x402250, &[31]).is_err());
        s.protect(0x402000, 0x3000).unwrap();
        assert!(s.protect(0x402000, 0x2000).is_err());
        assert!(s.store(0x402250, &[31]).is_err());
        assert_eq!(s.read(0x402250, 1).unwrap(), [33]);
        assert!(s.release(0x402000, 0x3000).is_err());
    }
    #[test]
    fn iovecs_utf8_e_buffers_invalidos() {
        let mut s = Space::create().unwrap();
        let sp = s.load(&image()).unwrap() - 512;
        let mut state = State::default();
        let mut text = Line::default();
        s.store(sp, b"a\xc3\xa7\xc3\xa3o\nfim").unwrap();
        for (i, w) in [sp, 2, sp + 2, 2, sp + 4, 6].iter().copied().enumerate() {
            s.store(sp + 16 + 8 * i as u64, &w.to_le_bytes()).unwrap();
        }
        assert_eq!(state.writev(&s, &mut text, sp + 16, 3), 10);
        assert_eq!(text.text(), "ação");
        assert_eq!(state.writev(&s, &mut text, sp, 65), INVALID);
        assert_eq!(state.writev(&s, &mut text, u64::MAX, 1), FAULT);
        s.store(sp + 32, &u64::MAX.to_le_bytes()).unwrap();
        assert_eq!(state.writev(&s, &mut text, sp + 16, 3), 2);
    }
    #[test]
    fn descritores_e_permissoes_sem_elevar_privilegios() {
        let mut state = State::default();
        let mut s = Space::create().unwrap();
        s.load(&image()).unwrap();
        let mut call = |nr, fd, cmd| {
            let Action::Return(n) =
                state.call(&mut s, &mut Line::default(), 1, nr, [fd, cmd, 0, 0, 0, 0])
            else {
                panic!()
            };
            n as i64
        };
        assert_eq!(call(72, 0, 3), 0);
        for fd in [1, 2] {
            assert_eq!(call(72, fd, 3), 1);
            assert_eq!(call(72, fd, 1), 0);
            assert_eq!(call(72, fd, 4), INVALID);
        }
        assert_eq!(call(72, 3, 3), BAD_FD);
        for id in [105, 106] {
            assert_eq!(call(id, ID, 0), 0);
            assert_eq!(call(id, 0, 0), -1);
        }
        assert_eq!(call(102, 0, 0), ID as i64);
        assert_eq!(call(104, 0, 0), ID as i64);
    }
    #[test]
    fn mascara_de_sinais_por_processo_e_erros_atomicos() {
        let mut state = State::default();
        let mut s = Space::create().unwrap();
        let addr = s.load(&image()).unwrap() - 64;
        let mut change = |s: &mut Space, how, old, size| {
            let Action::Return(n) =
                state.call(s, &mut Line::default(), 1, 14, [how, addr, old, size, 0, 0])
            else {
                panic!()
            };
            n as i64
        };
        let mask = !((1u64 << 8) | (1u64 << 18));
        s.store(addr, &u64::MAX.to_le_bytes()).unwrap();
        assert_eq!(change(&mut s, 0, addr + 8, 8), 0);
        assert_eq!(word(&s, addr + 8), 0);
        assert_eq!(change(&mut s, 1, 0x400000, 8), FAULT);
        assert_eq!(change(&mut s, 1, 0, 7), INVALID);
        assert_eq!(change(&mut s, 3, 0, 8), INVALID);
        assert_eq!(change(&mut s, 1, addr + 8, 8), 0);
        assert_eq!(word(&s, addr + 8), mask);
        s.store(addr, &5u64.to_le_bytes()).unwrap();
        assert_eq!(change(&mut s, 2, addr + 8, 8), 0);
        assert_eq!(word(&s, addr + 8), 0);
        assert_eq!(state.signals, 5);
        assert_eq!(State::default().signals, 0);
    }
    #[test]
    fn memoria_sem_execucao_tls_e_identidade() {
        let mut s = Space::create().unwrap();
        let sp = s.load(&image()).unwrap() - 512;
        let mut state = State::default();
        let mut text = Line::default();
        let call = |state: &mut State, mem: &mut Space, id, args| {
            let Action::Return(n) = state.call(mem, &mut Line::default(), 42, id, args) else {
                panic!()
            };
            n as i64
        };
        assert_eq!(
            call(&mut state, &mut s, 9, [0, 4096, 7, 34, u64::MAX, 0]),
            INVALID
        );
        let ptr = call(&mut state, &mut s, 9, [0, 4096, 3, 34, u64::MAX, 0]) as u64;
        assert!(ptr < 1 << 39 && ptr > 0);
        s.store(ptr, &[7; 16]).unwrap();
        assert_eq!(call(&mut state, &mut s, 158, [0x1002, ptr, 0, 0, 0, 0]), 0);
        assert_eq!(
            call(&mut state, &mut s, 158, [0x1002, u64::MAX, 0, 0, 0, 0]),
            -1
        );
        assert_eq!(call(&mut state, &mut s, 158, [0x1003, sp, 0, 0, 0, 0]), 0);
        assert_eq!(word(&s, sp), ptr);
        assert_eq!(
            state.call(&mut s, &mut text, 42, 63, [sp, 0, 0, 0, 0, 0]),
            Action::Return(0)
        );
        assert_eq!(s.read(sp + 4 * 65, 7).unwrap(), b"x86_64\0");
        assert_eq!(call(&mut state, &mut s, 11, [ptr, 4096, 0, 0, 0, 0]), 0);
        assert!(s.read(ptr, 1).is_err());
        let again = s.anonymous(4096).unwrap();
        assert_eq!(s.read(again, 16).unwrap(), [0; 16]);
        assert!(s.anonymous(u64::MAX).is_err());
        assert_eq!(call(&mut state, &mut s, 228, [1, sp, 0, 0, 0, 0]), 0);
        assert_eq!(word(&s, sp), 1);
        assert_eq!(word(&s, sp + 8), 234_000_000);
    }
}
