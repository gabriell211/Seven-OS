//! Subconjunto da ABI do Limine v8.7, revisão de base 3. Somente leitura após a entrada.
use crate::memory::Regions;
use core::ptr::{addr_of, read_volatile};

#[used]
#[link_section = ".requests.begin"]
static START: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];
#[used]
#[link_section = ".requests"]
static mut BASE: [u64; 3] = [0xf9562b2d5c95a6c8, 0x6a7b384944536bdc, 3];
#[used]
#[link_section = ".requests.end"]
static END: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

// Espaço para a composição do desktop e o carregamento transacional de preferências.
#[used]
#[link_section = ".requests"]
static mut STACK: [u64; 7] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x224ef0460a8e8926,
    0xe1cb0fc25f46ea3d,
    0,
    0,
    1048576,
];

macro_rules! request {
    ($name:ident, $a:literal,$b:literal) => {
        #[used]
        #[link_section = ".requests"]
        static mut $name: [u64; 6] = [0xc7b1dd30df4c8b88, 0x0a82e883a194f07b, $a, $b, 0, 0];
    };
}
request!(EXECUTABLE, 0xad97e90e83f1ed67, 0x31eb5d1c5ff23b69);
request!(MODULES, 0x3e7e279702be32af, 0xca1c4f3bd1280cee);
request!(MAP, 0x67cf3d9d378a806f, 0xe304acdfc50c3c62);
request!(HHDM, 0x48dcf1cb8ad2b852, 0x63984e959a98244b);
request!(FB, 0x9d5827dcd881dd75, 0xa3148604f6fab11b);
request!(FIRMWARE, 0x8c2f75d90bef28a8, 0x7045a4688eac00c3);

#[repr(C)]
struct Answer {
    _rev: u64,
    value: u64,
}
#[repr(C)]
struct List<T> {
    _rev: u64,
    count: usize,
    items: *const *const T,
}
#[repr(C)]
struct Entry {
    base: u64,
    len: u64,
    kind: u64,
}
#[repr(C)]
struct Video {
    ptr: *mut u32,
    width: usize,
    height: usize,
    pitch: usize,
    bpp: u16,
    model: u8,
    red: u8,
    r_shift: u8,
    green: u8,
    g_shift: u8,
    blue: u8,
    b_shift: u8,
}

pub struct Frame {
    pub ptr: *mut u32,
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}
pub struct Boot {
    pub region: Regions,
    pub offset: u64,
    pub firmware: &'static str,
    pub frame: Option<Frame>,
}

// Todos os ponteiros foram produzidos pelo carregador antes de _start.
// Nunca devolvemos páginas do carregador ao alocador desta etapa.
unsafe fn response<T>(request: *const [u64; 6]) -> Option<&'static T> {
    let ptr = read_volatile(request.cast::<u64>().add(5)) as *const T;
    ptr.as_ref()
}
unsafe fn framebuffer() -> Option<Frame> {
    let list = response::<List<Video>>(addr_of!(FB))?;
    if list.count == 0 || list.items.is_null() {
        return None;
    }
    let f = (*list.items).as_ref()?;
    if f.ptr.is_null()
        || !f.ptr.is_aligned()
        || f.model != 1
        || f.bpp != 32
        || [f.red, f.r_shift, f.green, f.g_shift, f.blue, f.b_shift] != [8, 16, 8, 8, 8, 0]
        || !(320..=4096).contains(&f.width)
        || !(200..=2160).contains(&f.height)
        || f.pitch < 4 * f.width
        || f.pitch > 65536
        || f.pitch % 4 != 0
    {
        return None;
    }
    Some(Frame {
        ptr: f.ptr,
        width: f.width,
        height: f.height,
        stride: f.pitch / 4,
    })
}

/// # Safety
/// Executar uma única vez sob o protocolo Limine, com os mapeamentos originais.
pub unsafe fn read() -> Option<Boot> {
    if read_volatile(addr_of!(BASE[2])) != 0 {
        return None;
    }
    let offset = response::<Answer>(addr_of!(HHDM))?.value;
    let list = response::<List<Entry>>(addr_of!(MAP))?;
    if list.items.is_null() || list.count > 65536 || offset == 0 {
        return None;
    }
    let region = Regions::from_map((0..list.count).map(|i| {
        let e = (*list.items.add(i)).as_ref()?;
        Some((e.base, e.len, e.kind == 0))
    }))?;
    let firmware = match response::<Answer>(addr_of!(FIRMWARE)).map(|r| r.value) {
        Some(0) => "BIOS",
        Some(2) => "UEFI",
        _ => "outro",
    };
    Some(Boot {
        region,
        offset,
        firmware,
        frame: framebuffer(),
    })
}

