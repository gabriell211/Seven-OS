//! SevenDroid: subconjunto de laboratório de APK e Dalvik, sem salto para código externo.
//! Os leitores operam sobre o módulo de teste da ISO, em uma arquitetura de 64 bits.

#![forbid(unsafe_code)]
#[cfg(test)]
pub const SAMPLE: &[u8] = include_bytes!("../tests/android/prova.apk");
type Result<T> = core::result::Result<T, &'static str>;

fn require(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or("perfil SevenDroid incompatível")
}

fn span(b: &[u8], at: usize, n: usize) -> Result<&[u8]> {
    b.get(at..at.checked_add(n).ok_or("tamanho inválido")?)
        .ok_or("arquivo truncado")
}

fn word(b: &[u8], at: usize) -> Result<u16> {
    let v = span(b, at, 2)?;
    Ok(u16::from_le_bytes([v[0], v[1]]))
}

fn int(b: &[u8], at: usize) -> Result<u32> {
    let v = span(b, at, 4)?;
    Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

pub(crate) fn crc32(b: &[u8]) -> u32 {
    let mut crc = !0u32;
    for x in b {
        crc ^= *x as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

const MAX_BYTES: usize = 65536;

use crate::deflate;

// ZIP sem criptografia, descritores, comentários ou ZIP64. As duas tabelas
// devem concordar e cobrir o arquivo sem sobreposição.
fn unpack_into<'a>(apk: &'a [u8], mut scratch: &'a mut [u8]) -> Result<&'a [u8]> {
    require((22..=MAX_BYTES).contains(&apk.len()))?;
    let mut remaining = MAX_BYTES;
    let end = apk.len() - 22;
    require(span(apk, end, 12)? == b"PK\x05\x06\0\0\0\0\x02\0\x02\0" && word(apk, end + 20)? == 0)?;
    let directory = int(apk, end + 16)? as usize;
    require(directory + int(apk, end + 12)? as usize == end)?;
    let mut central = directory;
    let mut local = 0;
    let mut dex = None;
    let mut manifest = false;
    for _ in 0..2 {
        require(span(apk, central, 4)? == b"PK\x01\x02" && span(apk, local, 4)? == b"PK\x03\x04")?;
        require(int(apk, central + 42)? as usize == local && int(apk, central + 32)? == 0)?;
        require(
            word(apk, local + 6)? == 0 && span(apk, local + 4, 26)? == span(apk, central + 6, 26)?,
        )?;
        let method = word(apk, local + 8)?;
        let compressed = int(apk, local + 18)? as usize;
        let size = int(apk, local + 22)? as usize;
        require(size <= remaining)?;
        remaining -= size;
        let name_len = word(apk, local + 26)? as usize;
        let n = name_len + word(apk, local + 28)? as usize;
        require(span(apk, local + 30, n)? == span(apk, central + 46, n)?)?;
        let payload = span(apk, local + 30 + n, compressed)?;
        let data: &'a [u8] = match method {
            0 if compressed == size => payload,
            8 => {
                let (dest, rest) = scratch
                    .split_at_mut_checked(size)
                    .ok_or("espaço insuficiente para DEFLATE")?;
                scratch = rest;
                deflate::inflate(payload, dest)?;
                dest
            }
            _ => return Err("método ZIP fora do perfil"),
        };
        require(crc32(data) == int(apk, local + 14)?)?;
        match span(apk, local + 30, name_len)? {
            b"AndroidManifest.xml" if !manifest => {
                require(
                    int(data, 0)? == 0x00080003
                        && int(data, 4)? as usize == data.len()
                        && word(data, 8)? == 1,
                )?;
                manifest = true;
            }
            b"classes.dex" if dex.is_none() => dex = Some(data),
            _ => return Err("entrada ZIP desconhecida ou repetida"),
        }
        local += 30 + n + compressed;
        central += 46 + n;
    }
    require(manifest && local == directory && central == end)?;
    dex.ok_or("classes.dex ausente")
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1, 0);
    for x in bytes {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn uleb(b: &[u8], at: &mut usize) -> Result<usize> {
    let mut out = 0;
    for shift in (0..35).step_by(7) {
        let x = *b.get(*at).ok_or("ULEB truncado")?;
        *at += 1;
        require(shift < 28 || x <= 15)?;
        out |= ((x & 127) as usize) << shift;
        if x < 128 {
            return Ok(out);
        }
    }
    Err("ULEB inválido")
}

// Filtra o perfil das tabelas antes de resolver índices do bytecode.
fn section(d: &[u8], at: usize, max: usize, size: usize) -> Result<&[u8]> {
    let n = int(d, at)? as usize;
    let off = int(d, at + 4)? as usize;
    require((1..=max).contains(&n) && off >= 112 && off.is_multiple_of(4))?;
    span(d, off, n * size)
}

fn literal(d: &[u8], index: usize) -> Result<&[u8]> {
    let mut at = int(section(d, 56, 64, 4)?, 4 * index)? as usize;
    require(at >= int(d, 108)? as usize)?;
    let n = uleb(d, &mut at)?;
    require((1..=96).contains(&n))?;
    let text = span(d, at, n)?;
    require(d.get(at + n) == Some(&0) && text.iter().all(|x| (32..=126).contains(x)))?;
    Ok(text)
}

fn descriptor(d: &[u8], index: usize) -> Result<&[u8]> {
    literal(d, int(section(d, 64, 5, 4)?, 4 * index)? as usize)
}

fn entry_class(d: &[u8]) -> Result<&[u8]> {
    let id = int(section(d, 96, 1, 32)?, 0)? as usize;
    let name = descriptor(d, id)?;
    require(
        name.len() >= 3
            && name.starts_with(b"L")
            && name.ends_with(b";")
            && name[1..name.len() - 1].split(|b| *b == b'/').all(|part| {
                !part.is_empty()
                    && part
                        .iter()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$'))
            }),
    )?;
    Ok(name)
}

// Únicos destinos possíveis. Resolve a classe, o nome, o retorno e os parâmetros
// completos, sem identificar métodos por posição fixa ou assinatura de bytes.
enum Method {
    Run,
    Log,
}
fn resolve(d: &[u8], index: usize, target: Method) -> Result<()> {
    let row = span(section(d, 88, 2, 8)?, 8 * index, 8)?;
    let owner = descriptor(d, word(row, 0)? as usize)?;
    let name = literal(d, int(row, 4)? as usize)?;
    let proto = span(section(d, 72, 2, 12)?, 12 * word(row, 2)? as usize, 12)?;
    let short = literal(d, int(proto, 0)? as usize)?;
    let args = int(proto, 8)? as usize;
    require(descriptor(d, int(proto, 4)? as usize)? == b"I")?;
    match target {
        Method::Run => require(
            owner == entry_class(d)?
                && name.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
                && short == b"I"
                && args == 0,
        ),
        Method::Log => {
            require(owner == b"Landroid/util/Log;" && name == b"i" && short == b"ILL")?;
            require(args >= int(d, 108)? as usize && args.is_multiple_of(4) && int(d, args)? == 2)?;
            for at in [args + 4, args + 6] {
                require(descriptor(d, word(d, at)? as usize)? == b"Ljava/lang/String;")?;
            }
            Ok(())
        }
    }
}

// Resolve o único método direto declarado na classe de entrada.
fn entry(d: &[u8]) -> Result<usize> {
    require(span(d, 0, 8)? == b"dex\n039\0" && int(d, 32)? as usize == d.len())?;
    require(int(d, 36)? == 112 && int(d, 40)? == 0x12345678 && int(d, 8)? == adler32(&d[12..]))?;
    let class = section(d, 96, 1, 32)?;
    let start = int(d, 108)? as usize;
    require(start >= int(d, 100)? as usize + 32 && start + int(d, 104)? as usize == d.len())?;
    require(descriptor(d, int(class, 8)? as usize)? == b"Ljava/lang/Object;" && int(d, 80)? == 0)?;
    let mut p = int(class, 24)? as usize;
    require(p >= start && span(d, p, 4)? == [0, 0, 1, 0])?;
    p += 4;
    resolve(d, uleb(d, &mut p)?, Method::Run)?;
    require(uleb(d, &mut p)? == 9)?; // ACC_PUBLIC | ACC_STATIC
    let code = uleb(d, &mut p)?;
    require(code >= start && code.is_multiple_of(4))?;
    Ok(code)
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Empty,
    Int(i32),
    Text(&'a [u8]),
}
fn number(regs: &[Value<'_>], i: usize) -> Result<i32> {
    match regs.get(i) {
        Some(Value::Int(x)) => Ok(*x),
        _ => Err("esperado um inteiro Dalvik"),
    }
}

fn interpret(d: &[u8], code: usize) -> Result<(i32, Option<&[u8]>)> {
    let n = word(d, code)? as usize;
    let outs = word(d, code + 4)?;
    require(
        (1..=16).contains(&n)
            && word(d, code + 2)? == 0
            && matches!(outs, 0 | 2)
            && span(d, code + 6, 6)? == [0; 6],
    )?;
    let count = int(d, code + 12)? as usize;
    require((1..=256).contains(&count))?;
    let stream = span(d, code + 16, count * 2)?;
    let mut regs = [Value::Empty; 16];
    let mut message = None;
    let mut pc = 0;
    while pc < stream.len() {
        let op = stream[pc];
        let arg = stream[pc + 1] as usize;
        pc += 2;
        if op == 0x71 {
            // invoke-static 35c, exatamente dois argumentos e resultado descartado.
            require(arg == 0x20 && outs == 2 && message.is_none())?;
            resolve(d, word(stream, pc)? as usize, Method::Log)?;
            let pair = word(stream, pc + 2)? as usize;
            require(pair <= 255)?;
            let (Value::Text(_tag), Value::Text(text)) = (regs[pair & 15], regs[pair >> 4]) else {
                return Err("Log.i espera duas strings");
            };
            message = Some(text);
            pc += 4;
            continue;
        }
        if op == 0x12 {
            let dest = arg & 15;
            require(dest < n)?;
            regs[dest] = Value::Int((arg as i8 >> 4) as i32);
            continue;
        }
        require(arg < n)?;
        match op {
            0x14 => {
                regs[arg] = Value::Int(int(stream, pc)? as i32);
                pc += 4;
            }
            0x13 => {
                regs[arg] = Value::Int(word(stream, pc)? as i16 as i32);
                pc += 2;
            }
            0x1a => {
                regs[arg] = Value::Text(literal(d, word(stream, pc)? as usize)?);
                pc += 2;
            }
            0x90..=0x9a => {
                let src = span(stream, pc, 2)?;
                let a = number(&regs, src[0] as usize)?;
                let b = number(&regs, src[1] as usize)?;
                let value = match op {
                    0x90 => a.wrapping_add(b),
                    0x91 => a.wrapping_sub(b),
                    0x92 => a.wrapping_mul(b),
                    0x93 if b != 0 => a.wrapping_div(b),
                    0x94 if b != 0 => a.wrapping_rem(b),
                    0x95 => a & b,
                    0x96 => a | b,
                    0x97 => a ^ b,
                    0x98 => a.wrapping_shl(b as u32),
                    0x99 => a.wrapping_shr(b as u32),
                    0x9a => (a as u32).wrapping_shr(b as u32) as i32,
                    _ => return Err("divisao por zero"),
                };
                regs[arg] = Value::Int(value);
                pc += 2;
            }
            0x0f if pc == stream.len() => return Ok((number(&regs, arg)?, message)),
            _ => return Err("instrução Dalvik não implementada"),
        }
    }
    Err("método sem retorno")
}

/// O DEX descomprimido só vive durante esta chamada. O chamador recebe a
/// saída de Log.i no próprio buffer, sem empréstimos da pilha do intérprete.
pub fn execute_into<'a>(apk: &[u8], out: &'a mut [u8; 96]) -> Result<(i32, Option<&'a [u8]>)> {
    let mut scratch = [0; MAX_BYTES];
    let dex = unpack_into(apk, &mut scratch)?;
    let (status, message) = interpret(dex, entry(dex)?)?;
    let Some(message) = message else {
        return Ok((status, None));
    };
    let line = out
        .get_mut(..message.len())
        .ok_or("saída Dalvik muito longa")?;
    line.copy_from_slice(message);
    Ok((status, Some(line)))
}

// Inspeção direta das provas ZIP armazenadas, sem cópia, nos testes antigos.
#[cfg(test)]
fn unpack(apk: &[u8]) -> Result<&[u8]> {
    unpack_into(apk, &mut [])
}

#[cfg(test)]
pub fn execute(apk: &[u8]) -> Result<(i32, Option<&[u8]>)> {
    let dex = unpack(apk)?;
    interpret(dex, entry(dex)?)
}

#[cfg(test)]
pub fn run(apk: &[u8]) -> Result<i32> {
    execute_into(apk, &mut [0; 96]).map(|(status, _)| status)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PACKED: &[u8] = include_bytes!("../tests/android/deflate.apk");

    #[test]
    fn apk_deflate_e_armazenado() {
        let mut out = [0; 96];
        assert_eq!(
            execute_into(PACKED, &mut out),
            Ok((54, Some(b"APK DEFLATE".as_slice())))
        );
        assert_eq!(
            execute_into(LOG, &mut out),
            Ok((42, Some(b"Ola do APK".as_slice())))
        );
        assert_eq!(execute_into(SAMPLE, &mut out), Ok((42, None)));
        assert!(unpack_into(PACKED, &mut [0; 128]).is_err());
        for n in 0..PACKED.len() {
            assert!(run(&PACKED[..n]).is_err());
        }
    }

    #[test]
    fn rejeita_crc_tamanhos_e_metodo_invalidos() {
        let first = int(PACKED, PACKED.len() - 6).unwrap() as usize;
        let second = first
            + 46
            + word(PACKED, first + 28).unwrap() as usize
            + word(PACKED, first + 30).unwrap() as usize;
        for dir in [first, second] {
            let local = int(PACKED, dir + 42).unwrap() as usize;
            assert_eq!(word(PACKED, local + 8).unwrap(), 8);
            // Corrompe ambas as cópias. A simples comparação dos diretórios
            // não basta para detectar tamanho ou CRC incorretos.
            for field in [6, 8, 14, 18, 22, 24] {
                let mut bad = PACKED.to_vec();
                bad[local + field] ^= 1;
                bad[dir + 2 + field] ^= 1;
                let mut out = [123; 96];
                assert!(execute_into(&bad, &mut out).is_err());
                assert_eq!(out, [123; 96]);
            }
            let mut bad = PACKED.to_vec();
            let payload = local
                + 30
                + word(PACKED, local + 26).unwrap() as usize
                + word(PACKED, local + 28).unwrap() as usize;
            bad[payload] |= 0b110;
            assert!(run(&bad).is_err());
        }
    }

    #[test]
    fn blocos_deflate_e_referencias_sobrepostas() {
        // "Seven" × 32, DEFLATE cru com tabela fixa e cópia sobreposta.
        let fixed = [11, 78, 45, 75, 205, 11, 30, 188, 4, 0];
        let mut out = [0; 160];
        deflate::inflate(&fixed, &mut out).unwrap();
        assert!(out.as_chunks::<5>().0.iter().all(|x| x == b"Seven"));
        for n in 0..fixed.len() {
            assert!(deflate::inflate(&fixed[..n], &mut out).is_err());
        }
        assert!(deflate::inflate(&fixed, &mut [0; 159]).is_err());
        assert!(deflate::inflate(&fixed, &mut [0; 161]).is_err());
        // Dois blocos sem compressão dentro do fluxo DEFLATE.
        let stored = b"\0\x02\0\xfd\xffSe\x01\x03\0\xfc\xffven";
        let mut text = [0; 5];
        deflate::inflate(stored, &mut text).unwrap();
        assert_eq!(&text, b"Seven");
        for invalid in [
            &b"\x03\x02\0"[..],                 // referência antes do início
            &b"\x1b\x03\0"[..],                 // símbolo de comprimento reservado
            &b"\x03\x7e\0"[..],                 // símbolo de distância reservado
            &b"\x01\x05\x00\xf0\xffSeven"[..],  // NLEN
            &b"\x01\x05\x00\xfa\xffSeven!"[..], // dados após BFINAL
            &b"\x07"[..],                       // tipo de bloco reservado
        ] {
            assert!(deflate::inflate(invalid, &mut text).is_err());
        }
        let mut empty = [0u8; 257 * 5];
        for block in empty.as_chunks_mut::<5>().0 {
            block[3..].fill(255);
        }
        empty[256 * 5] = 1;
        assert!(deflate::inflate(&empty, &mut []).is_err());
        assert!(deflate::inflate(&empty[5..], &mut []).is_ok());
    }

    #[test]
    fn outra_classe_e_operacoes() {
        let apk = include_bytes!("../tests/android/normal.apk");
        assert_eq!(execute(apk), Ok((35, Some(&b"Outro APK"[..]))));
        let mut d = unpack(apk).unwrap().to_vec();
        let start = entry(&d).unwrap();
        for (opcode, result) in [
            (0x90, 12),
            (0x91, 2),
            (0x92, 35),
            (0x93, 1),
            (0x94, 2),
            (0x95, 5),
            (0x96, 7),
            (0x97, 2),
            (0x98, 224),
            (0x99, 0),
            (0x9a, 0),
        ] {
            d[start + 38] = opcode;
            assert_eq!(interpret(&d, start).unwrap().0, result);
        }
        d[start + 38] = 0x93;
        d[start + 34] = 0;
        assert!(interpret(&d, start).is_err());
    }
    #[test]
    fn apk_soma() {
        assert_eq!(run(SAMPLE), Ok(42));
        let dex = unpack(SAMPLE).unwrap();
        let at = entry(dex).unwrap();
        let mut alt = dex.to_vec();
        alt[at + 18..at + 20].copy_from_slice(&(-32i16).to_le_bytes());
        assert_eq!(interpret(&alt, at), Ok((-9, None)));
    }
    const LOG: &[u8] = include_bytes!("../tests/android/saida.apk");

    #[test]
    fn chamada_log() {
        assert_eq!(execute(SAMPLE), Ok((42, None)));
        assert_eq!(execute(LOG), Ok((42, Some(b"Ola do APK".as_slice()))));
        let d = unpack(LOG).unwrap();
        let off = entry(d).unwrap();
        let mut alt = d.to_vec();
        let text = d.windows(10).position(|s| s == b"Ola do APK").unwrap();
        alt[text..text + 10].copy_from_slice(b"Outro APK!");
        assert_eq!(
            interpret(&alt, off),
            Ok((42, Some(b"Outro APK!".as_slice())))
        );
        // Suprime as três primeiras instruções para garantir que a mera
        // presença da string e da referência a Log.i não gere mensagem.
        alt[off + 16..off + 30].copy_from_slice(&d[off + 30..off + 44]);
        alt[off + 12] = 7;
        assert_eq!(interpret(&alt, off), Ok((42, None)));
    }

    #[test]
    fn rejeita_chamada_invalida() {
        let d = unpack(LOG).unwrap();
        let off = entry(d).unwrap();
        let msg = d.windows(10).position(|s| s == b"Ola do APK").unwrap();
        let logger = d
            .windows(18)
            .position(|s| s == b"Landroid/util/Log;")
            .unwrap();
        let proto = int(d, 76).unwrap() as usize + 12;
        let types = int(d, proto + 8).unwrap() as usize;
        for (at, value) in [
            (off + 4, 0),
            (off + 16, 0x13),
            (off + 22, 255),
            (off + 25, 0x10),
            (off + 26, 1),
            (off + 28, 0xf0),
            (off + 29, 1),
            (msg, 10),
            (logger, b'X'),
            (types + 6, 0),
            (proto + 4, 3),
        ] {
            let mut bad = d.to_vec();
            bad[at] = value;
            assert!(interpret(&bad, off).is_err(), "offset {at}");
        }
        for n in 0..LOG.len() {
            assert!(execute(&LOG[..n]).is_err());
        }
    }

    #[test]
    fn truncamentos() {
        for n in 0..SAMPLE.len() {
            assert!(run(&SAMPLE[..n]).is_err());
        }
        let dex = unpack(SAMPLE).unwrap();
        let off = entry(dex).unwrap();
        for n in 0..dex.len() {
            assert!(entry(&dex[..n]).is_err());
        }
        for n in 0..off + 30 {
            assert!(interpret(&dex[..n], off).is_err());
        }
    }
    #[test]
    fn entradas_invalidas() {
        for at in [6, 8, 14, 30, 60, SAMPLE.len() - 6] {
            let mut f = SAMPLE.to_vec();
            f[at] ^= 1;
            assert!(run(&f).is_err());
        }
        let dex = unpack(SAMPLE).unwrap();
        let off = entry(dex).unwrap();
        for (at, x) in [(0, 17), (12, 200), (16, 0xff), (17, 2), (26, 2), (28, 0x90)] {
            let mut bad = dex.to_vec();
            bad[off + at] = x;
            assert!(interpret(&bad, off).is_err());
        }
        let mut bad = dex.to_vec();
        bad[56] = 255;
        assert!(entry(&bad).is_err());
    }
}
