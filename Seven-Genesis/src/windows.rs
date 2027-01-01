//! Perfil PE32+ mínimo. Toda instrução é interpretada como dados.
//! Sem mapeamento executável, chamadas nativas ou acesso a DLLs.
#![forbid(unsafe_code)]
#[cfg(test)]
pub const SAMPLE: &[u8] = include_bytes!("../tests/windows/prova.exe");

type Check<T> = Result<T, &'static str>;
const MAX_STEPS: usize = 16;
const BOUNDS: &str = "fora dos limites do PE";

fn bytes<const N: usize>(data: &[u8], offset: usize) -> Check<[u8; N]> {
    data.get(offset..)
        .and_then(|tail| tail.first_chunk::<N>())
        .copied()
        .ok_or(BOUNDS)
}

fn word(data: &[u8], offset: usize) -> Check<u16> {
    Ok(u16::from_le_bytes(bytes(data, offset)?))
}

fn dword(data: &[u8], offset: usize) -> Check<u32> {
    Ok(u32::from_le_bytes(bytes(data, offset)?))
}

struct Section<'a> {
    start: u32,
    data: &'a [u8],
}

impl<'a> Section<'a> {
    fn at(&self, rva: u32) -> Check<&'a [u8]> {
        let offset = rva.checked_sub(self.start).ok_or(BOUNDS)?;
        self.data.get(offset as usize..).ok_or(BOUNDS)
    }
}

// Cada seção deste perfil cabe em uma página e não tem cauda virtual.
fn section<'a>(
    pe: &'a [u8],
    header: &[u8],
    rva: u32,
    raw: &mut usize,
    flags: u32,
) -> Check<Section<'a>> {
    let len = dword(header, 8)? as usize;
    let size = dword(header, 16)? as usize;
    if len == 0
        || len > size
        || size > 4096
        || !size.is_multiple_of(512)
        || dword(header, 12)? != rva
        || dword(header, 20)? as usize != *raw
        || dword(header, 36)? != flags
    {
        return Err("secao PE fora do perfil");
    }
    let end = raw.checked_add(size).ok_or(BOUNDS)?;
    let data = pe.get(*raw..end).ok_or(BOUNDS)?;
    *raw = end;
    Ok(Section {
        start: rva,
        data: &data[..len],
    })
}

// Armazenamos apenas RVAs da IAT, jamais ponteiros nativos.
struct Imports {
    exit: u32,
    debug: Option<u32>,
    message_box: Option<u32>,
}

fn imports(opt: &[u8], data: &Section<'_>) -> Check<Imports> {
    let gui = word(opt, 68)? == 2;
    let dirs = opt.get(112..240).ok_or(BOUNDS)?;
    for (index, dir) in dirs.as_chunks::<8>().0.iter().enumerate() {
        if index != 1 && index != 12 && *dir != [0; 8] {
            return Err("diretorio PE fora do perfil");
        }
    }

    // Cada DLL tem um descritor de 20 bytes e uma lista de símbolos.
    // O último descritor e o último elemento de cada lista são nulos.
    let count = if gui { 2 } else { 1 };
    let desc_size = dword(dirs, 12)? as usize;
    let iat = dword(dirs, 12 * 8)?;
    let size = dword(dirs, 12 * 8 + 4)? as usize;
    if desc_size != (count + 1) * 20 || (gui && size != 32) || (!gui && !matches!(size, 16 | 24)) {
        return Err("importacao PE fora do perfil");
    }
    let table = data.at(dword(dirs, 8)?)?.get(..desc_size).ok_or(BOUNDS)?;
    if table[count * 20..] != [0; 20] {
        return Err("descritor final invalido");
    }
    let addresses = data.at(iat)?.get(..size).ok_or(BOUNDS)?;
    let mut cursor = 0;
    let mut exit = None;
    let mut debug = None;
    let mut message_box = None;
    for desc in table[..count * 20].as_chunks::<20>().0 {
        let name = data.at(dword(desc, 12)?)?;
        let kernel = name.starts_with(b"KERNEL32.dll\0");
        if !(kernel || gui && name.starts_with(b"USER32.dll\0"))
            || bytes::<8>(desc, 4)? != [0; 8]
            || dword(desc, 16)? != iat.checked_add(cursor as u32).ok_or(BOUNDS)?
        {
            return Err("descritor PE fora do perfil");
        }
        let lookup = data.at(dword(desc, 0)?)?;
        let start = cursor;
        loop {
            let slot = bytes::<8>(addresses, cursor)?;
            if slot != bytes::<8>(lookup, cursor - start)? || dword(&slot, 4)? != 0 {
                return Err("IAT invalida ou importacao por ordinal");
            }
            let address = iat.checked_add(cursor as u32).ok_or(BOUNDS)?;
            cursor += 8;
            if slot == [0; 8] {
                if cursor == start + 8 {
                    return Err("lista de importacoes vazia");
                }
                break;
            }
            // Ignora os dois bytes de sugestão de busca (Hint).
            let symbol = data.at(dword(&slot, 0)?)?.get(2..).ok_or(BOUNDS)?;
            if kernel && symbol.starts_with(b"ExitProcess\0") && exit.is_none() {
                exit = Some(address);
            } else if kernel
                && !gui
                && symbol.starts_with(b"OutputDebugStringA\0")
                && debug.is_none()
            {
                debug = Some(address);
            } else if !kernel && symbol.starts_with(b"MessageBoxA\0") && message_box.is_none() {
                message_box = Some(address);
            } else {
                return Err("funcao fora do perfil");
            }
        }
    }
    if cursor != size || gui != message_box.is_some() {
        return Err("importacoes incompletas");
    }
    Ok(Imports {
        exit: exit.ok_or("ExitProcess ausente")?,
        debug,
        message_box,
    })
}

