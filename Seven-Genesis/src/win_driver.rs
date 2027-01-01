//! Perfil Windows Native de diagnóstico. Executa em CPL3 e nunca recebe
//! ponteiros do kernel, portas, BARs ou DMA. Nenhum .sys externo é aceito.
#![forbid(unsafe_code)]
use crate::{
    address::{Space, WIN_BASE},
    image::Api,
    services::Action,
};
type Check<T> = Result<T, &'static str>;
const INVALID: &str = "Parâmetro inválido no driver";
const MAX_BYTES: usize = 512;
const OBJECT_SIZE: u16 = 0x150;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Edu,
    Video,
}
impl Kind {
    pub fn binary(self) -> &'static [u8] {
        match self {
            Self::Edu => include_bytes!("../drivers/windows/SevenEdu.sys"),
            Self::Video => include_bytes!("../drivers/windows/SevenVideo.sys"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Edu => "SevenEdu",
            Self::Video => "SevenVideo",
        }
    }
    fn pci(self) -> u32 {
        match self {
            Self::Edu => 0x11e81234,
            Self::Video => 0x10501af4,
        }
    }
}
pub fn resolve(nt: bool, name: &[u8]) -> Check<Api> {
    match (nt, name) {
        (true, b"KeGetCurrentIrql") => Ok(Api::Irql),
        (true, b"RtlInitUnicodeString") => Ok(Api::InitUnicode),
        (true, b"RtlEqualUnicodeString") => Ok(Api::EqualUnicode),
        (false, b"HalGetBusDataByOffset") => Ok(Api::BusInfo),
        _ => Err("Função Native indisponível"),
    }
}
fn descriptor(dst: &mut [u8], len: u16, addr: u64) {
    dst[..2].copy_from_slice(&len.to_le_bytes());
    dst[2..4].copy_from_slice(&(len + if addr == 0 { 0 } else { 2 }).to_le_bytes());
    dst[8..16].copy_from_slice(&addr.to_le_bytes());
}

fn unicode(mem: &Space, ptr: u64) -> Check<&[u8]> {
    let s = mem.read(ptr, 16)?;
    let len = u16::from_le_bytes([s[0], s[1]]);
    let cap = u16::from_le_bytes([s[2], s[3]]);
    if len > cap || len as usize > MAX_BYTES || !len.is_multiple_of(2) || !cap.is_multiple_of(2) {
        return Err(INVALID);
    }
    if len == 0 {
        return Ok(&[]);
    }
    let addr = u64::from_le_bytes(s[8..16].try_into().map_err(|_| INVALID)?);
    if !addr.is_multiple_of(2) {
        return Err(INVALID);
    }
    mem.read(addr, len as usize)
}

fn init_string(mem: &mut Space, dst: u64, addr: u64) -> Check<()> {
    let mut len = 0;
    if addr != 0 {
        if !addr.is_multiple_of(2) {
            return Err(INVALID);
        }
        while mem.read(addr.checked_add(len).ok_or(INVALID)?, 2)? != [0, 0] {
            len += 2;
            if len > MAX_BYTES as u64 {
                return Err(INVALID);
            }
        }
    }
    let mut ns = [0; 16];
    descriptor(&mut ns, len as u16, addr);
    mem.store(dst, &ns)
}

