//! Heap privado do processo Win64. Só o conteúdo dos blocos fica em CPL3.
//! O índice ordenado pertence ao contexto e desaparece quando ele termina.
#![forbid(unsafe_code)]
use crate::address::{Space, HEAP_BYTES, HEAP_START};
use alloc::vec::Vec;

const ALIGN: u64 = 16;
const END: u64 = HEAP_START + HEAP_BYTES as u64;
const ZERO: u32 = 8;
const IN_PLACE: u32 = 16;
const _: () = assert!(HEAP_START.is_multiple_of(ALIGN) && END.is_multiple_of(ALIGN));

#[derive(Clone, Copy)]
struct Block {
    start: u64,
    size: u64,
}

impl Block {
    fn end(self) -> u64 {
        // Mesmo um pedido de zero bytes reserva um endereço exclusivo.
        self.start + self.size.max(1).next_multiple_of(ALIGN)
    }
}

#[derive(Default)]
pub struct Heap {
    blocks: Vec<Block>,
}

impl Heap {
    // Identificador local à tabela de cada processo, separado dos endereços.
    pub const HANDLE: u64 = 0x103;

    fn index(&self, ptr: u64) -> Option<usize> {
        self.blocks.binary_search_by_key(&ptr, |b| b.start).ok()
    }

    // As lacunas contíguas se fundem ao remover um bloco. O limite físico
    // admite no máximo HEAP_BYTES / 16 entradas, mesmo para tamanhos nulos.
    fn gap(&self, size: u64) -> Option<(usize, Block)> {
        let mut block = Block {
            start: HEAP_START,
            size,
        };
        for (index, used) in self.blocks.iter().enumerate() {
            if block.end() <= used.start {
                return Some((index, block));
            }
            block.start = used.end();
        }
        (block.end() <= END).then_some((self.blocks.len(), block))
    }

    pub fn alloc(&mut self, mem: &mut Space, handle: u64, flags: u32, size: u64) -> Option<u64> {
        if handle != Self::HANDLE || flags & !ZERO != 0 || size > HEAP_BYTES as u64 {
            return None;
        }
        let (index, block) = self.gap(size)?;
        self.blocks.try_reserve(1).ok()?;
        fill(mem, block, None, flags)?;
        self.blocks.insert(index, block);
        Some(block.start)
    }

    pub fn size(&self, handle: u64, flags: u32, ptr: u64) -> Option<u64> {
        if handle != Self::HANDLE || flags != 0 {
            return None;
        }
        Some(self.blocks[self.index(ptr)?].size)
    }

    pub fn free(&mut self, handle: u64, flags: u32, ptr: u64) -> bool {
        if handle != Self::HANDLE || flags != 0 {
            return false;
        }
        if ptr == 0 {
            return true;
        }
        let Some(index) = self.index(ptr) else {
            return false;
        };
        self.blocks.remove(index);
        true
    }

    pub fn realloc(
        &mut self,
        mem: &mut Space,
        handle: u64,
        flags: u32,
        ptr: u64,
        size: u64,
    ) -> Option<u64> {
        if handle != Self::HANDLE || flags & !(ZERO | IN_PLACE) != 0 || size > HEAP_BYTES as u64 {
            return None;
        }
        let index = self.index(ptr)?;
        let old = self.blocks[index];
        let new = Block { start: ptr, size };
        let limit = self.blocks.get(index + 1).map_or(END, |b| b.start);
        if new.end() <= limit {
            fill(mem, new, Some(old), flags)?;
            self.blocks[index] = new;
            return Some(ptr);
        }
        if flags & IN_PLACE != 0 {
            return None;
        }
        // O bloco antigo participa da busca e não pode se sobrepor à cópia.
        // Só o retiramos do índice após validar e preencher todo o destino.
        let (at, other) = self.gap(size)?;
        fill(mem, other, Some(old), flags)?;
        self.blocks.remove(index);
        self.blocks.insert(at - usize::from(at > index), other);
        Some(other.start)
    }
}