fn message(bytes: &[u8]) -> Check<&[u8]> {
    let end = bytes
        .iter()
        .take(65)
        .position(|&b| b == 0)
        .ok_or("texto longo ou sem NUL")?;
    if end == 0 || !bytes[..end].iter().all(|b| (32..=126).contains(b)) {
        return Err("texto ASCII invalido");
    }
    Ok(&bytes[..end])
}

enum Rcx {
    Empty,
    Number(i32),
    Rva(u32),
}

type Output<'a> = (i32, Option<&'a [u8]>);

/// Pedido de diálogo MB_OK. Ambos os campos apontam para texto ASCII do PE.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Dialog<'a> {
    pub title: &'a str,
    pub text: &'a str,
}

type Execution<'a> = (Output<'a>, Option<Dialog<'a>>);

fn string_at<'a>(data: &Section<'a>, arg: Option<u32>) -> Check<&'a str> {
    let rva = arg.ok_or("argumento de texto ausente")?;
    core::str::from_utf8(message(data.at(rva)?)?).map_err(|_| "texto invalido")
}

fn interpret<'a>(
    mut code: &[u8],
    entry: u32,
    iat: Imports,
    data: &Section<'a>,
) -> Check<Execution<'a>> {
    let initial_len = code.len();
    let relative = |remaining: usize, displacement: [u8; 4]| {
        entry
            .checked_add((initial_len - remaining) as u32)
            .and_then(|next| next.checked_add_signed(i32::from_le_bytes(displacement)))
            .ok_or(BOUNDS)
    };
    let mut rcx = Rcx::Empty;
    let mut rdx = None;
    let mut r8 = None;
    let mut r9 = None;
    let mut eax = None;
    let mut dialog = None;
    let mut output = None;
    let mut shadow_space = false;
    for _ in 0..MAX_STEPS {
        code = match code {
            [0x48, 0x83, 0xec, 40, rest @ ..] if !shadow_space => {
                // sub rsp, 40 reserva a área da ABI x64 e alinha a pilha simulada.
                shadow_space = true;
                rest
            }
            [0x48, 0x8d, 0x0d, a, b, c, d, rest @ ..] => {
                rcx = Rcx::Rva(relative(rest.len(), [*a, *b, *c, *d])?);
                rest
            }
            [0x48, 0x8d, 0x15, a, b, c, d, rest @ ..] => {
                rdx = Some(relative(rest.len(), [*a, *b, *c, *d])?);
                rest
            }
            [0x4c, 0x8d, 0x05, a, b, c, d, rest @ ..] => {
                r8 = Some(relative(rest.len(), [*a, *b, *c, *d])?);
                rest
            }
            [0x31 | 0x33, 0xc9, rest @ ..] => {
                rcx = Rcx::Number(0);
                rest
            }
            [0x45, 0x31 | 0x33, 0xc9, rest @ ..] => {
                r9 = Some(0);
                rest
            }
            [0x41, 0xb9, a, b, c, d, rest @ ..] => {
                r9 = Some(u32::from_le_bytes([*a, *b, *c, *d]));
                rest
            }
            [0x89, 0xc1, rest @ ..] | [0x8b, 0xc8, rest @ ..] => {
                rcx = Rcx::Number(eax.ok_or("EAX indefinido")?);
                rest
            }
            [0xb9, a, b, c, d, rest @ ..] => {
                rcx = Rcx::Number(i32::from_le_bytes([*a, *b, *c, *d]));
                rest
            }
            [0x83, 0xc1, imm, rest @ ..] => {
                let Rcx::Number(value) = rcx else {
                    return Err("ECX indefinido");
                };
                rcx = Rcx::Number(value.wrapping_add(*imm as i8 as i32));
                rest
            }
            [0xff, 0x15, a, b, c, d, rest @ ..] if shadow_space => {
                let slot = relative(rest.len(), [*a, *b, *c, *d])?;
                match rcx {
                    Rcx::Number(status) if slot == iat.exit => {
                        if iat.message_box.is_some() && dialog.is_none() {
                            return Err("dialogo ausente");
                        }
                        return Ok(((status, output), dialog));
                    }
                    Rcx::Rva(rva) if Some(slot) == iat.debug && output.is_none() => {
                        output = Some(message(data.at(rva)?)?);
                        eax = None;
                    }
                    Rcx::Number(0)
                        if Some(slot) == iat.message_box && r9 == Some(0) && dialog.is_none() =>
                    {
                        // HWND nulo, duas strings e tipo MB_OK. O restante da
                        // sequência só é válido para a resposta única IDOK.
                        let text = string_at(data, rdx)?;
                        let title = string_at(data, r8)?;
                        dialog = Some(Dialog { title, text });
                        output = Some(text.as_bytes());
                        eax = Some(1);
                    }
                    _ => return Err("chamada ou argumento fora do perfil"),
                }
                // Registradores de argumento voláteis na ABI Windows x64.
                rcx = Rcx::Empty;
                rdx = None;
                r8 = None;
                r9 = None;
                rest
            }
            _ => return Err("instrucao fora do perfil x64"),
        }
    }
    Err("limite de instrucoes")
}

