//! Interface mínima de código-fonte PCI. Só a prova EDU auditada é ligada.
//! O código C é privilegiado. Não existe carregador de módulos externos.
use crate::compat::Device;
use core::ffi::c_void;

extern "C" {
    fn genesis_bind_seven_edu(dev: *mut c_void, vendor: u32, product: u32) -> i32;
}

// pci_dev é opaco para o driver. A duração é a da chamada síncrona a probe.
// A fase de enumeração já atribuiu e ativou o BAR antes da chamada.
#[no_mangle]
unsafe extern "C" fn pcim_enable_device(dev: *mut c_void) -> i32 {
    match dev.cast::<Device>().as_ref() {
        Some(device) if device.read16(4) & 2 != 0 => 0,
        _ => -19,
    }
}

#[no_mangle]
unsafe extern "C" fn pcim_iomap(dev: *mut c_void, bar: i32, len: usize) -> *mut c_void {
    let map = || {
        let dev = dev.cast::<Device>().as_ref()?;
        let view = dev.iomap(u8::try_from(bar).ok()?, 0, u32::try_from(len).ok()?)?;
        Some(view.raw().cast::<c_void>())
    };
    map().unwrap_or(core::ptr::null_mut())
}

pub fn bind(device: &mut Device) -> Result<(), &'static str> {
    let id = device.read32(0);
    let token = core::ptr::from_mut(device).cast::<c_void>();
    // Leitura e escrita de 2 registradores do BAR 0. A chamada nunca retém dev.
    let rc = unsafe { genesis_bind_seven_edu(token, id & 0xffff, id >> 16) };
    if rc != 0 {
        return Err("falha no driver PCI em C");
    }
    let reply = device.iomap(0, 4, 4).ok_or("resposta de EDU")?.read32(0);
    if reply != !0x37525553u32 {
        return Err("resposta ao driver em C");
    }
    crate::log!("KPI seven_edu OK 37525553 -> {reply:08x}");
    Ok(())
}
