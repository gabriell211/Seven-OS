//! Preferências e caderno local. Arquivos externos não são interpretados como configuração.
use crate::{http::parse_url, store::Store};
use alloc::{string::String, vec::Vec};

pub struct Text<const N: usize> {
    data: [u8; N],
    len: usize,
}
impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }
}
impl<const N: usize> Text<N> {
    pub fn string(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap_or("")
    }
    pub fn push(&mut self, key: u8) -> bool {
        match key {
            8 | 127 if self.len > 0 => {
                self.len = self.string().char_indices().next_back().unwrap().0;
                self.data[self.len..].fill(0);
            }
            b'\n' | b'\r' | 32..=126 if self.len < N => {
                self.data[self.len] = if key == b'\r' { b'\n' } else { key };
                self.len += 1;
            }
            160..=255 if self.len + 2 <= N => {
                char::from(key).encode_utf8(&mut self.data[self.len..]);
                self.len += 2;
            }
            _ => return false,
        }
        true
    }
}
const HEADER: &[u8; 8] = b"GNS-UI01";
const STYLE: &[u8; 8] = b"GNS-UI02";
const AUDIO: &[u8; 8] = b"GNS-UI03";
const SITES: &[u8; 8] = b"GNS-UI04";
const PROFILE_SIZE: usize = 1024;
const MAX_SITES: usize = 4;
// Assinatura, opções, cinco estilos, volume e quantidade de sites.
const SITES_HEADER: usize = 8 + 1 + 5 * 6 + 1 + 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub theme: u8,
    pub accent: u8,
    pub paper: u8,
    pub glass: u8,
    pub raised: bool,
    pub brightness: u8,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: 0,
            accent: 0,
            paper: 0,
            glass: 60,
            raised: false,
            brightness: 100,
        }
    }
}
impl Look {
    fn bytes(self) -> [u8; 6] {
        [
            self.theme,
            self.accent,
            self.paper,
            self.glass,
            self.raised as u8,
            self.brightness,
        ]
    }
    fn parse(b: &[u8]) -> Option<Self> {
        match b {
            &[theme @ 0..=3, accent @ 0..=6, paper @ 0..=3, glass @ 0..=100, dock @ 0..=1, brightness @ 20..=100] => {
                Some(Self {
                    theme,
                    accent,
                    paper,
                    glass,
                    raised: dock == 1,
                    brightness,
                })
            }
            _ => None,
        }
    }
}
// O nome aqui é apenas uma identificação visual, não uma credencial.
// A serialização em UTF-8 ocupa no máximo 48 bytes para 24 caracteres Latin-1.
const LEGACY_PREFS: usize = 40;
const NAME_CHARS: usize = 24;
const NAME_END: usize = LEGACY_PREFS + NAME_CHARS * 2;
pub(crate) const PREFS_SIZE: usize = NAME_END + crate::auth::SIZE;

#[derive(Clone, Copy)]
pub struct DisplayName([u8; NAME_CHARS * 2]);

impl Default for DisplayName {
    fn default() -> Self {
        Self([0; NAME_CHARS * 2])
    }
}

impl DisplayName {
    pub fn text(&self) -> &str {
        let n = self.0.iter().position(|&v| v == 0).unwrap_or(self.0.len());
        core::str::from_utf8(&self.0[..n]).unwrap_or_default()
    }
    pub fn initial(&self) -> char {
        let first = self
            .text()
            .chars()
            .find(|&c| Self::letter(c))
            .unwrap_or('?');
        match first {
            'à'..='ö' | 'ø'..='þ' => char::from(first as u8 - 32),
            _ => first.to_ascii_uppercase(),
        }
    }
    fn letter(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c,'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ')
    }
    fn allowed(c: char) -> bool {
        Self::letter(c) || matches!(c, ' ' | '-' | '\'' | '.')
    }
    fn parse(data: &[u8]) -> Option<Self> {
        let value = Self(data.try_into().ok()?);
        let text = value.text();
        if data[text.len()..].iter().any(|&b| b != 0)
            || text != text.trim()
            || !text.is_empty() && !value.complete()
            || text.chars().count() > NAME_CHARS
            || !text.chars().all(Self::allowed)
        {
            return None;
        }
        Some(value)
    }
    pub fn complete(&self) -> bool {
        self.text().chars().any(Self::letter)
    }
    pub fn trimmed(&self) -> Self {
        let text = self.text().trim();
        let mut result = Self::default();
        result.0[..text.len()].copy_from_slice(text.as_bytes());
        result
    }
    pub fn edit(&mut self, pos: &mut usize, key: u8) -> bool {
        let text = self.text();
        if !text.is_char_boundary(*pos) {
            return false;
        }
        let n = text.len();
        let previous = text[..*pos]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = *pos + text[*pos..].chars().next().map_or(0, char::len_utf8);
        match key {
            0x86 => *pos = previous,
            0x87 => *pos = next,
            0x89 => *pos = 0,
            0x8a => *pos = n,
            8 | 127 | 0x8b => {
                let (start, end) = if key == 0x8b {
                    (*pos, next)
                } else {
                    (previous, *pos)
                };
                self.0.copy_within(end..n, start);
                self.0[n - (end - start)..].fill(0);
                *pos = start;
            }
            _ => {
                let ch = char::from(key);
                if !Self::allowed(ch) || text.chars().count() >= NAME_CHARS {
                    return false;
                }
                let end = *pos + ch.len_utf8();
                self.0.copy_within(*pos..n, end);
                ch.encode_utf8(&mut self.0[*pos..end]);
                *pos = end;
            }
        }
        true
    }
}