// Perfil de uma função folha sem importações. RET encerra a função
// interpretada, sem ler endereço de retorno ou pilha do hospedeiro.
fn leaf(mut code: &[u8]) -> Check<Output<'_>> {
    let mut eax: Option<i32> = None;
    for _ in 0..MAX_STEPS {
        let (op, n, rest) = match code {
            [0xc3, ..] => return Ok((eax.ok_or("ret sem EAX")?, None)),
            [0x31 | 0x33, 0xc0, rest @ ..] => (0xb8, 0, rest), // xor eax,eax
            [op @ (0xb8 | 0x05 | 0x2d | 0x35), a, b, c, d, rest @ ..] => {
                (*op, i32::from_le_bytes([*a, *b, *c, *d]), rest)
            }
            [0x83, op @ (0xc0 | 0xe8 | 0xf0), imm, rest @ ..] => (*op, *imm as i8 as i32, rest),
            [0x81, op @ (0xc0 | 0xe8 | 0xf0), a, b, c, d, rest @ ..] => {
                (*op, i32::from_le_bytes([*a, *b, *c, *d]), rest)
            }
            _ => return Err("instrucao fora do perfil sem imports"),
        };
        let before = || eax.ok_or("EAX indefinido");
        eax = Some(match op {
            0xb8 => n,
            0xc0 | 0x05 => before()?.wrapping_add(n),
            0xe8 | 0x2d => before()?.wrapping_sub(n),
            0xf0 | 0x35 => before()? ^ n,
            _ => return Err("operacao fora do perfil"),
        });
        code = rest;
    }
    Err("limite de instrucoes")
}

#[cfg(test)]
pub fn run(pe: &[u8]) -> Result<i32, &'static str> {
    execute(pe).map(|(status, _)| status)
}

/// Consulta sem efeitos colaterais. Só devolve um pedido se o programa
/// inteiro até ExitProcess puder ser interpretado com a resposta IDOK.
pub fn dialog(pe: &[u8]) -> Result<Option<Dialog<'_>>, &'static str> {
    profile(pe).map(|(_, dialog)| dialog)
}

pub fn execute(pe: &[u8]) -> Result<Output<'_>, &'static str> {
    profile(pe).map(|(result, _)| result)
}

