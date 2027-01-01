//! Entrada por consulta ao controlador i8042 do QEMU. O firmware entrega o
//! teclado ativo com tradução para o conjunto 1. Texto em Latin-1 e atalhos C0.
use crate::serial::{in8, out8};

const STATUS: u16 = 0x64;
const DATA: u16 = 0x60;
const AUX: u8 = 0x20;
const LIMIT: usize = 40_000;

// Eventos C1 após os atalhos do navegador (0x80..=0x98).
pub const PRINT: u8 = 0x9b;
pub const LOCK_SESSION: u8 = 0x99;
pub const CONFIRM_LOGOUT: u8 = 0x9a;
const CTRL: u8 = 0b000011;
const ALT: u8 = 0b001100;
const SUPER: u8 = 0b110000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Key(u8),
    Mouse { dx: i32, dy: i32, left: bool },
}

#[derive(Default)]
struct Mouse {
    active: bool,
    packet: [u8; 3],
    used: usize,
}

impl Mouse {
    fn decode(&mut self, data: u8) -> Option<Input> {
        if !self.active || (self.used == 0 && data & 8 == 0) {
            return None;
        }
        self.packet[self.used] = data;
        self.used += 1;
        if self.used < 3 {
            return None;
        }
        self.used = 0;
        let [flags, x, y] = self.packet;
        if flags & 0xc0 != 0 {
            return None;
        } // deslocamento excedeu nove bits
        let delta = |low: u8, mask| i32::from(low) - if flags & mask != 0 { 256 } else { 0 };
        Some(Input::Mouse {
            dx: delta(x, 0x10),
            dy: -delta(y, 0x20), // no PS/2, positivo aponta para cima
            left: flags & 1 != 0,
        })
    }
}

