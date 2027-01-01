//! Driver de diagnóstico para o dispositivo PCI EDU do QEMU.
use crate::compat::Device;

pub fn probe(dev: &mut Device) -> Result<(), &'static str> {
    if dev.iomap(0, u32::MAX, 8).is_some() {
        return Err("limite de BAR");
    }
    let regs = dev.iomap(0, 0, 8).ok_or("mapa EDU")?;
    let id = regs.read32(0);
    if id & 0xff != 0xed {
        return Err("assinatura EDU");
    }
    for word in [0x12345678, 0xa55a00ff] {
        regs.write32(4, word);
        let reply = regs.read32(4);
        if reply != !word {
            return Err("resposta EDU");
        }
        crate::log!("EDU {word:08x} -> {reply:08x}");
    }
    #[cfg(not(test))]
    crate::kpi::bind(dev)?;
    Ok(())
}