#[path = "accounts.rs"]
mod accounts;
pub(crate) use accounts::Change;
pub struct Personal {
    people: accounts::Registry,
    disk: Option<Store>,
    alternate: Option<Store>,
    machine: Option<crate::machine::Device>,
    // O último estado lido ou confirmado evita acessar a GPT ao editar uma nota.
    confirmed: Option<[u8; PREFS_SIZE]>,
    pub name: DisplayName,
    pub pin: Option<crate::auth::Verifier>,
    pub blocked: bool,
    pub disk_id: [u8; 16],
    settings_error: bool,
    sites: Vec<String>,
    // Um UI02 pode trazer explicitamente os cinco estilos padrão.
    explicit_style: bool,
    pub looks: [Look; 5],
    pub volume: Option<u8>,
    pub light: bool,
    pub contrast: bool,
    pub hide_clock: bool,
    pub br: bool,
    pub note: Text<960>,
    pub dirty: bool,
    error: bool,
}
impl Default for Personal {
    fn default() -> Self {
        Self {
            people: Default::default(),
            disk: None,
            alternate: None,
            machine: None,
            confirmed: None,
            name: DisplayName::default(),
            pin: None,
            blocked: false,
            disk_id: [0; 16],
            settings_error: false,
            sites: Vec::new(),
            explicit_style: false,
            looks: [Look::default(); 5],
            volume: None,
            light: false,
            contrast: false,
            hide_clock: false,
            br: true,
            note: Text::default(),
            dirty: false,
            error: false,
        }
    }
}
impl Personal {
    pub fn clear_session(&mut self) {
        use zeroize::Zeroize;
        self.note.data.zeroize();
        self.note.len = 0;
        self.sites.clear();
        self.dirty = false;
        if self.has_homes() {
            if self.activate(0).is_err() {
                self.block_session();
            }
            return;
        }
        if let Some(disk) = self.disk.as_mut().filter(|d| d.installed()) {
            let mut buf = [0; PROFILE_SIZE];
            let saved = disk
                .load(&mut buf)
                .ok()
                .and_then(|n| Self::read_account(&buf[..n]));
            if let Some(saved) = saved.filter(|s| Some(s.machine_data()) == self.confirmed) {
                self.note = saved.note;
                self.sites = saved.sites;
            } else {
                self.block_session();
            }
            buf.zeroize();
        }
    }
    pub fn profile_name(&self) -> &str {
        if !self.name.text().is_empty() {
            self.name.text()
        } else if cfg!(feature = "laboratorio") {
            "Gabriel" // Perfil usado nas imagens de demonstração.
        } else {
            "Visitante"
        }
    }
    pub fn first_name(&self) -> &str {
        self.profile_name().split(' ').next().unwrap_or_default()
    }
    pub fn profile_initial(&self) -> char {
        if self.name.text().is_empty() {
            self.profile_name().chars().next().unwrap_or('?')
        } else {
            self.name.initial()
        }
    }
    pub fn effective_volume(&self) -> u8 {
        self.volume.filter(|&v| v <= 100).unwrap_or(40)
    }

    pub fn sites(&self) -> &[String] {
        &self.sites
    }

    pub fn valid_site(url: &str) -> bool {
        // O analisador de HTTP restringe a ASCII, rejeita espaços,
        // controles e credenciais e valida o host, a porta e os escapes.
        url.len() <= 128 && !url.contains(['?', '#', '@', '\\']) && parse_url(url).is_ok()
    }

