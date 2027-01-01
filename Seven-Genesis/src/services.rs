//! Traduz a ABI das duas famílias de processos. Todos os acessos passam
//! pela lista de intervalos do processo, sem ponteiros de usuário no kernel.
#![forbid(unsafe_code)]
use crate::{
    address::{Space, WIN_BASE},
    console::Line,
    image::{Abi, Api},
    win_abi::env,
    win_heap::Heap,
};

type Check<T> = Result<T, &'static str>;
const LIMIT: usize = 4096;
const STDOUT: u64 = 0x101;
const STDERR: u64 = 0x102;
#[derive(Debug, PartialEq)]
pub enum Action {
    Return(u64),
    Exit(i32),
    Dialog(Line, Line),
}
use Action::*;

// Há um único contexto de execução por processo. A suspensão conserva
// seu último erro. Uma nova execução recebe outro Console, zerado.
#[derive(Default)]
pub struct Console {
    output: Line,
    heap: Heap,
    elf: crate::linux_abi::State,
}
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_NOACCESS: u32 = 998;

#[derive(Clone, Copy)]
enum Encoding {
    Bytes,
    Ansi,
    Wide,
}
impl Encoding {
    fn width(self) -> usize {
        if matches!(self, Self::Wide) {
            2
        } else {
            1
        }
    }

