//! Saída linear em XRGB8888 no modelo RV100 emulado pelo QEMU.
//! Não programa PLL, firmware ou conectores de uma placa física.
use crate::{boot::Frame, compat::Device};

const CONTROL: u32 = 0x50;
const EXT: u32 = 0x54;
const MEMORY: u32 = 0xf8;
const HORIZONTAL: u32 = 0x200;
const VERTICAL: u32 = 0x208;
const OFFSET: u32 = 0x224;
const PITCH: u32 = 0x22c;
const ENABLE_32: u32 = 0x03000600;
fn geometry(w: usize, h: usize) -> Option<(u32, u32, u32)> {
    if !(640..=1920).contains(&w) || !(480..=1080).contains(&h) || !w.is_multiple_of(8) {
        return None;
    }
    Some((w as u32 / 8, h as u32, (w * h * 4) as u32))
}
pub fn init(dev: &Device, w: usize, h: usize) -> Result<Frame, &'static str> {
    if dev.read32(0) != 0x5159_1002 || dev.read32(0x2c) != 0x1100_1af4 {
        return Err("RV100 exige QEMU");
    }
    let (pitch, height, bytes) = geometry(w, h).ok_or("Modo RV100 invalido")?;
    let regs = dev.iomap(2, 0, 4096).ok_or("RV100 sem controle")?;
    let size = regs.read32(MEMORY);
    if size < bytes || size == u32::MAX {
        return Err("RV100 sem memoria");
    }
    let vram = dev.iomap(0, 0, bytes).ok_or("RV100 sem abertura linear")?;
    regs.write32(CONTROL, 0);
    regs.write32(HORIZONTAL, (pitch - 1) << 16);
    regs.write32(VERTICAL, (height - 1) << 16);
    regs.write32(OFFSET, 0);
    regs.write32(PITCH, pitch);
    regs.write32(CONTROL, ENABLE_32);
    regs.write32(EXT, 0);
    if regs.read32(CONTROL) & ENABLE_32 != ENABLE_32 || regs.read32(PITCH) & 0x7ff != pitch {
        return Err("RV100 recusou o modo");
    }
    Ok(Frame {
        ptr: vram.raw().cast(),
        width: w,
        height: h,
        stride: w,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limites_do_modo() {
        assert_eq!(geometry(1024, 768), Some((128, 768, 3145728)));
        for (w, h) in [(0, 0), (1025, 768), (usize::MAX, 1080), (1920, 1081)] {
            assert!(geometry(w, h).is_none());
        }
    }
}