// i8042 compartilhado. Apenas a CPU de inicialização usa estas portas.
fn send(port: u16, value: u8) -> bool {
    for _ in 0..LIMIT {
        let status = unsafe { in8(STATUS) };
        if status == 0xff {
            return false;
        }
        if status & 2 == 0 {
            unsafe { out8(port, value) };
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

pub struct Keyboard {
    extended: bool,
    pause_left: u8,
    shift: u8,
    modifiers: u8,
    session_keys: u8,
    caps: bool,
    caps_down: bool,
    br: bool,
    accent: Option<u8>,
    mouse: Mouse,
    pending: [u8; 16],
    count: usize,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            extended: false,
            pause_left: 0,
            shift: 0,
            modifiers: 0,
            session_keys: 0,
            caps: false,
            caps_down: false,
            br: true,
            accent: None,
            mouse: Mouse::default(),
            pending: [0; 16],
            count: 0,
        }
    }
}

impl Keyboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// ABNT2 é o padrão. Repetir a opção ativa preserva uma composição pendente.
    pub fn set_br(&mut self, enabled: bool) {
        if enabled != self.br {
            self.br = enabled;
            self.accent = None;
        }
    }

    // Durante a negociação, um byte de teclado nunca vale como resposta
    // do mouse. Guardar a entrada já traduzida até a próxima consulta.
    fn aux_reply(&mut self) -> Option<u8> {
        for _ in 0..LIMIT {
            let status = unsafe { in8(STATUS) };
            if status == 0xff {
                return None;
            }
            if status & 1 == 0 {
                core::hint::spin_loop();
                continue;
            }
            let data = unsafe { in8(DATA) };
            if status & 0xc0 != 0 {
                continue;
            }
            if status & AUX != 0 {
                return Some(data);
            }
            self.defer(data);
        }
        None
    }

    pub(crate) fn defer(&mut self, data: u8) {
        if let Some(key) = self.decode(data) {
            self.enqueue(key);
        }
    }

    fn enqueue(&mut self, key: u8) {
        if self.count < self.pending.len() {
            self.pending[self.count] = key;
            self.count += 1;
        }
    }

    fn command(&mut self, value: u8) -> bool {
        send(STATUS, 0xd4) && send(DATA, value) && self.aux_reply() == Some(0xfa)
    }

    /// Liga somente a porta auxiliar. Mantém a tradução e o estado do
    /// teclado configurados pelo firmware. Nenhuma espera é ilimitada.
    pub fn enable_mouse(&mut self) -> bool {
        self.mouse = Mouse::default();
        if !send(STATUS, 0xa8) {
            return false;
        }
        for _ in 0..64 {
            let status = unsafe { in8(STATUS) };
            if status & 1 == 0 || status == 0xff {
                break;
            }
            let data = unsafe { in8(DATA) };
            if status & (0xc0 | AUX) == 0 {
                self.defer(data);
            }
        }
        // O reset desfaz uma eventual negociação IntelliMouse do firmware.
        let ok = self.command(0xff)
            && self.aux_reply() == Some(0xaa)
            && self.aux_reply() == Some(0)
            && self.command(0xf6)
            && self.command(0xf4);
        self.mouse.active = ok;
        ok
    }

    pub(crate) fn pending(&mut self) -> Option<Input> {
        if self.count != 0 {
            let key = self.pending[0];
            self.pending.copy_within(1..self.count, 0);
            self.count -= 1;
            return Some(Input::Key(key));
        }
        None
    }
    pub fn poll(&mut self) -> Option<Input> {
        if let Some(key) = self.pending() {
            return Some(key);
        }
        let status = unsafe { in8(STATUS) };
        if status == 0xff || status & 1 == 0 {
            return None;
        }
        self.route(status, unsafe { in8(DATA) })
    }

    fn route(&mut self, status: u8, data: u8) -> Option<Input> {
        if status & 0xc0 != 0 {
            if status & AUX != 0 {
                self.mouse.used = 0;
            } else {
                self.extended = false;
                self.pause_left = 0;
                self.modifiers = 0;
                self.session_keys = 0;
                self.shift = 0;
                self.caps_down = false;
                self.accent = None;
            }
            return None;
        }
        if status & AUX != 0 {
            return self.mouse.decode(data);
        }
        self.decode(data).map(Input::Key)
    }

    fn decode(&mut self, byte: u8) -> Option<u8> {
        if self.pause_left != 0 {
            self.pause_left -= 1;
            return None;
        }
        let extended = core::mem::take(&mut self.extended);
        match byte {
            0xe0 => {
                self.extended = true;
                return None;
            }
            0xe1 => {
                self.pause_left = 5;
                return None;
            }
            _ => {}
        }
        let code = byte & 0x7f;
        let down = byte & 0x80 == 0;
        // Cada lado tem seu próprio bit, inclusive as duas teclas Super.
        let bit = match code {
            0x1d => 1 << u8::from(extended),
            0x38 => 4 << u8::from(extended),
            0x5b | 0x5c if extended => 16 << (code - 0x5b),
            _ => 0,
        };
        if bit != 0 {
            if down {
                self.modifiers |= bit;
            } else {
                self.modifiers &= !bit;
            }
            return None;
        }
        if !extended {
            match code {
                0x2a | 0x36 => {
                    let bit = if code == 0x2a { 1 } else { 2 };
                    if down {
                        self.shift |= bit;
                    } else {
                        self.shift &= !bit;
                    }
                    return None;
                }
                0x3a => {
                    if down && !self.caps_down {
                        self.caps = !self.caps;
                    }
                    self.caps_down = down;
                    return None;
                }
                _ => {}
            }
        }
        // Consumir a repetição da tecla até a soltura, mesmo que Super,
        // Ctrl ou Alt tenha sido solto antes. Evita inserir texto no PIN.
        let trigger = match (extended, code) {
            (false, 0x26) => 1, // L
            (true, 0x53) => 2,  // Delete
            (false, 0x53) => 4, // Delete no teclado numérico
            _ => 0,
        };
        if !down {
            self.session_keys &= !trigger;
            return None;
        }
        if trigger & self.session_keys != 0 {
            return None;
        }
        if trigger != 0 && self.shift == 0 {
            let mods = self.modifiers;
            let lock = trigger == 1 && mods & SUPER != 0 && mods & (CTRL | ALT) == 0;
            let logout = trigger != 1 && mods & CTRL != 0 && mods & ALT != 0 && mods & SUPER == 0;
            if lock || logout {
                self.accent = None;
                self.session_keys |= trigger;
                return Some(if lock { LOCK_SESSION } else { CONFIRM_LOGOUT });
            }
        }
        if self.modifiers == 4 && ((extended && code == 0x47) || (!extended && code == 0x20)) {
            self.accent = None;
            return Some(if extended { 0x88 } else { 0x1f }); // Alt+Home e Alt+D
        }
        if !extended && self.modifiers == 4 && matches!(code, 0x21 | 0x12) {
            self.accent = None;
            return Some(0x80); // Alt+F ou Alt+E
        }
        if !extended && matches!(self.modifiers, 1..=3) {
            match (code, self.shift != 0) {
                (0x19, false) => return Some(PRINT),
                (0x1e, false) => return Some(0x8c), // Ctrl+A
                (0x13, false) => return Some(0x8d), // Ctrl+R
                (0x02..=0x0a, false) => return Some(0x90 + code - 2), // Ctrl+1 a Ctrl+9
                (0x23, false) => return Some(0x81), // Ctrl+H
                (0x24, false) => return Some(0x82), // Ctrl+J
                (0x18, true) => return Some(0x83),  // Ctrl+Shift+O
                _ => (),
            }
        }
        if !extended && matches!(self.modifiers, 1..=3) && code == 0x0f {
            self.accent = None;
            return Some(if self.shift == 0 { 5 } else { 6 }); // Ctrl+[Shift+]Tab
        }
        if !extended && matches!(self.modifiers, 1..=3) && matches!(code, 0x14 | 0x11 | 0x26) {
            self.accent = None;
            return Some(match code {
                0x14 => 0x1d,
                0x11 => 0x1e,
                _ => 0x1f,
            }); // Ctrl+T, Ctrl+W, Ctrl+L
        }
        if !extended && code == 0x1f && matches!(self.modifiers, 1..=3) {
            self.accent = None;
            return Some(0x1c); // Ctrl + S
        }
        if self.br && !extended && self.modifiers == 8 {
            self.accent = None;
            return Some(match code {
                0x10 => b'/',
                0x11 => b'?',
                0x12 | 0x73 => 0xb0,
                0x13 => 0xae,
                0x1b => 0xaa,
                0x2b => 0xba,
                0x2e => 0xa9,
                0x32 => 0xb5,
                0x02 => 0xb9,
                0x03 => 0xb2,
                0x04 => 0xb3,
                0x05 => 0xa3,
                0x06 => 0xa2,
                0x07 => 0xac,
                0x0d => 0xa7,
                _ => return None,
            });
        }
        if extended && self.modifiers == 4 && matches!(code, 0x4b | 0x4d) {
            return Some(if code == 0x4b { 0x02 } else { 0x03 });
        }
        if self.modifiers != 0 {
            return None;
        }
        if extended {
            return match code {
                0x1c => self.compose(b'\n'),
                0x35 => self.compose(b'/'),
                0x47 => Some(0x89), // Home
                0x4f => Some(0x8a), // End
                0x53 => Some(0x8b), // Delete
                0x48 => Some(0x84), // acima
                0x50 => Some(0x85), // abaixo
                0x4b => Some(0x86), // esquerda
                0x4d => Some(0x87), // direita
                _ => None,          // Inclui os falsos Shifts de Print Screen.
            };
        }
        let shifted = self.shift != 0;
        let symbol = |plain, upper| if shifted { upper } else { plain };
        if self.br {
            let dead = match code {
                0x1a => Some(symbol(0xb4, b'\x60')),
                0x28 => Some(symbol(b'~', b'^')),
                0x07 if shifted => Some(0xa8),
                _ => None,
            };
            if let Some(accent) = dead {
                return self.accent.replace(accent);
            }
        }
        let c = match code {
            0x01 => 27,
            0x02..=0x0b => {
                (if shifted {
                    b"!@#$%^&*()"
                } else {
                    b"1234567890"
                })[(code - 2) as usize]
            }
            0x0c => symbol(b'-', b'_'),
            0x0d => symbol(b'=', b'+'),
            0x0e => 8,
            0x0f => 9,                           // Tab
            0x3b..=0x44 => 0x11 + (code - 0x3b), // F1 a F10
            0x27 if self.br => {
                if self.caps ^ shifted {
                    0xc7
                } else {
                    0xe7
                }
            }
            0x29 if self.br => symbol(b'\'', b'"'),
            0x1b if self.br => symbol(b'[', b'{'),
            0x2b if self.br => symbol(b']', b'}'),
            0x35 if self.br => symbol(b';', b':'),
            0x1a => symbol(b'[', b'{'),
            0x1b => symbol(b']', b'}'),
            0x29 => symbol(b'\x60', b'~'),
            0x10..=0x19 => b"qwertyuiop"[(code - 0x10) as usize],
            0x1c => b'\n',
            0x1e..=0x26 => b"asdfghjkl"[(code - 0x1e) as usize],
            0x27 => symbol(b';', b':'),
            0x28 => symbol(b'\'', b'"'),
            0x2b | 0x56 => symbol(b'\\', b'|'),
            0x37 => b'*',
            0x2c..=0x32 => b"zxcvbnm"[(code - 0x2c) as usize],
            0x33 => symbol(b',', b'<'),
            0x34 => symbol(b'.', b'>'),
            0x35 | 0x73 => symbol(b'/', b'?'), // Inclui a tecla extra ABNT2.
            0x39 => b' ',
            // Os códigos E0 de navegação já foram tratados acima. Os dígitos
            // físicos do bloco numérico independem do Num Lock do firmware.
            0x47..=0x49 => b'7' + (code - 0x47),
            0x4a => b'-',
            0x4b..=0x4d => b'4' + (code - 0x4b),
            0x4e => b'+',
            0x4f..=0x51 => b'1' + (code - 0x4f),
            0x52 => b'0',
            _ => return None,
        };
        self.compose(if self.caps ^ shifted {
            c.to_ascii_uppercase()
        } else {
            c
        })
    }

    fn compose(&mut self, key: u8) -> Option<u8> {
        let Some(accent) = self.accent.take() else {
            return Some(key);
        };
        if key < 32 {
            return (key != 8).then_some(key);
        }
        if key == b' ' {
            return Some(accent);
        }
        let letters = match accent {
            0xb4 => "áéíóúÁÉÍÓÚ",
            b'\x60' => "àèìòùÀÈÌÒÙ",
            b'^' => "âêîôûÂÊÎÔÛ",
            0xa8 => "äëïöüÄËÏÖÜ",
            b'~' => "ã\0\0õ\0Ã\0\0Õ\0",
            _ => "",
        };
        if let Some(c) = b"aeiouAEIOU"
            .iter()
            .position(|&k| k == key)
            .and_then(|i| letters.chars().nth(i))
            .filter(|&c| c != '\0')
        {
            return Some(c as u8);
        }
        if accent == b'~' && matches!(key, b'N' | b'n') {
            return Some(if key == b'N' { 0xd1 } else { 0xf1 });
        }
        // Combinação ausente no Latin-1. Entregar ambos na ordem de digitação.
        self.enqueue(key);
        Some(accent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translate(bytes: &[u8]) -> Vec<u8> {
        let mut keyboard = Keyboard::new();
        bytes.iter().filter_map(|&b| keyboard.decode(b)).collect()
    }

    #[test]
    fn bloqueio_consumido_ate_soltar_l_sem_afetar_ctrl_l() {
        for side in [0x5b, 0x5c] {
            assert_eq!(
                translate(&[
                    0x1a,
                    0xe0,
                    side,
                    0x26,
                    0x26,
                    0xe0,
                    side | 0x80,
                    0x26,
                    0xa6,
                    0x26,
                    0xa6,
                    0x1d,
                    0x26,
                    0xa6,
                    0x9d,
                ]),
                [LOCK_SESSION, b'l', 0x1f]
            );
        }
    }

    #[test]
    fn confirmacao_exige_ctrl_alt_e_delete_e_nao_repete() {
        assert_eq!(
            translate(&[
                0x1d, 0x38, 0xe0, 0x53, 0xe0, 0x53, 0x9d, 0xb8, 0xe0, 0x53, 0xe0, 0xd3, 0xe0, 0x53,
                0xe0, 0xd3,
            ]),
            [CONFIRM_LOGOUT, 0x8b]
        );
        assert_eq!(
            translate(&[0xe0, 0x38, 0xe0, 0x53, 0xe0, 0x1d, 0x53, 0xd3]),
            [CONFIRM_LOGOUT]
        );
        assert!(translate(&[0x1d, 0xe0, 0x53, 0x38, 0x26]).is_empty());
    }

    #[test]
    fn pin_numerico_com_enter_e_navegacao_em_ambos_os_layouts() {
        for br in [true, false] {
            let mut k = Keyboard::new();
            k.set_br(br);
            let bytes = [
                0x52, 0xd2, 0x4f, 0x50, 0x51, 0x4b, 0x4c, 0x4d, 0x47, 0x48, 0x49, 0xe0, 0x1c, 0xe0,
                0x9c, 0xe0, 0x4b, 0xe0, 0x4d,
            ];
            assert_eq!(
                bytes
                    .into_iter()
                    .filter_map(|b| k.decode(b))
                    .collect::<Vec<_>>(),
                b"0123456789\n\x86\x87"
            );
        }
    }

    #[test]
    fn atalhos_da_interface_e_controles_distintos() {
        assert_eq!(
            translate(&[
                0x0f, 0x8f, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x1d, 0x1f, 0x9f, 0x9d,
                0xe0, 0x1d, 0x1f, 0xe0, 0x9d, 0x1f
            ]),
            [9, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x1c, 0x1c, b's']
        );
    }

    #[test]
    fn f9_e_f10_sem_repetir_na_soltura() {
        for br in [true, false] {
            let mut k = Keyboard::new();
            k.set_br(br);
            assert_eq!(k.decode(0x43), Some(0x19));
            assert_eq!(k.decode(0xc3), None);
            assert_eq!(k.decode(0x44), Some(0x1a));
            assert_eq!(k.decode(0xc4), None);
        }
    }

    #[test]
    fn abnt2_texto_latin1_e_atalhos() {
        let mut k = Keyboard::new();
        // "ação Ç É ê ü à", seguido de AltGr+Q, AltGr+W, / e barra vertical.
        let keys = [
            0x1e, 0x27, 0x28, 0x1e, 0x18, 0x39, 0x2a, 0x27, 0xaa, 0x39, 0x1a, 0x2a, 0x12, 0xaa,
            0x39, 0x2a, 0x28, 0xaa, 0x12, 0x39, 0x2a, 0x07, 0xaa, 0x16, 0x39, 0x2a, 0x1a, 0xaa,
            0x1e, 0xe0, 0x38, 0x10, 0x11, 0xe0, 0xb8, 0x73, 0x2a, 0x56, 0xaa,
        ];
        let text: String = keys
            .into_iter()
            .filter_map(|code| k.decode(code))
            .map(char::from)
            .collect();
        assert_eq!(text, "ação Ç É ê ü à/?/|");
    }

    #[test]
    fn acentos_pendentes_e_troca_de_layout() {
        let mut k = Keyboard::new();
        assert_eq!(k.decode(0x28), None);
        k.set_br(true);
        assert_eq!(k.decode(0x39), Some(b'~'));
        assert_eq!(k.decode(0x1a), None);
        assert_eq!(k.decode(0x0e), None);
        assert_eq!(k.decode(0x1e), Some(b'a'));
        assert_eq!(k.decode(0x28), None);
        assert_eq!(k.decode(0x2d), Some(b'~'));
        assert_eq!(k.poll(), Some(Input::Key(b'x')));
        assert_eq!(k.decode(0x1a), None);
        k.set_br(false);
        assert_eq!(k.decode(0x27), Some(b';'));
        assert_eq!(k.decode(0x1e), Some(b'a'));
    }

    #[test]
    fn mouse_e_teclado_intercalados() {
        let mut k = Keyboard::new();
        k.mouse.active = true;
        assert_eq!(k.route(0x21, 0x29), None);
        assert_eq!(k.route(1, 0x1e), Some(Input::Key(b'a')));
        assert_eq!(k.route(0x21, 200), None);
        assert_eq!(
            k.route(0x21, 250),
            Some(Input::Mouse {
                dx: 200,
                dy: 6,
                left: true
            })
        );
        assert_eq!(k.route(0x21, 0x18), None);
        assert_eq!(k.route(0x21, 100), None);
        assert_eq!(
            k.route(0x21, 201),
            Some(Input::Mouse {
                dx: -156,
                dy: -201,
                left: false
            })
        );
    }

    #[test]
    fn erro_de_mouse_recupera_sincronia() {
        let mut k = Keyboard::new();
        k.mouse.active = true;
        for byte in [1, 2, 0x48, 10, 8, 0x89, 9, 0, 8] {
            assert_eq!(k.route(0x21, byte), None);
        }
        assert_eq!(k.route(0xa1, 123), None);
        assert_eq!(k.route(0x21, 9), None);
        assert_eq!(k.route(0x21, 0), None);
        assert_eq!(
            k.route(0x21, 0),
            Some(Input::Mouse {
                dx: 0,
                dy: 0,
                left: true
            })
        );
        k.defer(0x1e);
        k.defer(0x30);
        assert_eq!(k.poll(), Some(Input::Key(b'a')));
        assert_eq!(k.poll(), Some(Input::Key(b'b')));
    }

    #[test]
    fn simbolos_de_shell_us() {
        let mut k = Keyboard::new();
        k.set_br(false);
        let bytes = [
            0x2b, 0x0d, 0x0c, 0x39, 0x2a, 0x2b, 0x0d, 0x09, 0x33, 0x34, 0xaa, 0x37,
        ];
        assert_eq!(
            bytes
                .into_iter()
                .filter_map(|c| k.decode(c))
                .collect::<Vec<_>>(),
            b"\\=- |+*<>*"
        );
    }

    #[test]
    fn comandos_e_edicao() {
        assert_eq!(
            translate(&[
                0x1e, 0x9e, 0x24, 0x16, 0x20, 0x1e, 0x39, 0x73, 0x02, 0x0b, 0x34, 0x0c, 0x0e, 0x1c,
                0x01
            ]),
            b"ajuda /10.-\x08\n\x1b"
        );
    }

    #[test]
    fn modificadores_e_repeticao_do_caps() {
        assert_eq!(
            translate(&[
                0x2a, 0x36, 0xaa, 0x1e, 0xb6, 0x1e, 0x3a, 0x3a, 0xba, 0x1e, 0x2a, 0x1e, 0x73, 0xaa,
                0x3a, 0x1e
            ]),
            b"AaAa?a"
        );
    }

    #[test]
    fn teclado_de_abas_e_menu_sem_inserir_letras() {
        assert_eq!(
            translate(&[0xe0, 0x47, 0xe0, 0x4f, 0xe0, 0x53, 0x1d, 0x1e, 0x13, 0x02, 0x0a, 0x9d]),
            [0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x90, 0x98]
        );
        assert_eq!(translate(&[0x38, 0xe0, 0x47, 0x20, 0xb8]), [0x88, 0x1f]);
        assert_eq!(
            translate(&[
                0x38, 0x2f, 0x21, 0xb8, 0x1d, 0x0f, 0x2a, 0x0f, 0x18, 0xaa, 0x23, 0x24, 0x9d, 0xe0,
                0x48, 0xe0, 0x50, 0xe0, 0x4b, 0xe0, 0x4d, 0x0f
            ]),
            [0x80, 5, 6, 0x83, 0x81, 0x82, 0x84, 0x85, 0x86, 0x87, 9]
        );
    }

    #[test]
    fn teclas_especiais_nao_alteram_o_texto() {
        assert_eq!(
            translate(&[
                0xe1, 0x1d, 0x45, 0xe1, 0x9d, 0xc5, 0xe0, 0x2a, 0xe0, 0x37, 0x1e, 0x1d, 0x2e, 0x9d,
                0xe0, 0x38, 0x1e, 0xe0, 0xb8, 0xe0, 0x48, 0xe0, 0x35, 0xe0, 0x1c
            ]),
            b"a\x84/\n"
        );
    }
}