fn profile(pe: &[u8]) -> Check<Execution<'_>> {
    if !pe.starts_with(b"MZ") {
        return Err("assinatura DOS invalida");
    }
    let nt = dword(pe, 0x3c)? as usize;
    if !(64..=1024).contains(&nt) {
        return Err(BOUNDS);
    }
    let coff = pe.get(nt..).ok_or(BOUNDS)?;
    let sections = word(coff, 6)?;
    if !coff.starts_with(b"PE\0\0")
        || word(coff, 4)? != 0x8664
        || !matches!(sections, 1 | 2)
        || word(coff, 20)? != 240
        || word(coff, 22)? != 0x22
    {
        return Err("perfil COFF incompativel");
    }
    let opt = coff.get(24..264).ok_or(BOUNDS)?;
    if word(opt, 0)? != 0x20b
        || dword(opt, 32)? != 4096
        || dword(opt, 36)? != 512
        || dword(opt, 56)? != (u32::from(sections) + 1) * 4096
        || !matches!((sections, word(opt, 68)?), (1 | 2, 3) | (2, 2))
        || dword(opt, 108)? != 16
    {
        return Err("perfil PE32+ incompativel");
    }
    let mut raw = dword(opt, 60)? as usize;
    let end = 264 + usize::from(sections) * 40;
    if !(nt + end..=4096).contains(&raw) || !raw.is_multiple_of(512) {
        return Err("tamanho de cabecalho PE invalido");
    }
    let headers = coff.get(264..end).ok_or(BOUNDS)?;
    let text = section(pe, headers, 0x1000, &mut raw, 0x6000_0020)?;
    let entry = dword(opt, 16)?;
    if sections == 1 {
        if raw != pe.len() || headers[..8] != *b".text\0\0\0"
            || headers[24..36] != [0;12]
            || opt[112..] != [0;128] // sem importações, TLS ou outros diretórios
            || dword(opt, 4)? != dword(headers,16)?
            || opt[8..16] != [0;8]
            || dword(opt,20)? != text.start
        {
            return Err("layout PE sem imports invalido");
        }
        return Ok((leaf(text.at(entry)?)?, None));
    }
    let data = section(pe, &headers[40..], 0x2000, &mut raw, 0x4000_0040)?;
    if raw != pe.len() {
        return Err("dados extras no PE");
    }
    interpret(text.at(entry)?, entry, imports(opt, &data)?, &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUI: &[u8] = include_bytes!("../tests/windows/janela.exe");
    const NORMAL: &[u8] = include_bytes!("../tests/windows/normal.exe");
    const WITH_OUTPUT: &[u8] = include_bytes!("../tests/windows/saida.exe");

    #[test]
    fn gui_reads_both_arguments_and_returns_idok() {
        assert_eq!(
            dialog(GUI),
            Ok(Some(Dialog {
                title: "Janela Win64",
                text: "Ola do Win64"
            }))
        );
        assert_eq!(execute(GUI), Ok((1, Some(b"Ola do Win64".as_slice()))));
        for file in [SAMPLE, WITH_OUTPUT, NORMAL] {
            assert_eq!(dialog(file), Ok(None));
        }

        let mut pe = GUI.to_vec();
        pe[0x600..0x60c].copy_from_slice(b"Mensagem 123");
        pe[0x60d..0x619].copy_from_slice(b"Minha janela");
        pe[0x409] += 1; // LEA RDX passa a apontar para o segundo caractere.
        assert_eq!(
            dialog(&pe),
            Ok(Some(Dialog {
                title: "Minha janela",
                text: "ensagem 123"
            }))
        );
        // Ao zerar ECX em vez de copiar EAX, o programa muda o argumento de ExitProcess.
        pe[0x41d..0x41f].copy_from_slice(&[0x31, 0xc9]);
        assert_eq!(execute(&pe), Ok((0, Some(b"ensagem 123".as_slice()))));
    }

    #[test]
    fn gui_rejects_untrusted_dll_bad_dialogs_and_incomplete_execution() {
        for n in 0..GUI.len() {
            assert!(dialog(&GUI[..n]).is_err(), "prefix {n}");
        }
        let nt = dword(GUI, 0x3c).unwrap() as usize;
        for offset in [
            nt + 24 + 68,
            nt + 24 + 112 + 12,
            nt + 24 + 112 + 100,
            0x405,
            0x409,
            0x410,
            0x414,
            0x419,
            0x41d,
            0x421,
            0x600,
            0x60d,
            0x61c,
            0x630,
            0x640,
            0x644,
            0x668,
            0x678,
            0x688,
            0x690,
            0x6a8,
            0x6c1,
        ] {
            let mut pe = GUI.to_vec();
            pe[offset] ^= 0x80;
            assert!(dialog(&pe).is_err(), "offset {offset:#x}");
            assert!(execute(&pe).is_err(), "offset {offset:#x}");
        }
    }

    #[test]
    fn leaf_interprets_eax_and_uses_the_entrypoint() {
        assert_eq!(execute(NORMAL), Ok((37, None)));
        let mut pe = NORMAL.to_vec();
        pe[0x201] = 10;
        pe[0x207] = 0xff; // add eax,-1
        assert_eq!(execute(&pe), Ok((4, None)));
        let nt = dword(&pe, 0x3c).unwrap() as usize;
        pe[nt + 40] += 1;
        pe[0x201..0x207].copy_from_slice(&[0x31, 0xc0, 0x83, 0xf0, 0x07, 0xc3]);
        assert_eq!(execute(&pe), Ok((7, None)));
        assert_eq!(
            leaf(&[0xb8, 0xff, 0xff, 0xff, 0x7f, 0x05, 1, 0, 0, 0, 0xc3]),
            Ok((i32::MIN, None))
        );
    }

    #[test]
    fn leaf_rejects_extra_mappings_unknown_code_and_missing_register() {
        let nt = dword(NORMAL, 0x3c).unwrap() as usize;
        for at in [
            nt + 24 + 8,
            nt + 24 + 68,
            nt + 24 + 112 + 8,
            nt + 264,
            nt + 264 + 24,
            0x200,
            0x20b,
        ] {
            let mut pe = NORMAL.to_vec();
            pe[at] ^= 0x80;
            assert!(execute(&pe).is_err(), "{at:x}");
        }
        assert!(leaf(&[0xc3]).is_err());
        assert!(leaf(&[0x83, 0xc0, 1, 0xc3]).is_err());
        let mut code = [0x31, 0xc0].repeat(16);
        code.push(0xc3);
        assert_eq!(leaf(&code), Err("limite de instrucoes"));
        assert_eq!(leaf(&code[2..]), Ok((0, None)));
    }

    #[test]
    fn debug_string_reads_the_actual_payload() {
        assert_eq!(execute(SAMPLE), Ok((42, None)));
        assert_eq!(
            execute(WITH_OUTPUT),
            Ok((42, Some(b"Ola do EXE".as_slice())))
        );
        let mut pe = WITH_OUTPUT.to_vec();
        pe[0x600..0x60a].copy_from_slice(b"Genesis 42");
        assert_eq!(execute(&pe), Ok((42, Some(b"Genesis 42".as_slice()))));
        pe[0x407] += 1; // LEA aponta para o segundo byte.
        assert_eq!(execute(&pe), Ok((42, Some(b"enesis 42".as_slice()))));
    }

    #[test]
    fn rejects_unknown_output_call_and_bad_message() {
        for offset in [0x407, 0x40d, 0x640, 0x658, 0x678, 0x600] {
            let mut pe = WITH_OUTPUT.to_vec();
            pe[offset] ^= 0x80;
            assert!(execute(&pe).is_err(), "offset {offset:#x}");
        }
        assert!(message(&[b'A'; 64]).is_err());
        assert!(message(&[b'A'; 65]).is_err());
        let mut limit = [b'A'; 65];
        limit[64] = 0;
        assert_eq!(message(&limit), Ok(&limit[..64]));
    }

    #[test]
    fn exit_process_observes_register_and_signed_add() {
        assert_eq!(run(SAMPLE), Ok(42));
        let mut pe = SAMPLE.to_vec();
        pe[0x400 + 11] = 0xff;
        assert_eq!(run(&pe), Ok(16));
        pe[0x400 + 5..0x400 + 9].copy_from_slice(&i32::MIN.to_le_bytes());
        assert_eq!(run(&pe), Ok(i32::MAX));
    }

    #[test]
    fn rejects_every_truncated_prefix() {
        for sample in [SAMPLE, WITH_OUTPUT, NORMAL] {
            for length in 0..sample.len() {
                assert!(execute(&sample[..length]).is_err(), "prefix {length}");
            }
        }
    }

    #[test]
    fn rejects_bad_headers_sections_instructions_and_imports() {
        let nt = dword(SAMPLE, 0x3c).unwrap() as usize;
        let first = nt + 264;
        for offset in [
            0,
            0x3c,
            nt,
            nt + 4,
            nt + 6,
            nt + 24,
            nt + 40,
            first + 12,
            first + 16,
            first + 36,
            first + 40 + 20,
            0x400,
            0x40e,
            0x600,
            0x638,
            0x64a,
            0x656,
        ] {
            let mut pe = SAMPLE.to_vec();
            pe[offset] ^= 0x80;
            assert!(run(&pe).is_err(), "offset {offset:#x}");
        }
    }
}
