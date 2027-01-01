//! O PIN controla a sessão local. Não é uma chave para cifrar a mídia.
//! Mantemos o texto fora do estado gráfico e do registro de preferências.
#![forbid(unsafe_code)]

use core::num::NonZeroU32;
use ring::{
    digest, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use zeroize::Zeroize;

const ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
pub const SIZE: usize = 48;

#[derive(Default)]
pub struct Input {
    digits: [[u8; 4]; 2],
    len: [usize; 2],
}

impl Input {
    pub fn clear(&mut self) {
        self.digits.zeroize();
        self.len = [0; 2];
    }
    pub fn lengths(&self) -> [usize; 2] {
        self.len
    }
    pub fn edit(&mut self, i: usize, key: u8) -> bool {
        let n = &mut self.len[i];
        match key {
            b'0'..=b'9' if *n < 4 => {
                self.digits[i][*n] = key;
                *n += 1;
            }
            8 | 127 | 0x8b if *n != 0 => {
                *n -= 1;
                self.digits[i][*n].zeroize();
            }
            _ => return false,
        }
        true
    }
    pub fn matches(&self) -> bool {
        self.len == [4, 4] && self.digits[0] == self.digits[1]
    }
    pub fn register(&mut self, disk: &[u8; 16], ticks: u64) -> Option<Verifier> {
        if !self.matches() {
            return None;
        }
        let mut record = [0u8; SIZE];
        let (salt, hash) = record.split_at_mut(16);
        if SystemRandom::new().fill(salt).is_err() {
            // O modelo de CPU qemu64 pode não expor RDRAND. Para este sal
            // público, distinguir instalações pelo UUID e pelo instante da
            // confirmação. Nunca usar essa alternativa para chaves ou tokens.
            let mut h = digest::Context::new(&digest::SHA256);
            h.update(b"Seven Genesis S7PREF03");
            h.update(disk);
            h.update(&ticks.to_le_bytes());
            salt.copy_from_slice(&h.finish().as_ref()[..16]);
        }
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ITERATIONS,
            salt,
            &self.digits[0],
            hash,
        );
        self.clear();
        Some(Verifier(record))
    }
    pub fn unlock(&mut self, verifier: &Verifier) -> bool {
        let (salt, hash) = verifier.0.split_at(16);
        let ok = self.len[0] == 4
            && pbkdf2::verify(
                pbkdf2::PBKDF2_HMAC_SHA256,
                ITERATIONS,
                salt,
                &self.digits[0],
                hash,
            )
            .is_ok();
        self.clear();
        ok
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.clear();
    }
}

pub struct Verifier([u8; SIZE]);
impl Verifier {
    pub fn read(data: &[u8]) -> Option<Self> {
        let record: [u8; SIZE] = data.try_into().ok()?;
        if record[..16] == [0; 16] || record[16..] == [0; 32] {
            return None;
        }
        Some(Self(record))
    }
    pub fn bytes(&self) -> &[u8; SIZE] {
        &self.0
    }
}

#[derive(Default)]
pub struct Limit {
    failures: u8,
    start: Option<u64>,
}
impl Limit {
    pub fn failed(&mut self, now: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= 5 {
            self.start = Some(now);
        }
    }
    pub fn waiting(&self) -> bool {
        self.start.is_some()
    }
    pub fn expire(&mut self, now: u64, interval: u64) -> bool {
        // A calibração do ponteiro corresponde a 600 ms.
        if self
            .start
            .is_some_and(|t| now.wrapping_sub(t) >= interval.saturating_mul(50))
        {
            *self = Self::default();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limite_e_temporario_e_nao_se_renova_por_consulta() {
        let mut l = Limit::default();
        for _ in 0..4 {
            l.failed(1);
        }
        assert!(!l.waiting());
        l.failed(3);
        assert!(l.waiting());
        assert!(!l.expire(502, 10));
        assert!(l.expire(503, 10));
        assert!(!l.waiting());
    }

    #[test]
    fn digitos_e_zero_inicial() {
        let mut input = Input::default();
        assert!(!input.edit(0, b'a'));
        assert!(!input.edit(0, b' '));
        assert!(input.register(&[1; 16], 0).is_none());
        for i in 0..2 {
            for &key in b"0492" {
                assert!(input.edit(i, key));
            }
        }
        assert!(!input.edit(1, b'3'));
        assert!(input.matches());
        assert!(input.edit(1, 8));
        assert!(!input.matches());
        input.edit(1, b'5');
        assert!(!input.matches());
        input.clear();
        assert_eq!(input.digits, [[0; 4]; 2]);
        assert!(Verifier::read(&[0; SIZE]).is_none());
    }
}
