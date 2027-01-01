//! DEFLATE cru (RFC 1951). O destino guarda a janela sem alocação nem recursão.
#![forbid(unsafe_code)]
type Result<T> = core::result::Result<T, &'static str>;
fn require(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or("fluxo DEFLATE inválido")
}
fn span(data: &[u8], pos: usize, len: usize) -> Result<&[u8]> {
    data.get(pos..pos.checked_add(len).ok_or("tamanho inválido")?)
        .ok_or("bloco DEFLATE truncado")
}
struct Bits<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn read(&mut self, n: usize) -> Result<usize> {
        require(self.pos + n <= self.bytes.len() * 8)?;
        let mut v = 0;
        for shift in 0..n {
            let bit = (self.bytes[self.pos / 8] >> (self.pos % 8)) & 1;
            v |= (bit as usize) << shift;
            self.pos += 1;
        }
        Ok(v)
    }
}

// Tabela canônica ordenada por comprimento e depois por símbolo.
struct Huffman {
    counts: [usize; 16],
    symbols: [u16; 288],
}
impl Huffman {
    fn new(lengths: &[u8], allow_single: bool) -> Result<Self> {
        let mut table = Self {
            counts: [0; 16],
            symbols: [0; 288],
        };
        require(lengths.len() <= table.symbols.len())?;
        for &n in lengths {
            require(n <= 15)?;
            if n != 0 {
                table.counts[n as usize] += 1;
            }
        }
        let mut free = 1;
        let mut next = [0usize; 16];
        for i in 1..=15 {
            next[i] = next[i - 1] + table.counts[i - 1];
            require(table.counts[i] <= free * 2)?;
            free = free * 2 - table.counts[i];
        }
        require(free == 0 || (allow_single && table.counts[1] == 1 && free == 1 << 14))?;
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                let slot = &mut next[length as usize];
                table.symbols[*slot] = symbol as u16;
                *slot += 1;
            }
        }
        Ok(table)
    }
    fn decode(&self, bits: &mut Bits<'_>) -> Result<usize> {
        let (mut first, mut code) = (0, 0);
        for &count in &self.counts[1..] {
            // Ao contrário dos campos numéricos, o primeiro bit do código
            // de Huffman é o de maior peso.
            code = 2 * code + bits.read(1)?;
            if code < count {
                return Ok(self.symbols[first + code] as usize);
            }
            code -= count;
            first += count;
        }
        Err("código DEFLATE inválido")
    }
}

fn tables(bits: &mut Bits<'_>, kind: usize) -> Result<(Huffman, Option<Huffman>)> {
    if kind == 1 {
        let mut lengths = [8; 288];
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        return Ok((
            Huffman::new(&lengths, false)?,
            Some(Huffman::new(&[5; 32], false)?),
        ));
    }
    require(kind == 2)?;
    let nl = 257 + bits.read(5)?;
    let nd = 1 + bits.read(5)?;
    require(nl <= 286 && nd <= 30)?;
    let order = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut sizes = [0; 19];
    for &i in &order[..4 + bits.read(4)?] {
        sizes[i] = bits.read(3)? as u8;
    }
    let codes = Huffman::new(&sizes, false)?;
    let mut lengths = [0; 316];
    let mut at = 0;
    while at < nl + nd {
        let (value, n) = match codes.decode(bits)? {
            n @ 0..=15 => (n as u8, 1),
            16 if at != 0 => (lengths[at - 1], 3 + bits.read(2)?),
            17 => (0, 3 + bits.read(3)?),
            18 => (0, 11 + bits.read(7)?),
            _ => return Err("repetição DEFLATE inválida"),
        };
        require(at + n <= nl + nd)?;
        lengths[at..at + n].fill(value);
        at += n;
    }
    require(lengths[256] != 0)?;
    let literals = Huffman::new(&lengths[..nl], true)?;
    let distances = if nd == 1 && lengths[nl] == 0 {
        None // bloco composto apenas de literais
    } else {
        Some(Huffman::new(&lengths[nl..at], true)?)
    };
    Ok((literals, distances))
}

pub fn inflate(input: &[u8], out: &mut [u8]) -> Result<()> {
    const BASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    let mut bits = Bits {
        bytes: input,
        pos: 0,
    };
    let mut at = 0;
    // Também limita o trabalho com blocos vazios e árvores repetidas.
    for _ in 0..256 {
        let last = bits.read(1)? == 1;
        let kind = bits.read(2)?;
        if kind == 0 {
            bits.pos = bits.pos.next_multiple_of(8);
            let len = bits.read(16)?;
            require(len ^ bits.read(16)? == 0xffff && len <= out.len() - at)?;
            out[at..at + len].copy_from_slice(span(input, bits.pos / 8, len)?);
            bits.pos += len * 8;
            at += len;
        } else {
            let (literals, distances) = tables(&mut bits, kind)?;
            loop {
                let symbol = literals.decode(&mut bits)?;
                match symbol {
                    0..=255 => {
                        require(at < out.len())?;
                        out[at] = symbol as u8;
                        at += 1;
                    }
                    256 => break,
                    257..=285 => {
                        let k = symbol - 257;
                        let extra = if k == 28 {
                            0
                        } else {
                            (k / 4).saturating_sub(1)
                        };
                        let n = BASE[k] + bits.read(extra)?;
                        require((k != 27 || n < 258) && n <= out.len() - at)?;
                        let tree = distances.as_ref().ok_or("distância DEFLATE ausente")?;
                        let code = tree.decode(&mut bits)?;
                        require(code < 30)?;
                        let distance = if code < 4 {
                            code + 1
                        } else {
                            let extra = code / 2 - 1;
                            1 + ((2 + code % 2) << extra) + bits.read(extra)?
                        };
                        require(distance <= at)?;
                        // Referências sobrepostas podem reler bytes recém-escritos.
                        for _ in 0..n {
                            out[at] = out[at - distance];
                            at += 1;
                        }
                    }
                    _ => return Err("símbolo DEFLATE reservado"),
                }
            }
        }
        if last {
            return require(at == out.len() && bits.pos.div_ceil(8) == input.len());
        }
    }
    Err("limite de blocos DEFLATE excedido")
}