pub struct Session {
    kind: Kind,
    matched: Option<u8>,
    class: bool,
}
impl Session {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            matched: None,
            class: false,
        }
    }
    pub fn setup(
        &self,
        mem: &mut Space,
        sp: u64,
        entry: u64,
        base: u64,
        size: u32,
    ) -> Check<(u64, u64)> {
        // Dados do próprio hóspede. A reserva é contígua, depois do endereço
        // de retorno e dos quatro espaços de argumento da ABI x64.
        let obj = sp.checked_add(40).ok_or(INVALID)?;
        let path = obj.checked_add(OBJECT_SIZE as u64).ok_or(INVALID)?;
        let buffer = path.checked_add(16).ok_or(INVALID)?;
        let mut blob = [0; 1024];
        let off = OBJECT_SIZE as usize;
        blob[0..2].copy_from_slice(&4u16.to_le_bytes());
        blob[2..4].copy_from_slice(&OBJECT_SIZE.to_le_bytes());
        blob[0x18..0x20].copy_from_slice(&base.to_le_bytes());
        blob[0x20..0x24].copy_from_slice(&size.to_le_bytes());
        blob[0x58..0x60].copy_from_slice(&entry.to_le_bytes());
        let full = alloc::format!(
            r"\Registry\Machine\System\CurrentControlSet\Services\{}",
            self.kind.name()
        );
        let name = alloc::format!(r"\Driver\{}", self.kind.name());
        let mut cursor = off + 16;
        for (dst, text) in [(off, full), (0x38, name)] {
            let start = cursor;
            for ch in text.encode_utf16() {
                blob[cursor..cursor + 2].copy_from_slice(&ch.to_le_bytes());
                cursor += 2;
            }
            descriptor(
                &mut blob[dst..],
                (cursor - start) as u16,
                buffer + (start - off - 16) as u64,
            );
            cursor += 2;
        }
        mem.store(obj, &blob)?;
        Ok((obj, path))
    }
    pub fn call(
        &mut self,
        mem: &mut Space,
        id: u64,
        args: [u64; 5],
        read: impl FnOnce(u8, u32, u32) -> Option<u32>,
    ) -> Check<Action> {
        use Action::{Exit, Return};
        let [a, b, c, d, sp] = args;
        let api = id.checked_sub(WIN_BASE).ok_or(INVALID)?;
        match api {
            n if n == Api::Exit as u64 => {
                // Mesmo o sucesso precisa corresponder a uma leitura concluída.
                if a as u32 == 0
                    && (self.matched.is_none() || (self.kind == Kind::Video && !self.class))
                {
                    return Err("Driver não confirmou o dispositivo");
                }
                Ok(Exit(a as i32))
            }
            n if n == Api::Irql as u64 => Ok(Return(0)), // só DriverEntry em PASSIVE_LEVEL
            n if n == Api::InitUnicode as u64 => {
                init_string(mem, a, b)?;
                Ok(Return(0))
            }
            n if n == Api::EqualUnicode as u64 && c as u8 == 0 => {
                Ok(Return((unicode(mem, a)? == unicode(mem, b)?) as u64))
            }
            n if n == Api::BusInfo as u64 => {
                let stack = |off| -> Check<u32> {
                    Ok(u32::from_le_bytes(
                        mem.read(sp.checked_add(off).ok_or(INVALID)?, 4)?
                            .try_into()
                            .map_err(|_| INVALID)?,
                    ))
                };
                let (offset, len) = (stack(40)?, stack(48)?);
                let slot = c as u32;
                if a as u32 != 4
                    || b as u32 != 0
                    || slot >= 32
                    || len != 4
                    || !(offset == 0
                        || (offset == 8
                            && self.kind == Kind::Video
                            && self.matched == Some(slot as u8)))
                {
                    return Ok(Return(0));
                }
                let slot = slot as u8;
                if let Some(value) = read(slot, self.kind.pci(), offset) {
                    if offset == 0 && value != self.kind.pci() {
                        return Ok(Return(0));
                    }
                    mem.store(d, &value.to_le_bytes())?;
                    if offset == 0 {
                        self.matched = Some(slot);
                        self.class = false;
                    } else {
                        self.class = value >> 24 == 3;
                    }
                    #[cfg(not(test))]
                    crate::log!(
                        "NATIVE {} pci=00:{slot:02x}.0 offset={offset} valor={value:08x}",
                        self.kind.name()
                    );
                    Ok(Return(4))
                } else {
                    mem.store(d, &u16::MAX.to_le_bytes())?;
                    Ok(Return(2))
                }
            }
            _ => Err("Serviço Native indisponível"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        image::Abi,
        pe_loader::{included_driver, parse},
    };
    fn service(api: Api) -> u64 {
        WIN_BASE + api as u64
    }
    #[test]
    fn carregador_distingue_exe_de_native() {
        for k in [Kind::Edu, Kind::Video] {
            assert!(parse(k.binary()).is_err());
            let mut exe = k.binary().to_vec();
            let nt = u32::from_le_bytes(exe[60..64].try_into().unwrap()) as usize;
            exe[nt + 24 + 68..nt + 24 + 70].copy_from_slice(&3u16.to_le_bytes());
            assert!(parse(&exe).is_err());
            let plan = included_driver(k).unwrap();
            assert_eq!(plan.abi, Abi::WinDriver);
            assert_eq!(plan.patches.iter().flatten().count(), 4);
            let mut mem = Space::create().unwrap();
            let sp = mem.load(&plan).unwrap();
            assert_eq!(sp % 16, 8);
            let driver = Session::new(k);
            let (obj, path) = driver
                .setup(&mut mem, sp, plan.entry, 0x140000000, 0x3000)
                .unwrap();
            assert_eq!(mem.read(obj, 4).unwrap(), [4, 0, 80, 1]);
            assert_eq!(mem.read(obj + 0x58, 8).unwrap(), plan.entry.to_le_bytes());
            assert_eq!(
                unicode(&mem, path).unwrap(),
                alloc::format!(
                    r"\Registry\Machine\System\CurrentControlSet\Services\{}",
                    k.name()
                )
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
            );
            assert!(mem.store(plan.entry, &[0]).is_err());
            for &(addr, api) in plan.patches.iter().flatten() {
                let stub = u64::from_le_bytes(mem.read(addr, 8).unwrap().try_into().unwrap());
                assert_eq!(
                    mem.read(stub + 4, 4).unwrap(),
                    (service(api) as u32).to_le_bytes()
                );
                assert!(mem.store(stub, &[0]).is_err());
            }
            mem.clear();
            assert!(mem.read(path, 16).is_err());
        }
        assert!(resolve(true, b"HalGetBusDataByOffset").is_err());
        assert!(resolve(false, b"RtlInitUnicodeString").is_err());
        assert!(resolve(true, b"ExitProcess").is_err());
    }
    #[test]
    fn descritores_invalidos_e_fronteiras() {
        let mut mem = Space::create().unwrap();
        let sp = mem.load(&included_driver(Kind::Video).unwrap()).unwrap();
        let dst = sp - 1024;
        init_string(&mut mem, dst, 0).unwrap();
        assert!(unicode(&mem, dst).unwrap().is_empty());
        assert!(init_string(&mut mem, dst, u64::MAX - 1).is_err());
        mem.store(dst + 16, &[65; 514]).unwrap();
        assert!(init_string(&mut mem, dst, dst + 16).is_err());
        mem.store(dst + 16 + 512, &[0, 0]).unwrap();
        init_string(&mut mem, dst, dst + 16).unwrap();
        assert_eq!(unicode(&mem, dst).unwrap().len(), 512);
        for bad in [[1, 0, 2, 0], [4, 0, 2, 0], [2, 2, 2, 2]] {
            mem.store(dst, &bad).unwrap();
            assert!(unicode(&mem, dst).is_err());
        }
    }
    #[test]
    fn pci_filtra_faixas_e_recusa_sucesso_sem_prova() {
        let mut mem = Space::create().unwrap();
        let stack = mem.load(&included_driver(Kind::Video).unwrap()).unwrap() - 256;
        let out = stack + 80;
        let mut driver = Session::new(Kind::Video);
        let args = [4, 0, 1, out, stack];
        let no_read = |_, _, _| panic!("Acesso ao PCI não permitido");
        let id = service(Api::BusInfo);
        for api in [Api::Write, Api::Exit, Api::Pid, Api::MessageW] {
            assert!(driver
                .call(&mut mem, service(api), [0; 5], no_read)
                .is_err());
        }
        mem.store(stack + 48, &4u32.to_le_bytes()).unwrap();
        for invalid in [
            [3, 0, 1, out, stack],
            [4, 1, 1, out, stack],
            [4, 0, 32, out, stack],
        ] {
            assert_eq!(
                driver.call(&mut mem, id, invalid, no_read),
                Ok(Action::Return(0))
            );
        }
        for (off, len) in [(4u32, 4u32), (8, 4), (16, 4), (0, 8), (0, 0)] {
            mem.store(stack + 40, &off.to_le_bytes()).unwrap();
            mem.store(stack + 48, &len.to_le_bytes()).unwrap();
            assert_eq!(
                driver.call(&mut mem, id, args, no_read),
                Ok(Action::Return(0))
            );
        }
        mem.store(stack + 48, &4u32.to_le_bytes()).unwrap();
        assert_eq!(
            driver.call(&mut mem, id, args, |_, _, _| None),
            Ok(Action::Return(2))
        );
        assert_eq!(mem.read(out, 4).unwrap(), [255, 255, 0, 0]);
        assert_eq!(
            driver.call(&mut mem, id, args, |_, _, _| Some(Kind::Edu.pci())),
            Ok(Action::Return(0))
        );
        assert_eq!(
            driver.call(&mut mem, id, args, |slot, pci, off| {
                assert_eq!((slot, pci, off), (1, 0x10501af4, 0));
                Some(pci)
            }),
            Ok(Action::Return(4))
        );
        mem.store(stack + 40, &8u32.to_le_bytes()).unwrap();
        assert_eq!(
            driver.call(&mut mem, id, [4, 0, 2, out, stack], no_read),
            Ok(Action::Return(0))
        );
        for class in [2, 3] {
            driver
                .call(&mut mem, id, args, |_, _, _| Some(class << 24))
                .unwrap();
            assert_eq!(
                driver
                    .call(&mut mem, service(Api::Exit), [0; 5], no_read)
                    .is_ok(),
                class == 3
            );
        }
        assert!(driver
            .call(&mut mem, id, [4, 0, 1, out, u64::MAX], no_read)
            .is_err());
    }
}