#[repr(C)]
struct Module {
    _revision: u64,
    address: *const u8,
    size: usize,
    path: *const core::ffi::c_char,
    _cmdline: *const core::ffi::c_char,
    media_type: u32,
    _unused: u32,
    _tftp_ip: u32,
    _tftp_port: u32,
    partition: u32,
    mbr: u32,
    disk_uuid: [u8; 16],
    esp_uuid: [u8; 16],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Installed {
    Legacy,
    Gpt([u8; 16], [u8; 16]),
}

impl Module {
    fn origin(&self, path: &[u8], modules: usize) -> Option<Installed> {
        if self.media_type != 0 || !path.eq_ignore_ascii_case(b"/Seven/Nucleo/Genesis.elf") {
            return None;
        }
        match (self.partition, modules) {
            (1, 3)
                if (self.mbr == 0 || self.mbr == u32::from_le_bytes(*b"GENS"))
                    && self.disk_uuid == [0; 16]
                    && self.esp_uuid == [0; 16] =>
            {
                Some(Installed::Legacy)
            }
            (2, 0) if self.disk_uuid != [0; 16] && self.esp_uuid != [0; 16] => {
                Some(Installed::Gpt(self.disk_uuid, self.esp_uuid))
            }
            _ => None,
        }
    }
}

/// O Limine fornece o caminho NUL-terminado na mídia de origem. Só o
/// núcleo da partição instalada pode iniciar uma sessão no modo normal.
/// A distinção de origem não substitui uma assinatura de inicialização.
pub unsafe fn installed_source() -> Option<Installed> {
    let answer = response::<Answer>(addr_of!(EXECUTABLE))?;
    let file = (answer.value as *const Module).as_ref()?;
    if file.path.is_null() {
        return None;
    }
    let modules = response::<List<Module>>(addr_of!(MODULES)).map_or(0, |l| l.count);
    let path = core::ffi::CStr::from_ptr(file.path).to_bytes();
    crate::log!(
        "ORIGEM tipo={} particao={} mbr={:08x} gpt={} esp={} modulos={}",
        file.media_type,
        file.partition,
        file.mbr,
        file.disk_uuid != [0; 16],
        file.esp_uuid != [0; 16],
        modules
    );
    file.origin(path, modules)
}

impl Module {
    unsafe fn bytes(&self, limit: usize) -> Option<&'static [u8]> {
        if self.address.is_null() || !(1..=limit).contains(&self.size) {
            return None;
        }
        Some(core::slice::from_raw_parts(self.address, self.size))
    }
}

/// # Safety
/// A tabela, os módulos e o ELF bruto pertencem ao carregador de confiança.
/// Nenhuma página deles é reutilizada. Os três primeiros módulos contêm
/// aplicativos. Só o quarto e último pode transportar a mídia de instalação.
pub unsafe fn read_modules(
    mut visit: impl FnMut(&'static [u8]),
) -> Option<crate::install_media::Image<'static>> {
    let list = response::<List<Module>>(addr_of!(MODULES))?;
    if list.items.is_null() || list.count > 8 {
        return None;
    }
    for i in 0..list.count.min(3) {
        let Some(bytes) = (*list.items.add(i)).as_ref()?.bytes(3 * 1024 * 1024) else {
            crate::log!("APP {i} REJEITADO tamanho");
            continue;
        };
        if bytes.len() > 131072 && !bytes.starts_with(b"\x7fELF") {
            crate::log!("APP {i} REJEITADO tamanho");
            continue;
        }
        visit(bytes);
    }
    if list.count != 4 {
        return None;
    }
    let module = (*list.items.add(3)).as_ref()?.bytes(3 * 1024 * 1024)?;
    let executable = response::<Answer>(addr_of!(EXECUTABLE))?.value as *const Module;
    let kernel = executable.as_ref()?.bytes(7 * 1024 * 1024)?;
    use crate::install_media::Image;
    // Única leitura na inicialização. O mapa vive enquanto a mídia estiver acessível.
    let table = alloc::vec![0;Image::workspace(module)].leak();
    let image = Image::open_in(module, kernel, table)?;
    crate::log!(
        "MIDIA v{} modulo={} kernel={}",
        module[15] - b'0',
        module.len(),
        kernel.len()
    );
    Some(image)
}
