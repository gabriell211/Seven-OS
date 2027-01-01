//! Relatórios USB de entrada. Os teclados compartilham o tradutor ABNT2
//! com PS/2, mas cada um tem seu próprio estado de modificadores e acentos.
use crate::keyboard::{Input, Keyboard};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyboard,
    Mouse,
    DualShock,
    Xbox,
}
#[derive(Clone, Copy, Debug)]
pub struct Endpoint {
    pub kind: Kind,
    pub interface: u8,
    pub number: u8,
    pub size: u8,
}
pub fn endpoint(config: &[u8], id: (u16, u16)) -> Option<Endpoint> {
    let mut interface = None;
    let mut bytes = config;
    while !bytes.is_empty() {
        let n = *bytes.first()? as usize;
        if n < 2 {
            return None;
        }
        let desc = bytes.get(..n)?;
        bytes = &bytes[n..];
        match desc[1] {
            4 => {
                if n < 9 {
                    return None;
                }
                interface = match (desc[3], desc[5], desc[6], desc[7], id) {
                    (0, 3, 1, 1, _) => Some((Kind::Keyboard, 8, desc[2])),
                    (0, 3, 1, 2, _) => Some((Kind::Mouse, 3, desc[2])),
                    (0, 3, 0, 0, (0x054c, 0x05c4 | 0x09cc)) => Some((Kind::DualShock, 64, desc[2])),
                    (0, 255, 93, 1, (0x045e, 0x028e)) => Some((Kind::Xbox, 20, desc[2])),
                    _ => None,
                }
            }
            5 if n >= 7 && desc[3] & 3 == 3 && (0x81..=0x8f).contains(&desc[2]) => {
                if let Some((kind, minimum, interface)) = interface {
                    let max = u16::from_le_bytes([desc[4], desc[5]]);
                    if (minimum..=64).contains(&max) && desc[6] != 0 {
                        return Some(Endpoint {
                            kind,
                            interface,
                            number: desc[2] & 15,
                            size: max as u8,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    None
}
fn scan(usage: u8) -> u8 {
    match usage {
        4..=29 => [
            30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47,
            17, 45, 21, 44,
        ][(usage - 4) as usize],
        30..=39 => usage - 28,
        40..=57 => [
            28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 43, 39, 40, 41, 51, 52, 53, 58,
        ][(usage - 40) as usize],
        58..=67 => usage + 1,
        68 => 87,
        69 => 88,
        73..=82 => [82, 71, 73, 83, 79, 81, 77, 75, 80, 72][(usage - 73) as usize],
        84 => 53,
        85 => 55,
        86 => 74,
        87 => 78,
        88 => 28,
        89..=99 => [79, 80, 81, 75, 76, 77, 71, 72, 73, 82, 83][(usage - 89) as usize],
        100 => 86,
        135 => 115,
        _ => 0,
    }
}
#[derive(Default)]
pub struct Reports {
    keys: Keyboard,
    prev: [u8; 8],
    back: bool,
}
impl Reports {
    pub fn pending(&mut self) -> Option<Input> {
        self.keys.pending()
    }
    fn keyboard(&mut self, b: &[u8]) -> Option<Input> {
        let report: [u8; 8] = b.try_into().ok()?;
        if b[1] != 0 || b[2..].iter().any(|k| (1..=3).contains(k)) {
            return None;
        }
        let old = core::mem::replace(&mut self.prev, report);
        for (i, code) in [29, 42, 56, 91, 29, 54, 56, 92].into_iter().enumerate() {
            let bit = 1 << i;
            if (old[0] ^ b[0]) & bit != 0 {
                if matches!(i, 3 | 4 | 6 | 7) {
                    self.keys.defer(0xe0);
                }
                self.keys
                    .defer(code | if b[0] & bit == 0 { 128 } else { 0 });
            }
        }
        for (a, other, release) in [(&old[..], b, 128), (b, &old[..], 0)] {
            for i in 2..8 {
                let k = a[i];
                let code = scan(k);
                if code == 0 || a[2..i].contains(&k) || other[2..].contains(&k) {
                    continue;
                }
                if matches!(k, 73..=82 | 84 | 88) {
                    self.keys.defer(0xe0);
                }
                self.keys.defer(code | release);
            }
        }
        self.pending()
    }
    pub fn input(&mut self, kind: Kind, b: &[u8], br: bool) -> Option<Input> {
        let (dx, dy, left, back) = match kind {
            Kind::Keyboard => {
                self.keys.set_br(br);
                return self.keyboard(b);
            }
            Kind::Mouse if b.len() >= 3 => (
                i32::from(b[1] as i8),
                i32::from(b[2] as i8),
                b[0] & 1 != 0,
                false,
            ),
            Kind::DualShock if b.len() == 64 && b[0] == 1 => {
                let (x, y) = *[
                    (0, -1),
                    (1, -1),
                    (1, 0),
                    (1, 1),
                    (0, 1),
                    (-1, 1),
                    (-1, 0),
                    (-1, -1),
                    (0, 0),
                ]
                .get((b[5] & 15) as usize)?;
                (x * 6, y * 6, b[5] & 32 != 0, b[5] & 64 != 0)
            }
            Kind::Xbox if b.len() == 20 && b[..2] == [0, 20] => {
                let bit = |mask: u8| i32::from(b[2] & mask != 0);
                (
                    6 * (bit(8) - bit(4)),
                    6 * (bit(2) - bit(1)),
                    b[3] & 16 != 0,
                    b[3] & 32 != 0,
                )
            }
            _ => return None,
        };
        if !core::mem::replace(&mut self.back, back) && back {
            return Some(Input::Key(27));
        }
        Some(Input::Mouse { dx, dy, left })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teclado_abnt2_e_rollover() {
        let mut hid = Reports::default();
        let mut key = |mods, k| hid.input(Kind::Keyboard, &[mods, 0, k, 0, 0, 0, 0, 0], true);
        assert_eq!(key(2, 4), Some(Input::Key(b'A')));
        assert_eq!(key(2, 1), None);
        assert_eq!(key(2, 4), None);
        assert_eq!(key(0, 51), Some(Input::Key(0xe7)));
        assert_eq!(key(0, 30), Some(Input::Key(b'1')));
    }
    #[test]
    fn quadros_de_controle() {
        let mut h = Reports::default();
        let mut sony = [0; 64];
        sony[0] = 1;
        sony[5] = 34;
        let mut xbox = [0; 20];
        xbox[1..4].copy_from_slice(&[20, 8, 16]);
        for (kind, packet) in [(Kind::DualShock, &sony[..]), (Kind::Xbox, &xbox[..])] {
            assert_eq!(h.input(kind, &packet[1..], true), None);
            assert_eq!(
                h.input(kind, packet, true),
                Some(Input::Mouse {
                    dx: 6,
                    dy: 0,
                    left: true
                })
            );
        }
        xbox[3] = 32;
        assert_eq!(h.input(Kind::Xbox, &xbox, true), Some(Input::Key(27)));
        assert_ne!(h.input(Kind::Xbox, &xbox, true), Some(Input::Key(27)));
    }
    #[test]
    fn descritores_truncados_e_tamanho_excessivo() {
        let mut config = [9, 4, 0, 0, 1, 3, 1, 1, 0, 7, 5, 129, 3, 8, 0, 10];
        for i in 0..config.len() {
            assert!(endpoint(&config[..i], (0, 0)).is_none());
        }
        assert_eq!(endpoint(&config, (0, 0)).unwrap().kind, Kind::Keyboard);
        config[13] = 65;
        assert!(endpoint(&config, (0, 0)).is_none());
        config[0] = 0;
        assert!(endpoint(&config, (0, 0)).is_none());
    }
}