// Transfere em partes pequenas sem usar os endereços do programa como
// ponteiros do núcleo. Uma falha mantém intactos os bytes do bloco original.
fn fill(mem: &mut Space, dst: Block, source: Option<Block>, flags: u32) -> Option<()> {
    let size = dst.size as usize;
    mem.read(dst.start, size.max(1)).ok()?;
    let mut scratch = [0u8; 256];
    let mut keep = 0;
    if let Some(src) = source {
        keep = size.min(src.size as usize);
        if src.start != dst.start {
            for pos in (0..keep).step_by(scratch.len()) {
                let n = (keep - pos).min(scratch.len());
                scratch[..n].copy_from_slice(mem.read(src.start + pos as u64, n).ok()?);
                mem.store(dst.start + pos as u64, &scratch[..n]).ok()?;
            }
        }
    }
    if flags & ZERO != 0 {
        scratch.fill(0);
        for pos in (keep..size).step_by(scratch.len()) {
            let n = (size - pos).min(scratch.len());
            mem.store(dst.start + pos as u64, &scratch[..n]).ok()?;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        address::WIN_BASE,
        image::{Abi, Api, Plan},
        services::{Action, Console},
    };
    const H: u64 = Heap::HANDLE;
    const ALL: u64 = HEAP_BYTES as u64;

    fn process(abi: Abi) -> Space {
        let mut p = Plan::new(abi, 0x400000);
        p.segment(0x400000, &[0xc3], 1, false, true).unwrap();
        let mut mem = Space::create().unwrap();
        mem.load(&p).unwrap();
        mem
    }

    #[test]
    fn alinha_reune_lacunas_e_zera_ao_reutilizar() {
        let mut mem = process(Abi::Win64);
        let mut heap = Heap::default();
        let a = heap.alloc(&mut mem, H, 0, 0).unwrap();
        let b = heap.alloc(&mut mem, H, 0, 1).unwrap();
        let c = heap.alloc(&mut mem, H, 0, 17).unwrap();
        let d = heap.alloc(&mut mem, H, 0, ALL - 64).unwrap();
        assert_eq!((a, b, c, d), (HEAP_START, a + 16, a + 32, a + 64));
        assert_eq!(heap.size(H, 0, a), Some(0));
        assert_eq!(heap.size(H, 0, c), Some(17));
        assert_eq!(heap.alloc(&mut mem, H, 0, 1), None);
        assert_eq!(heap.alloc(&mut mem, H, 0, 0), None);
        mem.store(b, &[0xab; 49]).unwrap();
        assert!(heap.free(H, 0, c));
        assert!(heap.free(H, 0, b));
        assert_eq!(heap.alloc(&mut mem, H, ZERO, 48), Some(b));
        assert_eq!(mem.read(b, 48).unwrap(), [0; 48]);
        assert_eq!(mem.read(d, 1).unwrap(), [0xab]);
        assert!(heap.free(H, 0, b));
        assert!(heap.free(H, 0, d));
        assert!(heap.free(H, 0, a));
        assert_eq!(heap.alloc(&mut mem, H, ZERO, ALL), Some(HEAP_START));
        assert!(mem
            .read(HEAP_START, HEAP_BYTES)
            .unwrap()
            .iter()
            .all(|&x| x == 0));
    }

    #[test]
    fn realoca_nos_dois_sentidos_com_copia_e_sem_danificar_vizinhos() {
        let mut mem = process(Abi::Win64);
        let mut heap = Heap::default();
        mem.store(HEAP_START, &vec![0x33; HEAP_BYTES]).unwrap();
        let before = heap.alloc(&mut mem, H, 0, 4096).unwrap();
        let p = heap.alloc(&mut mem, H, 0, 513).unwrap();
        let guard = heap.alloc(&mut mem, H, 0, 16).unwrap();
        mem.store(p, &[0xac; 513]).unwrap();
        let moved = heap.realloc(&mut mem, H, ZERO, p, 1027).unwrap();
        assert!(moved > guard);
        assert_eq!(mem.read(moved, 513).unwrap(), [0xac; 513]);
        assert_eq!(mem.read(moved + 513, 514).unwrap(), [0; 514]);
        assert_eq!(heap.size(H, 0, p), None);
        let right = heap.alloc(&mut mem, H, 0, 2048).unwrap();
        assert_eq!(right, moved + 1040);
        assert!(heap.free(H, 0, before));
        assert_eq!(heap.realloc(&mut mem, H, ZERO, moved, 1500), Some(before));
        assert_eq!(mem.read(before, 513).unwrap(), [0xac; 513]);
        assert_eq!(mem.read(before + 513, 987).unwrap(), [0; 987]);
        assert_eq!(mem.read(guard, 16).unwrap(), [0x33; 16]);
        assert_eq!(mem.read(right, 2048).unwrap(), [0x33; 2048]);
        assert_eq!(heap.size(H, 0, moved), None);
        assert_eq!(heap.size(H, 0, before), Some(1500));
        assert_eq!(heap.size(H, 0, right), Some(2048));
    }

    #[test]
    fn falhas_de_realocacao_preservam_dados_e_tamanho() {
        let mut mem = process(Abi::Win64);
        let mut heap = Heap::default();
        let p = heap.alloc(&mut mem, H, 0, 16).unwrap();
        let q = heap.alloc(&mut mem, H, 0, 16).unwrap();
        mem.store(p, b"abcdefghijklmnop").unwrap();
        for (handle, flags, ptr, n) in [
            (H, IN_PLACE, p, 17),
            (H, ZERO | IN_PLACE, p, 17),
            (H, ZERO, p, ALL),
            (H, 0, p, u64::MAX),
            (H, 4, p, 16),
            (0, 0, p, 16),
            (H, 0, p + 1, 16),
            (H, 0, 0, 16),
            (H, 0, u64::MAX, 16),
        ] {
            assert_eq!(heap.realloc(&mut mem, handle, flags, ptr, n), None);
            assert_eq!(heap.size(H, 0, p), Some(16));
            assert_eq!(mem.read(p, 16).unwrap(), b"abcdefghijklmnop");
        }
        assert!(heap.free(H, 0, q));
        assert_eq!(heap.realloc(&mut mem, H, 0, p, 3), Some(p));
        assert_eq!(heap.realloc(&mut mem, H, IN_PLACE | ZERO, p, ALL), Some(p));
        assert_eq!(mem.read(p, 3).unwrap(), b"abc");
        assert!(mem
            .read(p + 3, HEAP_BYTES - 3)
            .unwrap()
            .iter()
            .all(|&b| b == 0));
    }

    #[test]
    fn rejeita_parametros_invalidos_e_outros_perfis() {
        let mut mem = process(Abi::Win64);
        let mut heap = Heap::default();
        for (h, flags, size) in [
            (0, 0, 16),
            (H, 4, 16),
            (H, IN_PLACE, 1),
            (H, 0, ALL + 1),
            (H, 0, u64::MAX),
        ] {
            assert_eq!(heap.alloc(&mut mem, h, flags, size), None);
        }
        let p = heap.alloc(&mut mem, H, 0, 32).unwrap();
        for (h, flags, ptr) in [
            (0, 0, p),
            (H, ZERO, p),
            (H, 0, p + 16),
            (H, 0, END),
            (H, 0, u64::MAX),
        ] {
            assert!(!heap.free(h, flags, ptr));
            assert_eq!(heap.size(h, flags, ptr), None);
        }
        assert!(heap.free(H, 0, p));
        assert!(!heap.free(H, 0, p));
        for abi in [Abi::Linux, Abi::WinDriver] {
            let mut other = process(abi);
            assert_eq!(heap.alloc(&mut other, H, 0, 1), None);
            assert_eq!(heap.alloc(&mut other, H, ZERO, 16), None);
        }
    }

    #[test]
    fn as_cinco_chamadas_usam_o_contexto_privado_da_tarefa() {
        fn call(c: &mut Console, mem: &mut Space, op: Api, args: [u64; 5]) -> u64 {
            match c
                .call(mem, Abi::Win64, 11, WIN_BASE + op as u64, args)
                .unwrap()
            {
                Action::Return(value) => value,
                _ => panic!("Retorno inesperado"),
            }
        }
        let mut a = Console::default();
        let mut b = Console::default();
        let mut ma = process(Abi::Win64);
        let mut mb = process(Abi::Win64);
        let h = call(&mut a, &mut ma, Api::GetProcessHeap, [0; 5]);
        let p = call(&mut a, &mut ma, Api::HeapAlloc, [h, 8, 64, 0, 0]);
        let args = [h, 0, p, 0, 0];
        assert_eq!(p, HEAP_START);
        ma.store(p, b"privado").unwrap();
        assert_eq!(call(&mut b, &mut mb, Api::HeapSize, args), u64::MAX);
        assert_eq!(call(&mut b, &mut mb, Api::HeapFree, args), 0);
        assert_eq!(call(&mut b, &mut mb, Api::GetError, [0; 5]), 87);
        assert_eq!(call(&mut b, &mut mb, Api::HeapAlloc, [h, 0, 2, 0, 0]), p);
        assert_eq!(mb.read(p, 2).unwrap(), [0; 2]);
        assert_eq!(call(&mut a, &mut ma, Api::HeapReAlloc, [h, 0, p, 99, 0]), p);
        assert_eq!(call(&mut a, &mut ma, Api::HeapSize, args), 99);
        assert_eq!(ma.read(p, 7).unwrap(), b"privado");
        assert_eq!(call(&mut a, &mut ma, Api::HeapFree, args), 1);
        assert_eq!(call(&mut b, &mut mb, Api::HeapSize, args), 2);
    }
}