    fn add_site(&mut self, url: &str) -> Result<(), &'static str> {
        if !Self::valid_site(url) {
            return Err("Use um endereço HTTP ou HTTPS sem consulta nem fragmento.");
        }
        if self.sites.len() >= MAX_SITES {
            return Err("Já há quatro sites instalados.");
        }
        if self.sites.iter().any(|site| site == url) {
            return Err("Este site já está instalado.");
        }
        let memory = "Sem memória para guardar o site.";
        self.sites.try_reserve_exact(1).map_err(|_| memory)?;
        let mut site = String::new();
        site.try_reserve_exact(url.len()).map_err(|_| memory)?;
        site.push_str(url);
        self.sites.push(site);
        Ok(())
    }

    pub fn note_limit(&self) -> usize {
        if self.pin.is_some() && (self.disk.is_some() || self.has_homes()) {
            return self.account_limit();
        }
        if self.sites.is_empty() {
            return self.note.data.len();
        }
        let occupied = SITES_HEADER + self.sites.iter().map(|s| 1 + s.len()).sum::<usize>();
        self.note.data.len().min(PROFILE_SIZE - occupied)
    }

    fn account_limit(&self) -> usize {
        PROFILE_SIZE
            .saturating_sub(PREFS_SIZE + 1 + self.sites.iter().map(|s| 1 + s.len()).sum::<usize>())
    }

    // No disco de 8 MiB, um único registro associa PIN, preferências,
    // endereços e nota. A atualização nunca publica uma versão sem PIN.
    fn account_data(&self, buf: &mut [u8; PROFILE_SIZE]) -> Option<usize> {
        self.pin.as_ref()?;
        if !self.name.complete()
            || self.sites.len() > MAX_SITES
            || self.note.len > self.account_limit()
        {
            return None;
        }
        buf[..PREFS_SIZE].copy_from_slice(&self.machine_data());
        buf[PREFS_SIZE] = self.sites.len() as u8;
        let mut at = PREFS_SIZE + 1;
        for site in &self.sites {
            if !Self::valid_site(site) {
                return None;
            }
            buf[at] = site.len() as u8;
            at += 1;
            buf[at..at + site.len()].copy_from_slice(site.as_bytes());
            at += site.len();
        }
        buf[at..at + self.note.len].copy_from_slice(self.note.string().as_bytes());
        Some(at + self.note.len)
    }

    fn read_account(data: &[u8]) -> Option<Self> {
        let (prefs, tail) = data.split_first_chunk::<PREFS_SIZE>()?;
        let mut model = Self::default();
        if !model.restore_machine(prefs) || model.pin.is_none() {
            return None;
        }
        let (&count, mut body) = tail.split_first()?;
        if usize::from(count) > MAX_SITES {
            return None;
        }
        for _ in 0..count {
            let (&n, rest) = body.split_first()?;
            let (url, rest) = rest.split_at_checked(n as usize)?;
            model.add_site(core::str::from_utf8(url).ok()?).ok()?;
            body = rest;
        }
        model.read_note(body)?;
        Some(model)
    }

    fn read_note(&mut self, body: &[u8]) -> Option<()> {
        if core::str::from_utf8(body)
            .ok()?
            .chars()
            .any(|c| !matches!(c,'\n'|' '..='~'|' '..='ÿ'))
        {
            return None;
        }
        self.note.data.get_mut(..body.len())?.copy_from_slice(body);
        self.note.len = body.len();
        Some(())
    }

    pub fn legacy_start(&mut self) -> bool {
        if !self.disk.as_ref().is_some_and(Store::installed)
            || self.error
            || self.note.len > self.account_limit()
        {
            self.block_session();
            return false;
        }
        if self.pin.is_none() {
            return true;
        }
        self.restored(false);
        false
    }

    fn save_account(&mut self) -> Result<(), &'static str> {
        let mut buf = [0; PROFILE_SIZE];
        let size = self
            .account_data(&mut buf)
            .ok_or("Perfil incompleto ou sem espaço")?;
        let dev = self
            .disk
            .as_mut()
            .filter(|d| d.installed())
            .ok_or("Disco indisponível")?;
        dev.save(&buf[..size])?;
        self.dirty = false;
        self.confirmed = Some(self.machine_data());
        crate::log!("PERFIL salvo bytes={size}");
        Ok(())
    }

    pub fn push_note(&mut self, key: u8) -> bool {
        let extra = match key {
            8 | 127 => 0,
            160..=255 => 2,
            _ => 1,
        };
        if self.note.len + extra > self.note_limit() || !self.note.push(key) {
            return false;
        }
        self.dirty = true;
        true
    }

    pub fn toggle_site(&mut self, url: &str) -> Result<(), &'static str> {
        self.change_site(url, Self::save_pending)
    }

    fn change_site(
        &mut self,
        url: &str,
        commit: impl FnOnce(&mut Self) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let removed = if let Some(i) = self.sites.iter().position(|s| s == url) {
            Some((i, self.sites.remove(i)))
        } else {
            self.add_site(url)?;
            if self.note.len > self.note_limit() {
                self.sites.pop();
                return Err("Sem espaço no perfil para instalar o site e manter a nota.");
            }
            None
        };
        let previous = self.dirty;
        self.dirty = true;
        if let Err(reason) = commit(self) {
            // A remoção preserva a capacidade. Nem a restauração da ordem
            // nem o cancelamento de uma adição precisam alocar memória.
            if let Some((i, site)) = removed {
                self.sites.insert(i, site);
            } else {
                self.sites.pop();
            }
            self.dirty = previous;
            return Err(reason);
        }
        Ok(())
    }

    pub fn open(mut disk: Option<Store>) -> Self {
        let Some(ref mut store) = disk else {
            crate::log!("PERFIL temporario");
            return Self::default();
        };
        if store.large_disk() {
            // Destino da instalação. O vão antes das partições nunca guarda o perfil.
            return Self {
                disk,
                ..Self::default()
            };
        }
        let mut buf = [0; PROFILE_SIZE];
        match store.load(&mut buf) {
            Ok(n) => {
                if let Some(mut model) = Self::decode(&buf[..n]) {
                    model.disk = disk;
                    crate::log!(
                        "PERFIL lido bytes={n} claro={} contraste={} br={}",
                        model.light,
                        model.contrast,
                        model.br
                    );
                    return model;
                }
            }
            Err(e) => crate::log!("PERFIL leitura falhou {e}"),
        }
        crate::log!("PERFIL protegido contra gravacao");
        Self {
            error: true,
            ..Self::default()
        }
    }
    fn decode(data: &[u8]) -> Option<Self> {
        if data.len() > PROFILE_SIZE {
            return None;
        }
        let mut model = Self::default();
        if data.is_empty() {
            return Some(model);
        }
        if data.starts_with(b"S7PREF03") {
            return Self::read_account(data);
        }
        let (signature, data) = data.split_first_chunk::<8>()?;
        let (&flags, mut body) = data.split_first()?;
        if signature == STYLE || signature == AUDIO || signature == SITES {
            model.explicit_style = signature == STYLE;
            for look in &mut model.looks {
                let (bytes, rest) = body.split_first_chunk::<6>()?;
                *look = Look::parse(bytes)?;
                body = rest;
            }
            if signature == AUDIO || signature == SITES {
                let (&volume, rest) = body.split_first()?;
                model.volume = match volume {
                    0..=100 => Some(volume),
                    255 if signature == SITES => None,
                    _ => return None,
                };
                body = rest;
            }
            if signature == SITES {
                let (&count, rest) = body.split_first()?;
                if !(1..=MAX_SITES).contains(&usize::from(count)) {
                    return None;
                }
                body = rest;
                for _ in 0..count {
                    let (&len, rest) = body.split_first()?;
                    let (site, rest) = rest.split_at_checked(usize::from(len))?;
                    model.add_site(core::str::from_utf8(site).ok()?).ok()?;
                    body = rest;
                }
            }
        } else if signature != HEADER {
            return None;
        }
        if flags > 15 {
            return None;
        }
        model.read_note(body)?;
        model.br = flags & 4 != 0;
        model.hide_clock = flags & 8 != 0;
        model.light = flags & 1 != 0;
        model.contrast = flags & 2 != 0;
        Some(model)
    }
    fn encode(&self, buf: &mut [u8; PROFILE_SIZE]) -> Option<usize> {
        if self.sites.len() > MAX_SITES || self.volume.is_some_and(|v| v > 100) {
            return None;
        }
        let signature = match self.volume {
            _ if !self.sites.is_empty() => SITES,
            Some(_) => AUDIO,
            None if self.explicit_style || self.looks != [Look::default(); 5] => STYLE,
            None => HEADER,
        };
        buf[..8].copy_from_slice(signature);
        buf[8] = self.light as u8
            | ((self.contrast as u8) << 1)
            | ((self.br as u8) << 2)
            | ((self.hide_clock as u8) << 3);
        let mut offset = 9;
        if signature != HEADER {
            for look in self.looks {
                let bytes = look.bytes();
                Look::parse(&bytes)?;
                buf[offset..offset + 6].copy_from_slice(&bytes);
                offset += 6;
            }
        }
        if signature == AUDIO || signature == SITES {
            buf[offset] = self.volume.unwrap_or(255);
            offset += 1;
        }
        if signature == SITES {
            buf[offset] = self.sites.len() as u8;
            offset += 1;
            for (i, site) in self.sites.iter().enumerate() {
                if !Self::valid_site(site) || self.sites[..i].contains(site) {
                    return None;
                }
                buf[offset] = site.len() as u8;
                offset += 1;
                buf[offset..offset + site.len()].copy_from_slice(site.as_bytes());
                offset += site.len();
            }
        }
        let n = self.note.len + offset;
        buf.get_mut(offset..n)?
            .copy_from_slice(self.note.string().as_bytes());
        Some(n)
    }
    // Os ajustes de máquina têm uma lista explícita de campos. Nunca
    // serializar o caderno, sites ou credenciais. O apelido local fica em claro.
    fn machine_data(&self) -> [u8; PREFS_SIZE] {
        let mut out = [0; PREFS_SIZE];
        out[..8].copy_from_slice(b"S7PREF03");
        if let Some(pin) = &self.pin {
            out[NAME_END..].copy_from_slice(pin.bytes());
        }
        out[8] = self.light as u8
            | (self.contrast as u8) << 1
            | (self.br as u8) << 2
            | (self.hide_clock as u8) << 3;
        for (field, look) in out[9..39].as_chunks_mut::<6>().0.iter_mut().zip(self.looks) {
            *field = look.bytes();
        }
        out[39] = self.volume.unwrap_or(255);
        out[LEGACY_PREFS..NAME_END].copy_from_slice(&self.name.0);
        out
    }

    fn restore_machine(&mut self, data: &[u8]) -> bool {
        let (name, pin) = match data.len() {
            LEGACY_PREFS if &data[..8] == b"S7PREF01" => (DisplayName::default(), None),
            NAME_END if &data[..8] == b"S7PREF02" => {
                let Some(name) = DisplayName::parse(&data[LEGACY_PREFS..]) else {
                    return false;
                };
                (name, None)
            }
            PREFS_SIZE if &data[..8] == b"S7PREF03" => {
                let Some(name) = DisplayName::parse(&data[LEGACY_PREFS..NAME_END]) else {
                    return false;
                };
                let Some(pin) = crate::auth::Verifier::read(&data[NAME_END..]) else {
                    return false;
                };
                if !name.complete() {
                    return false;
                }
                (name, Some(pin))
            }
            _ => return false,
        };
        if data[8] > 15 {
            return false;
        }
        let mut looks = [Look::default(); 5];
        for (look, field) in looks.iter_mut().zip(data[9..39].as_chunks::<6>().0) {
            let Some(style) = Look::parse(field) else {
                return false;
            };
            *look = style;
        }
        let volume = match data[39] {
            255 => None,
            v @ 0..=100 => Some(v),
            _ => return false,
        };
        self.name = name;
        self.pin = pin;
        self.looks = looks;
        self.volume = volume;
        self.light = data[8] & 1 != 0;
        self.contrast = data[8] & 2 != 0;
        self.br = data[8] & 4 != 0;
        self.hide_clock = data[8] & 8 != 0;
        true
    }

    pub fn machine(&mut self, dev: crate::machine::Device, intact: bool) -> bool {
        let first = self.read_machine(dev.clone(), intact);
        if !self.blocked && self.bind_accounts(&dev).is_err() {
            crate::log!("PESSOAS falha de leitura");
            self.block_session();
            return false;
        }
        first
    }
    fn read_machine(&mut self, mut dev: crate::machine::Device, intact: bool) -> bool {
        let mut buf = [0; PREFS_SIZE];
        if !intact || !dev.available() {
            let result = crate::store::read_session(&mut dev, &mut buf);
            self.read_only_session(result, &buf);
            return false;
        }
        match dev.read_preferences(&mut buf) {
            Ok((0, false)) => {
                self.machine = Some(dev);
                true
            }
            Ok((n, true)) => {
                self.read_only_session(Ok(Some(n)), &buf);
                false
            }
            Ok((n, false)) if n <= buf.len() && self.restore_machine(&buf[..n]) => {
                self.machine = Some(dev);
                if self.pin.is_none() {
                    // Perfil V1 ou V2. O cadastro é obrigatório antes de entrar.
                    return true;
                }
                self.restored(false);
                false
            }
            _ => {
                self.block_session();
                false
            }
        }
    }

    fn restored(&mut self, read_only: bool) {
        self.confirmed = Some(self.machine_data());
        crate::log!(
            "PRIMEIRO restaurado br={} contraste={} tema={} somente_leitura={}",
            self.br,
            self.contrast,
            self.looks[0].theme,
            read_only
        );
    }

    fn block_session(&mut self) {
        crate::log!("PRIMEIRO preferencias invalidas, entrada bloqueada");
        self.settings_error = true;
        self.blocked = true;
    }

    pub fn read_only_session(&mut self, result: Result<Option<usize>, &'static str>, buf: &[u8]) {
        match result {
            // Nunca liberar uma sessão se o marcador de instalação estiver ausente.
            // Uma instalação marcada sem PIN não pode pular o cadastro
            // simplesmente porque o dispositivo passou a ser somente leitura.
            Ok(Some(n))
                if n == PREFS_SIZE
                    && n <= buf.len()
                    && self.restore_machine(&buf[..n])
                    && self.pin.is_some() =>
            {
                self.restored(true)
            }
            _ => self.block_session(),
        }
    }
    pub fn confirm_settings(&mut self) -> Result<(), &'static str> {
        if self.blocked || self.pin.is_none() || !self.name.complete() {
            return Err("Perfil incompleto");
        }
        if self.disk.is_some() {
            let result = self.save_account();
            self.error = result.is_err();
            return result;
        }
        if self.has_homes() {
            let result = self.save_local();
            self.settings_error = result.is_err();
            return result;
        }
        let dev = self.machine.as_ref().ok_or("Ajustes indisponíveis")?;
        let data = self.machine_data();
        if !self.settings_error && self.confirmed == Some(data) {
            return Ok(());
        }
        let result = dev.write_preferences(&data);
        self.settings_error = result.is_err();
        if result.is_ok() {
            self.confirmed = Some(data);
            self.attach_owner()?;
        }
        result
    }
    pub fn settings_status(&self) -> &'static str {
        if self.settings_error || self.error {
            "Falha ao salvar"
        } else if self.confirmed.is_some() && self.machine.is_none() && self.disk.is_none() {
            "Só leitura"
        } else if self.machine.is_some() || self.writable() {
            if self.dirty {
                "Por salvar"
            } else {
                "Salvo"
            }
        } else {
            "Nesta sessão"
        }
    }
    pub fn save(&mut self) {
        let _ = self.save_pending();
    }
    fn save_pending(&mut self) -> Result<(), &'static str> {
        if !self.dirty {
            return Ok(());
        }
        if self.machine.is_some() || (self.pin.is_some() && self.disk.is_some()) {
            let result = self.confirm_settings();
            if result.is_ok() {
                self.dirty = false;
            }
            return result;
        }
        let mut buf = [0; PROFILE_SIZE];
        let Some(n) = self.encode(&mut buf) else {
            self.error = true;
            crate::log!("PERFIL falha ao salvar preferencias invalidas");
            return Err("Não foi possível salvar o perfil.");
        };
        if let Some(store) = self.disk.as_mut() {
            match store.save(&buf[..n]) {
                Ok(()) => {
                    self.dirty = false;
                    self.error = false;
                    crate::log!("PERFIL salvo bytes={n}");
                }
                Err(reason) => {
                    self.error = true;
                    crate::log!("PERFIL falha ao salvar {reason}");
                    return Err("Falha ao salvar no disco pessoal.");
                }
            }
        }
        Ok(())
    }
    pub fn status(&self) -> &'static str {
        if self.error {
            "Falha no disco. Dados só na memória."
        } else if self.has_homes() && !self.guest() {
            if self.dirty {
                "Alterações por salvar"
            } else if self.writable_home() {
                "Seven Dados"
            } else {
                "Só leitura"
            }
        } else if self.disk.is_none() {
            "Somente nesta sessão"
        } else if self.dirty {
            "Alterações por salvar"
        } else {
            "Disco pessoal"
        }
    }
    pub fn large_disk(&self) -> bool {
        self.disk.as_ref().is_some_and(Store::large_disk)
    }
    pub fn target(&self) -> bool {
        self.disk.as_ref().is_some_and(Store::target)
    }
    pub fn add_target(&mut self, drive: Option<Store>) {
        if self.target() {
            self.alternate = drive.filter(|s| s.target() && s.large_disk() == self.large_disk());
        }
    }
    pub fn ports(&self) -> [Option<(u8, u8)>; 2] {
        [&self.disk, &self.alternate].map(|s| s.as_ref().filter(|s| s.target()).map(|s| s.location))
    }
    pub fn install(
        &mut self,
        index: usize,
        port: Option<(u8, u8)>,
        data: crate::install_media::Image<'_>,
        paint: &mut dyn FnMut(crate::installer::Progress),
    ) -> Result<(), &'static str> {
        // Nunca redirecionar a operação para o primeiro disco em caso de falha.
        let drive = match index {
            0 => self.disk.as_mut(),
            1 => self.alternate.as_mut(),
            _ => None,
        };
        drive
            .filter(|s| Some(s.location) == port && s.target())
            .ok_or("Destino indisponivel")?
            .install(data, paint)
    }
    pub fn writable(&self) -> bool {
        (self.disk.is_some() && !self.large_disk()) || (self.writable_home() && !self.guest())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajustes_separam_gravacao_da_maquina_e_dados_pessoais() {
        let mut p = Personal::default();
        assert_eq!(p.settings_status(), "Nesta sessão");
        p.confirmed = Some(p.machine_data());
        assert_eq!(p.settings_status(), "Só leitura");
        assert!(!p.writable());
        assert!(p.confirm_settings().is_err());
        p.settings_error = true;
        assert_eq!(p.settings_status(), "Falha ao salvar");
        assert_eq!(p.status(), "Somente nesta sessão");
    }

    #[test]
    fn nome_local_edicao_utf8_e_limites() {
        let mut name = DisplayName::default();
        let mut pos = 0;
        for ch in "éça".chars() {
            assert!(name.edit(&mut pos, ch as u8));
        }
        assert_eq!(name.initial(), 'É');
        for key in [0x86, 8, b'l', 0x89, 0x8b, 0x8a, b'n'] {
            assert!(name.edit(&mut pos, key));
        }
        assert_eq!(name.text(), "lan");
        assert_eq!(pos, 3);
        for key in [0, 10, 27, b'/', 0xad] {
            assert!(!name.edit(&mut pos, key));
        }
        assert_eq!(name.text(), "lan");
        let mut full = DisplayName::default();
        let mut pos = 0;
        for _ in 0..24 {
            assert!(full.edit(&mut pos, 0xc7));
        }
        assert_eq!(pos, 48);
        assert!(!full.edit(&mut pos, b'x'));
        assert_eq!(DisplayName::parse(&full.0).unwrap().text(), full.text());
    }

    #[test]
    fn nome_no_diario_migra_e_rejeita_corrupcao_sem_alterar_perfil() {
        let mut user = Personal::default();
        user.looks[2].theme = 3;
        let mut legacy = user.machine_data()[..LEGACY_PREFS].to_vec();
        legacy[..8].copy_from_slice(b"S7PREF01");
        let mut restored = Personal::default();
        assert!(restored.restore_machine(&legacy));
        assert_eq!(restored.looks, user.looks);
        assert_eq!(restored.name.text(), "");
        let mut pos = 0;
        for ch in "Ângela D'Ávila".chars() {
            assert!(restored.name.edit(&mut pos, ch as u8));
        }
        let mut v2 = restored.machine_data()[..NAME_END].to_vec();
        v2[..8].copy_from_slice(b"S7PREF02");
        assert!(user.restore_machine(&v2));
        assert!(user.pin.is_none());
        restored.pin = crate::auth::Verifier::read(&[33; crate::auth::SIZE]);
        let data = restored.machine_data();
        assert_eq!(&data[..8], b"S7PREF03");
        assert!(user.restore_machine(&data));
        assert_eq!(user.first_name(), "Ângela");
        assert_eq!(user.profile_name(), "Ângela D'Ávila");
        assert_eq!(user.profile_initial(), 'Â');
        assert!(!user.restore_machine(&data[..40]));
        for (idx, bad) in [(7, b'1'), (40, 0xff), (41, 0), (44, 10), (87, 9)] {
            let mut changed = data;
            changed[8] ^= 1;
            changed[idx] = bad;
            assert!(!user.restore_machine(&changed));
            assert_eq!(user.machine_data(), data);
        }
        let mut bad = data;
        bad[40..].fill(b'A');
        assert!(!user.restore_machine(&bad));
        assert_eq!(user.machine_data(), data);
    }

    #[test]
    fn somente_leitura_nao_dispensa_cadastro_em_instalacao_marcada() {
        let mut p = Personal::default();
        let mut data = p.machine_data();
        p.read_only_session(Ok(None), &data);
        assert!(p.blocked);
        for (n, version) in [
            (0, b'1'),
            (LEGACY_PREFS, b'1'),
            (NAME_END, b'2'),
            (PREFS_SIZE, b'3'),
        ] {
            data[7] = version;
            let mut user = Personal::default();
            user.read_only_session(Ok(Some(n)), &data);
            assert!(user.blocked);
            assert!(user.confirmed.is_none());
        }
    }

    #[test]
    fn perfil_legado_exige_pin_e_preserva_nota_e_sites() {
        let mut p = Personal::default();
        let mut buf = [0; PROFILE_SIZE];
        let mut pos = 0;
        p.name.edit(&mut pos, b'G');
        assert!(p.account_data(&mut buf).is_none());
        p.pin = crate::auth::Verifier::read(&[33; crate::auth::SIZE]);
        p.add_site("https://example.org/").unwrap();
        for _ in 0..p.account_limit() {
            assert!(p.note.push(b'a'));
        }
        assert_eq!(p.account_data(&mut buf), Some(PROFILE_SIZE));
        let q = Personal::decode(&buf).unwrap();
        assert_eq!(p.machine_data(), q.machine_data());
        assert_eq!(p.sites(), q.sites());
        assert_eq!(p.note.string(), q.note.string());
        assert!(p.note.push(b'b'));
        assert_eq!(p.account_data(&mut buf), None);
        for i in 0..=PREFS_SIZE {
            assert!(Personal::decode(&buf[..i]).is_none() || i == 0);
        }
        buf[PREFS_SIZE] = 255;
        assert!(Personal::decode(&buf).is_none());
    }

    #[test]
    fn maquina_nao_inclui_nota_ou_enderecos() {
        let mut p = Personal::default();
        p.looks[4].theme = 3;
        p.name.edit(&mut 0, b'G');
        p.pin = crate::auth::Verifier::read(&[77; crate::auth::SIZE]);
        let expected = p.machine_data();
        p.push_note(b'A');
        p.add_site("https://exemplo.com").unwrap();
        assert_eq!(expected, p.machine_data());
        let mut other = Personal::default();
        assert!(other.restore_machine(&expected));
        assert_eq!(other.looks, p.looks);
        assert_eq!(other.note.string(), "");
        assert_eq!(other.sites().len(), 0);
        for idx in [0, 8, 9, 15, 37, 39] {
            let mut bad = expected;
            bad[idx] = 254;
            assert!(!other.restore_machine(&bad));
            assert_eq!(other.machine_data(), expected);
        }
    }

    #[test]
    fn abnt2_de_fabrica_respeita_preferencias_anteriores() {
        assert!(Personal::default().br);
        assert!(Personal::decode(&[]).unwrap().br);
        let mut buf = [0; 1024];
        for br in [false, true] {
            let mut p = Personal {
                br,
                ..Personal::default()
            };
            for signature in [HEADER, STYLE, AUDIO] {
                if signature == STYLE {
                    p.looks[0].accent = 1;
                } else if signature == AUDIO {
                    p.volume = Some(25);
                }
                let n = p.encode(&mut buf).unwrap();
                assert_eq!(&buf[..8], signature);
                assert_eq!(buf[8], if br { 4 } else { 0 });
                assert_eq!(Personal::decode(&buf[..n]).unwrap().br, br);
            }
        }
    }

    #[test]
    fn perfis_anteriores_preservam_os_bytes_e_usam_volume_padrao() {
        let simple = b"GNS-UI01\x05(nota)";
        let styled = b"GNS-UI02\x05\
            \x00\x01\x02\x3c\x01\x64\
            \x00\x00\x00\x3c\x00\x64\
            \x00\x00\x00\x3c\x00\x64\
            \x00\x00\x00\x3c\x00\x64\
            \x00\x00\x00\x3c\x00\x64(nota)";
        assert_eq!(Personal::decode(&[]).unwrap().effective_volume(), 40);
        for original in [simple.as_slice(), styled.as_slice()] {
            let mut p = Personal::decode(original).unwrap();
            assert_eq!(p.volume, None);
            assert_eq!(p.effective_volume(), 40);
            assert_eq!(p.note.string(), "(nota)");
            let mut buf = [0; 1024];
            let size = p.encode(&mut buf).unwrap();
            assert_eq!(&buf[..size], original);

            // Escolher 40 explicitamente também deve persistir a preferência.
            p.volume = Some(40);
            let size = p.encode(&mut buf).unwrap();
            assert_eq!(&buf[..9], b"GNS-UI03\x05");
            assert_eq!(&buf[39..size], b"\x28(nota)");
            let q = Personal::decode(&buf[..size]).unwrap();
            assert_eq!(q.volume, Some(40));
            assert_eq!(q.looks, p.looks);
            assert_eq!(q.note.string(), "(nota)");
        }
    }

    #[test]
    fn volume_preserva_cinco_estilos_e_nota_de_960_bytes() {
        let mut p = Personal::default();
        for (i, look) in p.looks.iter_mut().enumerate() {
            look.accent = i as u8;
        }
        for _ in 0..480 {
            assert!(p.note.push(0xe3));
        }
        let mut buf = [0; 1024];
        for volume in 0..=100 {
            p.volume = Some(volume);
            assert_eq!(p.encode(&mut buf), Some(1000));
            assert_eq!(buf[39], volume);
            let q = Personal::decode(&buf[..1000]).unwrap();
            assert_eq!(q.volume, Some(volume));
            assert_eq!(q.effective_volume(), volume);
            assert_eq!(q.looks, p.looks);
            assert_eq!(q.note.string(), p.note.string());
        }
        buf[1000] = b'a';
        assert!(Personal::decode(&buf[..1001]).is_none());
    }

    #[test]
    fn recusa_volume_invalido_e_perfil_de_audio_truncado() {
        let mut p = Personal {
            volume: Some(0),
            ..Personal::default()
        };
        let mut buf = [0; 1024];
        assert_eq!(p.encode(&mut buf), Some(40));
        for n in 1..40 {
            assert!(Personal::decode(&buf[..n]).is_none());
        }
        assert_eq!(Personal::decode(&buf[..40]).unwrap().effective_volume(), 0);
        for i in 8..39 {
            let mut broken = buf;
            broken[i] = 255;
            assert!(Personal::decode(&broken[..40]).is_none());
        }
        for volume in 101..=255 {
            buf[39] = volume;
            assert!(Personal::decode(&buf[..40]).is_none());
            p.volume = Some(volume);
            assert!(p.encode(&mut buf).is_none());
        }
    }

    #[test]
    fn estilo_por_espaco_preserva_nota_e_recusa_corrupcao() {
        let mut p = Personal::default();
        p.looks[2] = Look {
            theme: 3,
            paper: 1,
            accent: 4,
            glass: 81,
            raised: true,
            brightness: 70,
        };
        for _ in 0..960 {
            assert!(p.note.push(b'z'));
        }
        let mut buf = [0; 1024];
        let n = p.encode(&mut buf).unwrap();
        assert_eq!(n, 999);
        let q = Personal::decode(&buf[..n]).unwrap();
        assert_eq!(q.note.string(), p.note.string());
        assert_eq!(q.looks, p.looks);
        for i in 1..39 {
            assert!(Personal::decode(&buf[..i]).is_none());
        }
        for i in 9..39 {
            let mut broken = buf;
            broken[i] = 255;
            assert!(Personal::decode(&broken[..n]).is_none());
        }
    }
    #[test]
    fn valida_todo_o_perfil() {
        for data in [
            b"lixo".as_slice(),
            b"GNS-UI01",
            b"GNS-UI01\x10",
            b"GNS-UI01\x01a\0",
            b"GNS-UI01\x02\x1b",
            b"GNS-UI01\x00\xff",
        ] {
            assert!(Personal::decode(data).is_none())
        }
        let mut p = Personal {
            light: true,
            contrast: true,
            ..Personal::default()
        };
        for _ in 0..960 {
            assert!(p.note.push(b'a'));
        }
        assert!(!p.note.push(10));
        assert!(p.note.push(8));
        assert!(p.note.push(13));
        let mut buf = [0; 1024];
        let n = p.encode(&mut buf).unwrap();
        let d = Personal::decode(&buf[..n]).unwrap();
        assert!(d.light && d.contrast);
        assert_eq!(d.note.string(), p.note.string());
        buf[n] = b'!';
        assert!(Personal::decode(&buf[..=n]).is_none());
    }

    #[test]
    fn sites_aceitam_somente_enderecos_de_navegacao_sem_dados_de_consulta() {
        for url in [
            "https://a.test/",
            "http://127.0.0.1:8080/guia",
            "https://[::1]/atalhos",
            "HTTPS://exemplo.org/a%C3%A7%C3%A3o",
        ] {
            assert!(Personal::valid_site(url), "{url}");
        }
        let mut p = Personal::default();
        for url in [
            "",
            "arquivo:///a.html",
            "orbit://inicio",
            "example.org",
            "https://",
            "https://usuario@a.test/",
            "http://a.test/a@b",
            "https://a.test/?chave=123",
            "https://a.test/#senha",
            "https://a.test/a\\b",
            "https://a.test/um dois",
            "https://a.test/a\nb",
            "https://a.test/%0d",
            "https://a.test:65536/",
        ] {
            assert!(!Personal::valid_site(url), "{url}");
            assert!(p.toggle_site(url).is_err());
        }
        assert!(p.sites().is_empty() && !p.dirty);
    }

    #[test]
    fn ui04_conserva_a_nota_os_estilos_o_volume_e_a_ordem_dos_sites() {
        let urls = [
            "https://a.test/",
            "https://b.test/ajuda",
            "http://127.0.0.1:8080/",
            "https://d.test/guia",
        ];
        for volume in [None, Some(0), Some(40), Some(100)] {
            let mut p = Personal {
                light: true,
                hide_clock: true,
                volume,
                ..Personal::default()
            };
            p.looks[3].paper = 2;
            for c in "ação\n".chars() {
                assert!(p.push_note(c as u8));
            }
            for url in urls {
                p.toggle_site(url).unwrap();
            }
            assert!(!p.writable());
            assert!(p.toggle_site("https://extra.test/").is_err());
            assert_eq!(p.sites(), urls.as_slice());
            let mut buf = [0; PROFILE_SIZE];
            let n = p.encode(&mut buf).unwrap();
            assert_eq!(&buf[..9], b"GNS-UI04\x0d");
            assert_eq!(
                &buf[39..42],
                &[volume.unwrap_or(255), 4, urls[0].len() as u8]
            );
            assert!(buf[..n].ends_with("ação\n".as_bytes()));
            let mut q = Personal::decode(&buf[..n]).unwrap();
            assert_eq!(q.sites(), p.sites());
            assert_eq!(q.note.string(), "ação\n");
            assert_eq!(q.looks, p.looks);
            assert_eq!(q.volume, volume);
            assert!(q.light && q.hide_clock && q.br && !q.contrast);
            let mut copy = [0; PROFILE_SIZE];
            assert_eq!(q.encode(&mut copy), Some(n));
            assert_eq!(buf, copy);
            for url in urls {
                q.toggle_site(url).unwrap();
            }
            assert!(q.sites().is_empty());
            q.encode(&mut copy).unwrap();
            assert_eq!(&copy[..8], if volume.is_some() { AUDIO } else { STYLE });
        }
    }

    #[test]
    fn ui04_recusa_corruptela_truncamento_e_duplicatas() {
        let mut p = Personal::default();
        let first = "https://a.test/";
        p.toggle_site(first).unwrap();
        p.toggle_site("https://b.test/").unwrap();
        let mut buf = [0; PROFILE_SIZE];
        let n = p.encode(&mut buf).unwrap();
        for size in 1..n {
            assert!(Personal::decode(&buf[..size]).is_none(), "{size}");
        }
        for (offset, value) in [
            (8, 16),
            (10, 7),
            (39, 101),
            (39, 254),
            (40, 0),
            (40, 5),
            (41, 0),
            (41, 129),
            (42, 255),
            (50, b'@'),
        ] {
            let mut broken = buf;
            broken[offset] = value;
            assert!(Personal::decode(&broken[..n]).is_none(), "{offset} {value}");
        }
        buf[n - first.len()..n].copy_from_slice(first.as_bytes());
        assert!(Personal::decode(&buf[..n]).is_none());
        assert!(Personal::decode(&[0; PROFILE_SIZE + 1]).is_none());
    }

    #[test]
    fn limite_de_edicao_reserva_os_bytes_dos_sites_sem_cortar_a_nota() {
        let prefix = "https://exemplo.test/";
        let url = format!("{prefix}{}", "x".repeat(128 - prefix.len()));
        assert!(!Personal::valid_site(&format!("{url}x")));
        let mut p = Personal::default();
        p.toggle_site(&url).unwrap();
        // 1.024 - 41 - (1 + 128) deixa 854 bytes para a nota.
        for _ in 0..853 {
            assert!(p.push_note(b'a'));
        }
        assert!(!p.push_note(0xe7));
        assert!(p.push_note(b'b'));
        assert!(!p.push_note(b'c'));
        assert!(p.push_note(8) && p.push_note(8) && p.push_note(0xe7));
        let mut buf = [0; PROFILE_SIZE];
        assert_eq!(p.encode(&mut buf), Some(PROFILE_SIZE));
        assert_eq!(buf[41], 128);
        let mut q = Personal::decode(&buf).unwrap();
        assert!(!q.dirty);
        assert!(q.toggle_site("https://b.test/").is_err());
        assert_eq!(q.note.string(), p.note.string());
        assert_eq!(q.sites(), p.sites());
        assert!(!q.dirty);
        q.toggle_site(&url).unwrap();
        for _ in 854..960 {
            assert!(q.push_note(b'x'));
        }
        assert!(!q.push_note(b'y'));
        assert_eq!(q.encode(&mut buf), Some(969));
        assert_eq!(&buf[..8], HEADER);
    }

    #[test]
    fn falha_ao_gravar_desfaz_instalacao_e_remocao_sem_perder_edicoes() {
        let mut p = Personal::default();
        let one = "https://a.test/";
        let two = "https://b.test/";
        let three = "https://c.test/";
        p.toggle_site(one).unwrap();
        p.toggle_site(two).unwrap();
        p.dirty = false;
        let result = p.change_site(three, |q| {
            assert!(q.dirty && q.sites().len() == 3);
            Err("Falha de escrita")
        });
        assert_eq!(result, Err("Falha de escrita"));
        assert_eq!(p.sites(), &[one, two]);
        assert!(!p.dirty);
        assert!(p.push_note(0xe1));
        let result = p.change_site(one, |q| {
            assert_eq!(q.sites(), &[two]);
            Err("Falha de confirmação")
        });
        assert_eq!(result, Err("Falha de confirmação"));
        assert_eq!(p.sites(), &[one, two]);
        assert_eq!(p.note.string(), "á");
        assert!(p.dirty);
    }

    #[test]
    fn estilos_padrao_explicitos_mantem_a_assinatura_ui02() {
        let mut buf = [0; PROFILE_SIZE];
        buf[..9].copy_from_slice(b"GNS-UI02\x04");
        for block in buf[9..39].as_chunks_mut::<6>().0 {
            block.copy_from_slice(&Look::default().bytes());
        }
        let p = Personal::decode(&buf[..39]).unwrap();
        let mut copy = [0; PROFILE_SIZE];
        assert_eq!(p.encode(&mut copy), Some(39));
        assert_eq!(buf, copy);
    }
}