    // O painel mostra a primeira linha. A contagem devolvida ao processo
    // se refere ao buffer recebido, inclusive além do espaço de exibição.
    fn append(self, line: &mut Line, bytes: &[u8]) {
        use core::fmt::Write;
        let mut put = |ch: char| {
            if matches!(ch, '\r' | '\n') {
                return false;
            }
            let shown = match ch {
                ' '..='~' => ch,
                '\u{a0}'..='ÿ' if !matches!(self, Self::Bytes) => ch,
                _ => '?',
            };
            line.write_char(shown).is_ok()
        };
        if matches!(self, Self::Wide) {
            let units = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|u| u16::from_le_bytes([u[0], u[1]]));
            for c in char::decode_utf16(units) {
                if !put(c.unwrap_or('?')) {
                    break;
                }
            }
        } else {
            for &c in bytes {
                if !put(c as char) {
                    break;
                }
            }
        }
    }

    fn string(self, memory: &Space, start: u64) -> Check<Line> {
        let mut buf = [0u8; 2 * 96];
        let width = self.width();
        for offset in (0..96 * width).step_by(width) {
            let pos = start
                .checked_add(offset as u64)
                .ok_or("Texto fora dos limites")?;
            let unit = memory.read(pos, width)?;
            if unit.iter().all(|&b| b == 0) {
                let mut line = Line::default();
                self.append(&mut line, &buf[..offset]);
                return Ok(line);
            }
            buf[offset..offset + width].copy_from_slice(unit);
        }
        Err("Texto longo ou sem terminador")
    }
}
impl Console {
    pub fn fs_base(&self) -> u64 {
        self.elf.fs
    }
    pub fn linux(&mut self, mem: &mut Space, pid: u32, id: u64, args: [u64; 6]) -> Action {
        self.elf.call(mem, &mut self.output, pid, id, args)
    }
    pub fn line(&self) -> Line {
        if self.output.text().is_empty() {
            Line::from("Sem texto")
        } else {
            self.output
        }
    }
    fn write_win64(
        &mut self,
        memory: &mut Space,
        encoding: Encoding,
        [handle, source, count, written, sp]: [u64; 5],
    ) -> Result<(), u32> {
        if !matches!(handle, STDOUT | STDERR) {
            return Err(ERROR_INVALID_HANDLE);
        }
        let units = count as u32;
        let size = units as usize * encoding.width();
        if size > LIMIT || (matches!(encoding, Encoding::Bytes) && written == 0) {
            return Err(ERROR_INVALID_PARAMETER);
        }
        // A pilha começa com o endereço de retorno e quatro posições
        // reservadas. O quinto argumento precisa ser nulo.
        let fifth = sp.checked_add(40).ok_or(ERROR_NOACCESS)?;
        if memory.read(fifth, 8).map_err(|_| ERROR_NOACCESS)? != [0; 8] {
            return Err(ERROR_INVALID_PARAMETER);
        }
        // Só publica a linha quando a leitura e a gravação forem válidas.
        let mut pending = self.output;
        if size != 0 {
            encoding.append(
                &mut pending,
                memory.read(source, size).map_err(|_| ERROR_NOACCESS)?,
            );
        }
        if written != 0 {
            memory
                .store(written, &units.to_le_bytes())
                .map_err(|_| ERROR_NOACCESS)?;
        }
        self.output = pending;
        Ok(())
    }
    pub fn call(
        &mut self,
        memory: &mut Space,
        abi: Abi,
        pid: u32,
        id: u64,
        args: [u64; 5],
    ) -> Check<Action> {
        let [a, b, c, d, _] = args;
        if abi == Abi::Linux {
            return Ok(self.linux(memory, pid, id, [a, b, c, d, args[4], 0]));
        }
        if abi != Abi::Win64 {
            return Err("Servico fora da ABI do programa");
        }
        let api = id.checked_sub(WIN_BASE).ok_or("Servico Win64 invalido")?;
        // O último erro também pode mudar por uma escrita direta em GS:0x68.
        let initial = u32::from_le_bytes(memory.read(env::ERROR, 4)?.try_into().unwrap());
        let mut last_error = initial;
        let result = match api {
            n if n == Api::Exit as u64 => Exit(a as i32),
            n if n == Api::Pid as u64 => Return(pid.into()),
            n if n == Api::GetProcessHeap as u64 => Return(Heap::HANDLE),
            n if n == Api::HeapAlloc as u64 => {
                Return(self.heap.alloc(memory, a, b as u32, c).unwrap_or(0))
            }
            n if n == Api::HeapReAlloc as u64 => {
                Return(self.heap.realloc(memory, a, b as u32, c, d).unwrap_or(0))
            }
            n if n == Api::HeapSize as u64 => {
                Return(self.heap.size(a, b as u32, c).unwrap_or(u64::MAX))
            }
            n if n == Api::HeapFree as u64 => {
                if self.heap.free(a, b as u32, c) {
                    Return(1)
                } else {
                    last_error = if a != Heap::HANDLE {
                        ERROR_INVALID_HANDLE
                    } else {
                        ERROR_INVALID_PARAMETER
                    };
                    Return(0)
                }
            }
            n if n == Api::GetError as u64 => Return(last_error.into()),
            n if n == Api::SetError as u64 => {
                last_error = a as u32;
                Return(0)
            }
            n if n == Api::Handle as u64 => Return(match a as i32 {
                -11 => STDOUT,
                -12 => STDERR,
                _ => {
                    last_error = ERROR_INVALID_HANDLE;
                    u64::MAX
                }
            }),
            n if n == Api::Write as u64
                || n == Api::ConsoleA as u64
                || n == Api::ConsoleW as u64 =>
            {
                let encoding = if n == Api::Write as u64 {
                    Encoding::Bytes
                } else if n == Api::ConsoleA as u64 {
                    Encoding::Ansi
                } else {
                    Encoding::Wide
                };
                match self.write_win64(memory, encoding, args) {
                    Ok(()) => Return(1),
                    Err(code) => {
                        last_error = code;
                        Return(0)
                    }
                }
            }
            n if n == Api::Debug as u64 || n == Api::DebugW as u64 => {
                let encoding = if n == Api::DebugW as u64 {
                    Encoding::Wide
                } else {
                    Encoding::Ansi
                };
                self.output = encoding.string(memory, a)?;
                Return(0)
            }
            n if (n == Api::Message as u64 || n == Api::MessageW as u64)
                && a == 0
                && d as u32 == 0 =>
            {
                let encoding = if n == Api::MessageW as u64 {
                    Encoding::Wide
                } else {
                    Encoding::Ansi
                };
                let body = encoding.string(memory, b)?;
                let title = if c == 0 {
                    Line::from("Mensagem")
                } else {
                    encoding.string(memory, c)?
                };
                self.output = body;
                Dialog(title, body)
            }
            n if (Api::CmdA as u64..=Api::EnvExpandW as u64).contains(&n) => {
                Return(env::call(memory, n, a, b, c as u32, &mut last_error)?)
            }
            _ => Return(crate::win_abi::system(
                memory,
                pid,
                &mut last_error,
                api,
                a,
            )?),
        };
        if initial != last_error || api == Api::SetError as u64 {
            memory.store(env::ERROR, &last_error.to_le_bytes())?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Plan;
    const DATA: u64 = 0x402000;
    fn fixture(abi: Abi) -> (Space, u64) {
        let mut p = Plan::new(abi, 0x400000);
        p.segment(0x400000, b"X", 1, false, true).unwrap();
        p.segment(DATA, b"Teste\n\0Titulo\0", 4096, true, false)
            .unwrap();
        let mut s = Space::create().unwrap();
        let sp = s.load(&p).unwrap();
        (s, sp)
    }
    #[test]
    fn linux_limita_pontes_de_saida() {
        let (mut s, _) = fixture(Abi::Linux);
        let mut c = Console::default();
        for (args, ret) in [
            ([0, DATA, 1, 0, 0], -9i64),
            ([2, u64::MAX, 1, 0, 0], -14),
            ([1, 0, 0, 0, 0], 0),
            ([1, DATA, 6, 0, 0], 6),
        ] {
            assert_eq!(
                c.call(&mut s, Abi::Linux, 1, 1, args),
                Ok(Return(ret as u64))
            );
        }
        assert_eq!(c.line().text(), "Teste");
        assert_eq!(c.call(&mut s, Abi::Linux, 991, 39, [0; 5]), Ok(Return(991)));
        assert_eq!(
            c.call(&mut s, Abi::Linux, 91, WIN_BASE, [0; 5]),
            Ok(Return((-38i64) as u64))
        );
    }
    #[test]
    fn win64_verifica_saida_e_espera_a_resposta() {
        let (mut s, sp) = fixture(Abi::Win64);
        // Espaço de chamada com quinto argumento nulo na pilha.
        let sp = sp - 48;
        let mut c = Console::default();
        let id = WIN_BASE + Api::Write as u64;
        assert_eq!(
            c.call(&mut s, Abi::Win64, 1, id, [STDOUT, DATA, 5, 0x400000, sp]),
            Ok(Return(0))
        );
        assert_eq!(c.line().text(), "Sem texto");
        assert_eq!(
            c.call(&mut s, Abi::Win64, 1, id, [STDOUT, DATA, 5, DATA + 32, sp]),
            Ok(Return(1))
        );
        assert_eq!(s.read(DATA + 32, 4).unwrap(), 5u32.to_le_bytes());
        assert_eq!(c.line().text(), "Teste");
        assert_eq!(
            c.call(
                &mut s,
                Abi::Win64,
                1,
                WIN_BASE + Api::Message as u64,
                [0, DATA, DATA + 7, 0, sp]
            ),
            Ok(Dialog(Line::from("Titulo"), Line::from("Teste")))
        );
        assert!(c
            .call(
                &mut s,
                Abi::Win64,
                1,
                WIN_BASE + Api::Debug as u64,
                [u64::MAX, 0, 0, 0, 0]
            )
            .is_err());
    }

    #[test]
    fn importa_rotinas_win64_e_aplica_enderecos() {
        fn check(file: &[u8], expected: &[Api]) {
            let plan = crate::pe_loader::parse(file).unwrap();
            let mut memory = Space::create().unwrap();
            memory.load(&plan).unwrap();
            let mut imports = plan.patches.iter().flatten();
            for &op in expected {
                let &(slot, linked) = imports.next().unwrap();
                assert_eq!(op, linked);
                let stub = u64::from_le_bytes(memory.read(slot, 8).unwrap().try_into().unwrap());
                assert_eq!(
                    memory.read(stub + 4, 4).unwrap(),
                    ((WIN_BASE + op as u64) as u32).to_le_bytes()
                );
                assert!(memory.store(stub, &[0]).is_err());
            }
            assert!(imports.next().is_none());
        }

        let console = include_bytes!("../tests/windows/console.exe");
        let mut imports = [
            Api::Exit,
            Api::GetError,
            Api::Handle,
            Api::SetError,
            Api::ConsoleW,
        ];
        check(console, &imports);
        check(
            include_bytes!("../tests/windows/dialogo.exe"),
            &[Api::Exit, Api::MessageW],
        );
        for (file, name, last, op) in [
            (&console[..], &b"WriteConsoleW"[..], b'A', Api::ConsoleA),
            (
                &include_bytes!("../tests/windows/saida.exe")[..],
                &b"OutputDebugStringA"[..],
                b'W',
                Api::DebugW,
            ),
        ] {
            let mut copy = file.to_vec();
            let index = copy
                .windows(name.len())
                .position(|bytes| bytes == name)
                .unwrap();
            copy[index + name.len() - 1] = last;
            if op == Api::ConsoleA {
                imports[4] = op;
                check(&copy, &imports);
            } else {
                check(&copy, &[Api::Exit, op]);
            }
        }
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }
    fn api(c: &mut Console, s: &mut Space, op: Api, args: [u64; 5]) -> Check<Action> {
        c.call(s, Abi::Win64, 1, WIN_BASE + op as u64, args)
    }
    #[test]
    fn dialogo_e_depuracao_utf16le() {
        let (mut s, _) = fixture(Abi::Win64);
        let mut c = Console::default();
        let title = DATA + 63;
        s.store(DATA, &utf16("Olá, ação no Seven!\0")).unwrap();
        s.store(title, &utf16("Diálogo Win64\0")).unwrap();
        assert_eq!(
            api(&mut c, &mut s, Api::MessageW, [0, DATA, title, 0, 0]),
            Ok(Dialog(
                Line::from("Diálogo Win64"),
                Line::from("Olá, ação no Seven!")
            ))
        );
        assert_eq!(
            api(&mut c, &mut s, Api::DebugW, [title, 0, 0, 0, 0]),
            Ok(Return(0))
        );
        assert_eq!(c.line().text(), "Diálogo Win64");
        for args in [
            [0, DATA, u64::MAX, 0, 0],
            [0, DATA + 4095, 0, 0, 0],
            [1, DATA, title, 0, 0],
            [0, DATA, title, 1, 0],
        ] {
            assert!(api(&mut c, &mut s, Api::MessageW, args).is_err());
            assert_eq!(c.line().text(), "Diálogo Win64");
        }
        s.store(DATA, &utf16(&"á".repeat(96))).unwrap();
        assert!(api(&mut c, &mut s, Api::DebugW, [DATA, 0, 0, 0, 0]).is_err());
        s.store(DATA + 190, &[0, 0]).unwrap();
        assert_eq!(
            api(&mut c, &mut s, Api::MessageW, [0, DATA, 0, 0, 0]),
            Ok(Dialog(
                Line::from("Mensagem"),
                Line::from("á".repeat(48).as_str())
            ))
        );
    }
    #[test]
    fn console_win64_conta_unidades_e_limita_colunas() {
        let (mut s, sp) = fixture(Abi::Win64);
        let mut c = Console::default();
        let out = DATA + 512;
        let sp = sp - 48;
        s.store(DATA, &utf16("São🚀!")).unwrap();
        // A dupla substituta corresponde a uma só célula sem glifo no painel.
        assert_eq!(
            api(&mut c, &mut s, Api::ConsoleW, [STDOUT, DATA, 6, out, sp]),
            Ok(Return(1))
        );
        assert_eq!(s.read(out, 4).unwrap(), 6u32.to_le_bytes());
        assert_eq!(c.line().text(), "São?!");
        s.store(DATA, b" a\xe7\xe3o").unwrap();
        assert_eq!(
            api(&mut c, &mut s, Api::ConsoleA, [STDERR, DATA, 5, 0, sp]),
            Ok(Return(1))
        );
        assert_eq!(c.line().text(), "São?! ação");
        s.store(DATA, &utf16(&"ç".repeat(54))).unwrap();
        assert_eq!(
            api(&mut c, &mut s, Api::ConsoleW, [STDOUT, DATA, 54, out, sp]),
            Ok(Return(1))
        );
        assert_eq!(s.read(out, 4).unwrap(), 54u32.to_le_bytes());
        assert_eq!(c.line().text(), format!("São?! ação{}", "ç".repeat(38)));
        assert_eq!(
            api(&mut c, &mut s, Api::Write, [STDOUT, DATA, 3, out, sp]),
            Ok(Return(1))
        );
        assert_eq!(s.read(out, 4).unwrap(), 3u32.to_le_bytes());
        assert_eq!(c.line().text().chars().count(), 48);
    }
    #[test]
    fn erro_privado_e_saida_atomica() {
        let (mut s, sp) = fixture(Abi::Win64);
        let sp = sp - 48;
        let mut c = Console::default();
        assert_eq!(
            api(&mut c, &mut s, Api::SetError, [0x1c42308af, 0, 0, 0, 0]),
            Ok(Return(0))
        );
        assert_eq!(
            api(&mut c, &mut s, Api::GetError, [0; 5]),
            Ok(Return(0xc42308af))
        );
        assert_eq!(
            api(
                &mut Console::default(),
                &mut fixture(Abi::Win64).0,
                Api::GetError,
                [0; 5]
            ),
            Ok(Return(0))
        );
        let out = DATA + 24;
        s.store(out, &[0xaa; 4]).unwrap();
        s.store(sp + 32, &[1]).unwrap();
        for (args, code) in [
            ([123, DATA, 1, out, sp], 6),
            ([STDOUT, DATA, 2049, out, sp], 87),
            ([STDOUT, DATA, u32::MAX as u64, out, sp], 87),
            ([STDOUT, DATA, 1, out, sp - 8], 87),
            ([STDOUT, DATA, 1, out, u64::MAX], 998),
            ([STDOUT, DATA + 4095, 1, out, sp], 998),
            ([STDOUT, DATA, 1, 0x400000, sp], 998),
        ] {
            assert_eq!(api(&mut c, &mut s, Api::ConsoleW, args), Ok(Return(0)));
            assert_eq!(api(&mut c, &mut s, Api::GetError, [0; 5]), Ok(Return(code)));
            assert_eq!(s.read(out, 4).unwrap(), [0xaa; 4]);
            assert_eq!(c.line().text(), "Sem texto");
        }
        assert!(c
            .call(
                &mut s,
                Abi::WinDriver,
                1,
                WIN_BASE + Api::GetError as u64,
                [0; 5]
            )
            .is_err());
        assert!(api(&mut c, &mut s, Api::BusInfo, [0; 5]).is_err());
    }
}
