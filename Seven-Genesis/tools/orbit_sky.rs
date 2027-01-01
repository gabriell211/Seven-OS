//! Recurso do navegador. Converte a textura em RGB para o quadro de referência da janela.
mod lake_pack;
const W: usize = 896;
const H: usize = 510;
fn main() {
    let src = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    assert_eq!(src.len(), 1672 * 941 * 3);
    let mut rgb = Vec::with_capacity(W * H * 3);
    for y in 0..H {
        for x in 0..W {
            for channel in 0..3 {
                let mut sum = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let u = (4 * x + 1 + 2 * dx) * 1672 / (W * 4);
                        let v = (4 * y + 1 + 2 * dy) * 941 / (H * 4);
                        sum += u32::from(src[(v * 1672 + u) * 3 + channel]);
                    }
                }
                rgb.push(((sum + 2) / 4) as u8);
            }
        }
    }
    std::fs::write(std::env::args_os().nth(2).unwrap(), lake_pack::pack(&rgb)).unwrap();
}
