//! Marca local do aplicativo, estável entre páginas do mesmo site e sem rede.
use super::*;

const COLORS: [(u32, u32); 12] = [
    (0x537eff, 0x192f9b),
    (0x9064f5, 0x401687),
    (0xe35294, 0x900e52),
    (0x059c95, 0x004355),
    (0xf36945, 0x961540),
    (0x1596d4, 0x10387d),
    (0x1aa575, 0x00503d),
    (0xbc59de, 0x601173),
    (0xde8236, 0x842a0c),
    (0x6383a7, 0x172b51),
    (0x6973ed, 0x311a89),
    (0xd95b70, 0x850d32),
];

fn domain(url: &str) -> &str {
    let Ok(site) = crate::http::parse_url(url) else {
        return "";
    };
    let host = site.host.trim_end_matches('.');
    if host.len() > 4 && host[..4].eq_ignore_ascii_case("www.") {
        &host[4..]
    } else {
        host
    }
}

pub(super) fn paint_site(c: &mut Canvas, url: &str, x: i32, y: i32, size: i32) {
    let host = domain(url);
    let hash = host.bytes().fold(2166136261u32, |h, byte| {
        (h ^ u32::from(byte.to_ascii_lowercase())).wrapping_mul(16777619)
    });
    let (top, bottom) = COLORS[hash as usize % COLORS.len()];
    let tile = rect(x, y, size, size);
    let radius = (size * 5 + 9) / 19;
    c.gradient(
        tile,
        radius,
        mix(top, 0xffffff, 126),
        mix(bottom, 0x060d27, 110),
        256,
    );
    c.gradient(tile.inset(1), radius - 1, top, bottom, 256);
    if host.is_empty() || host.parse::<core::net::IpAddr>().is_ok() {
        globe(c, x, y, size);
        return;
    }
    let font = match size {
        ..=25 => Bold,
        26..=40 => Title,
        _ => Big,
    };
    let initial = [host.as_bytes()[0].to_ascii_uppercase()];
    // O analisador HTTP só admite nomes ASCII.
    let letter = core::str::from_utf8(&initial).unwrap_or("?");
    c.center(tile.offset(0, 1), font, mix(bottom, 0x081132, 106), letter);
    c.center(tile, font, 0xffffff, letter);
}

fn globe(c: &mut Canvas, x: i32, y: i32, size: i32) {
    // Distâncias em 1/16 de pixel. Centro entre os pixels para manter a
    // simetria das linhas do equador e do meridiano mesmo a 20 px.
    let radius = size * 5;
    let half = (size / 2).max(10);
    let extent = (radius + half + 15) / 16;
    for j in -extent..extent {
        for i in -extent..extent {
            let dx = (16 * i + 8).abs();
            let dy = (16 * j + 8).abs();
            let dist = (dx * dx + dy * dy).isqrt();
            let mut edge = (dist - radius).abs();
            if dist < radius {
                let arc = ((radius * radius - dy * dy).isqrt() * 7 + 8) / 16;
                edge = edge.min((dx - arc).abs()).min(dy);
            }
            let alpha = (half + 8 - edge).clamp(0, 16) as u32 * 16;
            c.dot(x + size / 2 + i, y + size / 2 + j, 0xffffff, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(url: &str, size: i32) -> [u32; 50 * 50] {
        let mut pixels = [0x121212; 50 * 50];
        let mut c = Canvas::new(&mut pixels, 50, 50, 50);
        paint_site(&mut c, url, 1, 1, size);
        pixels
    }

    #[test]
    fn dominio_define_a_marca_independente_do_caminho() {
        for size in [20, 32, 48] {
            let first = render("https://www.Exemplo.org/um", size);
            assert_eq!(first, render("http://EXEMPLO.org.:8080/dois", size));
            assert_ne!(first, render("https://outro.org/um", size));
        }
    }

    #[test]
    fn letra_e_globo_com_contraste_e_sem_vazar() {
        for url in ["https://sete.test/", "http://10.0.2.2/", "http://[::1]/"] {
            for size in [20, 32, 48] {
                let pixels = render(url, size);
                let mut light = 0;
                let mut dark = 0;
                for (i, &p) in pixels.iter().enumerate() {
                    let x = i as i32 % 50;
                    let y = i as i32 / 50;
                    if !(1..=size).contains(&x) || !(1..=size).contains(&y) {
                        assert_eq!(p, 0x121212);
                    } else if p != 0x121212 {
                        let luma = (54 * (p >> 16) + 183 * ((p >> 8) & 255) + 19 * (p & 255)) / 256;
                        light += i32::from(luma > 226);
                        dark += i32::from(luma < 120);
                    }
                }
                assert!(light >= 4 && dark >= size * 2, "{url} a {size}px");
            }
        }
    }
}
