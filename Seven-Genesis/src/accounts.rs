//! Contas locais da instalação GPT. O perfil do proprietário continua
//! ancorado no diário inicial. As demais identidades vivem em Seven Dados.
#![forbid(unsafe_code)]
use super::*;
use crate::{auth::Verifier, fs::RamFs};
use alloc::vec;
type Result<T> = core::result::Result<T, &'static str>;
const BAD: &str = "Cadastro de usuários inválido";
const DENIED: &str = "Acesso não permitido";
const LIMIT: usize = 6;
const OWNER: u8 = 0;
const ADMIN: u8 = 1;
const STANDARD: u8 = 2;
const GUEST: u8 = 3;
const ARCHIVE: u8 = 4;
#[derive(Clone)]
struct Account {
    role: u8,
    disabled: bool,
    profile: Vec<u8>,
    home: Vec<u8>,
}
impl Account {
    fn user(&self) -> Option<Personal> {
        Personal::read_account(&self.profile)
    }
    fn name(&self) -> &str {
        core::str::from_utf8(&self.profile[LEGACY_PREFS..NAME_END])
            .unwrap_or("")
            .trim_end_matches('\0')
    }
    fn role_name(&self) -> &'static str {
        if self.role == ARCHIVE {
            return "Arquivada";
        }
        if self.disabled {
            return "Desativada";
        }
        match self.role {
            OWNER => "Proprietário",
            ADMIN => "Administrador",
            GUEST => "Convidado",
            _ => "Padrão",
        }
    }
}
#[derive(Default)]
pub(super) struct Registry {
    rows: Vec<Account>,
    current: usize,
    generation: u64,
    available: bool,
    readonly: bool,
}
fn take<'a>(data: &mut &'a [u8], size: usize) -> Result<&'a [u8]> {
    let (part, rest) = data.split_at_checked(size).ok_or(BAD)?;
    *data = rest;
    Ok(part)
}
fn identity(name: &str) -> String {
    name.trim().to_lowercase()
}
impl Registry {
    fn decode(mut data: &[u8], owner: &[u8; PREFS_SIZE]) -> Result<Vec<Account>> {
        if take(&mut data, 4)? != b"SGU1" {
            return Err(BAD);
        }
        let n = take(&mut data, 1)?[0] as usize;
        if !(1..=LIMIT).contains(&n) {
            return Err(BAD);
        }
        let mut rows: Vec<Account> = Vec::new();
        for i in 0..n {
            let h = take(&mut data, 6)?;
            if h[0] > ARCHIVE
                || h[0] == ARCHIVE && h[1] != 1
                || (i == 0) != (h[0] == OWNER)
                || h[1] > 1
                || i == 0 && h[1] != 0
            {
                return Err(BAD);
            }
            let mut profile = if i == 0 { owner.to_vec() } else { Vec::new() };
            profile.extend_from_slice(take(&mut data, u16::from_le_bytes([h[2], h[3]]) as usize)?);
            let home = take(&mut data, u16::from_le_bytes([h[4], h[5]]) as usize)?.to_vec();
            if profile.len() > PROFILE_SIZE
                || !home.is_empty() && (h[0] == GUEST || RamFs::from_snapshot(&home).is_none())
            {
                return Err(BAD);
            }
            let row = Account {
                role: h[0],
                disabled: h[1] == 1,
                profile,
                home,
            };
            if row.user().is_none()
                || rows
                    .iter()
                    .any(|x| identity(x.name()) == identity(row.name()))
            {
                return Err(BAD);
            }
            rows.push(row);
        }
        if !data.is_empty() {
            return Err(BAD);
        }
        Ok(rows)
    }
    fn encode(rows: &[Account]) -> Vec<u8> {
        let mut data = Vec::from(*b"SGU1");
        data.push(rows.len() as u8);
        for r in rows {
            let profile = if r.role == OWNER {
                &r.profile[PREFS_SIZE..]
            } else {
                &r.profile
            };
            data.extend_from_slice(&[r.role, r.disabled as u8]);
            data.extend_from_slice(&(profile.len() as u16).to_le_bytes());
            data.extend_from_slice(&(r.home.len() as u16).to_le_bytes());
            data.extend_from_slice(profile);
            data.extend_from_slice(&r.home);
        }
        data
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Change {
    Role,
    Guest,
    Disable,
    Archive,
    Delete,
}
impl Personal {
    fn serialized(&self) -> Result<Vec<u8>> {
        let mut buf = [0; PROFILE_SIZE];
        let n = self.account_data(&mut buf).ok_or(BAD)?;
        Ok(buf[..n].to_vec())
    }
    pub(super) fn bind_accounts(&mut self, dev: &crate::machine::Device) -> Result<()> {
        let Some(state) = dev.homes()? else {
            return Ok(());
        };
        self.people.available = true;
        self.people.generation = state.generation;
        self.people.readonly = state.degraded;
        if state.generation > 0 {
            if self.pin.is_none() {
                return Err(BAD);
            }
            self.people.rows = Registry::decode(&state.data, &self.machine_data())?;
            self.activate(0)?;
        } else if self.pin.is_some() {
            self.attach_owner()?;
        }
        Ok(())
    }
    pub(super) fn attach_owner(&mut self) -> Result<()> {
        if self.people.available && self.people.rows.is_empty() {
            self.people.rows = vec![Account {
                role: OWNER,
                disabled: false,
                profile: self.serialized()?,
                home: Vec::new(),
            }];
        }
        Ok(())
    }
    pub fn has_homes(&self) -> bool {
        !self.people.rows.is_empty()
    }
    pub fn users(&self) -> usize {
        self.people.rows.len()
    }
    pub fn current_user(&self) -> usize {
        self.people.current
    }
    pub fn account(&self, i: usize) -> (&str, &'static str) {
        self.people
            .rows
            .get(i)
            .map_or(("", ""), |r| (r.name(), r.role_name()))
    }
    pub fn archived(&self, i: usize) -> bool {
        self.people.rows.get(i).is_some_and(|r| r.role == ARCHIVE)
    }
    pub fn can_switch(&self) -> bool {
        !self.people.readonly
            && self
                .people
                .rows
                .iter()
                .enumerate()
                .any(|(i, r)| i != self.people.current && !r.disabled)
    }
    pub fn guest(&self) -> bool {
        self.people
            .rows
            .get(self.people.current)
            .is_some_and(|r| r.role == GUEST)
    }
    pub fn admin(&self) -> bool {
        self.people
            .rows
            .get(self.people.current)
            .is_some_and(|r| r.role <= ADMIN && !r.disabled)
    }
    pub fn writable_home(&self) -> bool {
        self.machine.is_some() && self.has_homes() && !self.people.readonly
    }
    pub fn home(&self) -> Option<RamFs> {
        RamFs::from_snapshot(&self.people.rows.get(self.people.current)?.home)
    }
    pub(super) fn activate(&mut self, i: usize) -> Result<()> {
        let row = self
            .people
            .rows
            .get(i)
            .filter(|r| !r.disabled)
            .ok_or(DENIED)?;
        let saved = row.user().ok_or(BAD)?;
        if !self.restore_machine(&saved.machine_data()) {
            return Err(BAD);
        }
        self.note = saved.note;
        self.sites = saved.sites;
        self.people.current = i;
        self.confirmed = Some(self.machine_data());
        self.dirty = false;
        self.error = false;
        self.settings_error = false;
        Ok(())
    }
    pub fn next_user(&mut self) -> bool {
        if !self.can_switch() {
            return false;
        }
        let count = self.users();
        for n in 1..count {
            let i = (self.people.current + n) % count;
            if !self.people.rows[i].disabled {
                return self.activate(i).is_ok();
            }
        }
        false
    }
    fn persist(&mut self, rows: Vec<Account>) -> Result<()> {
        if !self.writable_home() {
            return Err("Dados somente para leitura");
        }
        let data = Registry::encode(&rows);
        Registry::decode(
            &data,
            rows[0].profile[..PREFS_SIZE].try_into().map_err(|_| BAD)?,
        )?;
        let device = self.machine.as_ref().ok_or(DENIED)?;
        let generation = device.save_homes(self.people.generation, &data)?;
        self.people.rows = rows;
        self.people.generation = generation;
        crate::log!("PESSOAS confirmado geracao={generation}");
        Ok(())
    }
    pub fn save_tree(&mut self, tree: Vec<u8>) -> Result<()> {
        if self.guest() || !self.has_homes() {
            return Ok(());
        }
        let mut rows = self.people.rows.clone();
        rows[self.people.current].home = tree;
        self.persist(rows)
    }
    pub(super) fn save_local(&mut self) -> Result<()> {
        let i = self.people.current;
        let profile = self.serialized()?;
        self.check_name(self.name, Some(i))?;
        if i == 0 {
            let prefs = self.machine_data();
            if self.confirmed != Some(prefs) {
                self.machine
                    .as_ref()
                    .ok_or(DENIED)?
                    .write_preferences(&prefs)?;
                self.confirmed = Some(prefs);
                self.people.rows[0].profile[..PREFS_SIZE].copy_from_slice(&prefs);
            }
        }
        if profile != self.people.rows[i].profile {
            if self.guest() {
                // O convidado conserva apenas o nome e o PIN da conta.
                return Err("Sessão de convidado");
            }
            let mut rows = self.people.rows.clone();
            rows[i].profile = profile;
            self.persist(rows)?;
        }
        self.confirmed = Some(self.machine_data());
        self.dirty = false;
        Ok(())
    }
    fn check_name(&self, name: DisplayName, except: Option<usize>) -> Result<()> {
        if !name.complete() {
            return Err("Informe um nome válido");
        }
        if self
            .people
            .rows
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != except && identity(r.name()) == identity(name.text()))
        {
            return Err("Nome já utilizado");
        }
        Ok(())
    }
    pub fn add_user(&mut self, name: DisplayName, pin: Verifier) -> Result<usize> {
        if !self.admin() {
            return Err(DENIED);
        }
        if self.users() >= LIMIT {
            return Err("Limite de seis contas");
        }
        let name = name.trimmed();
        self.check_name(name, None)?;
        let user = Self {
            name,
            pin: Some(pin),
            ..Default::default()
        };
        let mut rows = self.people.rows.clone();
        rows.push(Account {
            role: STANDARD,
            disabled: false,
            profile: user.serialized()?,
            home: Vec::new(),
        });
        self.persist(rows)?;
        Ok(self.users() - 1)
    }
    pub fn change_user(&mut self, i: usize, change: Change) -> Result<()> {
        if !self.admin() || i == 0 || i == self.people.current {
            return Err(DENIED);
        }
        let mut rows = self.people.rows.clone();
        let row = rows.get_mut(i).ok_or(BAD)?;
        if row.role == ARCHIVE && !matches!(change, Change::Delete)
            || row.disabled && matches!(change, Change::Role | Change::Guest)
        {
            return Err(DENIED);
        }
        match change {
            Change::Archive => {
                row.role = ARCHIVE;
                row.disabled = true;
            }
            Change::Role => row.role = if row.role == ADMIN { STANDARD } else { ADMIN },
            Change::Guest => {
                if !row.home.is_empty() || row.profile.len() != PREFS_SIZE + 1 {
                    return Err("A conta já possui dados");
                }
                row.role = if row.role == GUEST { STANDARD } else { GUEST };
            }
            Change::Disable => row.disabled = !row.disabled,
            Change::Delete => {
                rows.remove(i);
            }
        }
        self.persist(rows)?;
        if matches!(change, Change::Delete) && self.people.current > i {
            self.people.current -= 1;
        }
        Ok(())
    }
    pub fn replace_pin(&mut self, i: usize, pin: Verifier) -> Result<()> {
        if !self.writable_home()
            || self.guest()
            || (i != self.people.current && (!self.admin() || i == 0))
        {
            return Err(DENIED);
        }
        let mut rows = self.people.rows.clone();
        let row = rows.get_mut(i).ok_or(BAD)?;
        // Uma pasta arquivada só volta com PIN novo e acesso padrão.
        if row.role == ARCHIVE {
            row.role = STANDARD;
            row.disabled = false;
        }
        row.profile[NAME_END..PREFS_SIZE].copy_from_slice(pin.bytes());
        if i == 0 {
            let prefs = row.profile[..PREFS_SIZE].try_into().map_err(|_| BAD)?;
            self.machine
                .as_ref()
                .ok_or(DENIED)?
                .write_preferences(&prefs)?;
            self.people.rows = rows;
            self.confirmed = Some(prefs);
        } else {
            self.persist(rows)?;
        }
        if i == self.people.current {
            self.pin = Some(pin)
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn account(name: &str) -> Account {
        let mut user = Personal::default();
        let mut pos = 0;
        for key in name.bytes() {
            user.name.edit(&mut pos, key);
        }
        user.pin = Verifier::read(&[5; 48]);
        Account {
            role: STANDARD,
            disabled: false,
            profile: user.serialized().unwrap(),
            home: Vec::new(),
        }
    }
    #[test]
    fn recusa_perfis_duplicados_e_truncados() {
        let mut owner = account("Ana");
        owner.role = OWNER;
        let prefs = owner.profile[..PREFS_SIZE].try_into().unwrap();
        let mut rows = vec![owner, account("Beto")];
        let bytes = Registry::encode(&rows);
        assert_eq!(Registry::decode(&bytes, &prefs).unwrap().len(), 2);
        for end in 0..bytes.len() {
            assert!(Registry::decode(&bytes[..end], &prefs).is_err());
        }
        rows.push(account("ANA"));
        assert!(Registry::decode(&Registry::encode(&rows), &prefs).is_err());
    }
    #[test]
    fn acesso_e_selecao() {
        let mut u = Personal::default();
        let mut owner = account("Ana");
        owner.role = OWNER;
        u.people.rows = vec![owner, account("Beto"), account("Cris")];
        u.people.rows[2].disabled = true;
        assert!(u.admin());
        assert!(u.next_user());
        assert!(!u.admin());
        assert!(u.change_user(0, Change::Delete).is_err());
        assert!(u.change_user(2, Change::Role).is_err());
        assert!(u.replace_pin(0, Verifier::read(&[1; 48]).unwrap()).is_err());
        assert!(u.next_user());
        assert_eq!(u.profile_name(), "Ana");
    }
}
