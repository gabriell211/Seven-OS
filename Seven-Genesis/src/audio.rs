//! Intel ICH AC'97 em QEMU. Saída de teste e entrada PCM independentes.
//! A captura só começa por solicitação e para ao fim da lista de descritores.
//! Ambos os fluxos funcionam sem interrupções ou espera pelo fim do áudio.

use crate::{
    compat::{dma_alloc, Device, Dma},
    serial::{in32, in8, out16, out32, out8},
};
use alloc::vec::Vec;
use core::sync::atomic::{fence, Ordering};

const RATE: usize = 48_000;
const FRAMES: usize = RATE / 5;
const FADE: usize = RATE / 100;
const SAMPLES: usize = FRAMES * 2;
const TABLE: usize = 32 * 8;
const BYTES: usize = TABLE + SAMPLES * 2;

// Cinco intervalos de meio segundo. Cada entrada da BDL contém a
// quantidade de amostras individuais, não pares estéreo nem bytes.
const BLOCKS: usize = 25;
const BLOCK_SAMPLES: usize = RATE / 5;
const INPUT_SAMPLES: usize = BLOCKS * BLOCK_SAMPLES;
const INPUT_BYTES: usize = TABLE + INPUT_SAMPLES * 2;
const GROUP: usize = 2 * (RATE / 8000);
const LAST: u8 = (BLOCKS - 1) as u8;
const _: () = assert!(
    BLOCKS <= 32 && BLOCK_SAMPLES <= u16::MAX as usize && INPUT_SAMPLES.is_multiple_of(GROUP)
);

// Um quarto da senoide a 750 Hz, 64 quadros por ciclo, pico 12000.
// A envoltória linear ocupa os primeiros e os últimos 10 ms do teste.
fn pcm(out: &mut [i16], volume: u8) {
    const QUARTER: [i32; 17] = [
        0, 1176, 2341, 3483, 4592, 5657, 6667, 7613, 8485, 9276, 9978, 10583, 11087, 11483, 11769,
        11942, 12000,
    ];
    let gain = volume.min(100) as i32;
    for (i, pair) in out
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .take(FRAMES)
        .enumerate()
    {
        let t = i & 31;
        let value = QUARTER[t.min(32 - t)];
        let wave = if i & 32 == 0 { value } else { -value };
        let fade = i.min(FRAMES - 1 - i).min(FADE) as i32;
        let sample = (wave * gain * fade / (100 * FADE as i32)) as i16;
        pair.fill(sample);
    }
}

// BDL no início das dez páginas. A contagem AC'97 é em amostras de
// 16 bits, não bytes. IOC=0, BUP=0 para inserir zeros após o fim da lista.
fn descriptor(base: u64) -> Option<[u32; 2]> {
    if base & 7 != 0 || base.checked_add(BYTES as u64)? > 1 << 32 {
        return None;
    }
    Some([base as u32 + TABLE as u32, SAMPLES as u32])
}

pub struct Output {
    mixer: u16,
    bus: u16,
    dma: Dma,
    active: bool,
    input: Option<Dma>,
    listening: bool,
}

// Os bancos PCM-in e PCM-out têm a mesma disposição.
const PLAYBACK: u16 = 0x10;
const PCM_BDBAR: u16 = 0;
const PCM_CIV: u16 = 4;
const PCM_LVI: u16 = 5;
const PCM_STATUS: u16 = 6;
const PCM_CONTROL: u16 = 11;
const DCH: u8 = 1;
const LVBCI: u8 = 4;
const FIFO_ERROR: u8 = 16;
const RECORD_SELECT: u16 = 0x1a;
const RECORD_GAIN: u16 = 0x1c;

fn input_descriptors(base: u64) -> Option<[[u32; 2]; BLOCKS]> {
    if base & 7 != 0 || base.checked_add(INPUT_BYTES as u64)? > 1 << 32 {
        return None;
    }
    Some(core::array::from_fn(|i| {
        let addr = base + (TABLE + i * BLOCK_SAMPLES * 2) as u64;
        [addr as u32, BLOCK_SAMPLES as u32]
    }))
}

fn captured(status: u8, index: u8) -> Result<bool, &'static str> {
    if status & FIFO_ERROR != 0 {
        Err("Falha no fluxo de entrada de áudio")
    } else if status & DCH == 0 {
        Ok(false)
    } else if status & LVBCI != 0 && index == LAST {
        Ok(true)
    } else {
        Err("A captura terminou antes da hora")
    }
}

pub fn level(pcm: &[i16]) -> u8 {
    let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    (peak.saturating_sub(64).isqrt() / 5).min(18) as u8
}
fn mono(input: &[i16]) -> Result<Vec<i16>, &'static str> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(input.len() / GROUP)
        .map_err(|_| "Sem memória para a gravação")?;
    for group in input.as_chunks::<GROUP>().0 {
        let sum: i32 = group.iter().map(|&s| i32::from(s)).sum();
        result.push((sum / GROUP as i32) as i16);
    }
    Ok(result)
}

// O pool DMA mantém a área reservada. Não conservar a gravação bruta
// entre usos, inclusive no cancelamento ou se a conversão falhar.
fn erase(samples: &mut [i16]) {
    for s in samples {
        // SAFETY: endereço exclusivo de uma amostra válida com o DMA parado.
        unsafe { core::ptr::write_volatile(s, 0) };
    }
}

fn wait(mut ready: impl FnMut() -> bool) -> bool {
    for _ in 0..1024 {
        if ready() {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn reset(bus: u16) -> Result<(), &'static str> {
    // RPBM=0, aguardar DCH e só então reiniciar os índices CIV/PIV/LVI.
    unsafe {
        out8(bus + PCM_CONTROL, 0);
        if !wait(|| in8(bus + PCM_STATUS) & DCH != 0) {
            return Err("AC97 ocupado");
        }
        out8(bus + PCM_CONTROL, 2);
        if !wait(|| in8(bus + PCM_CONTROL) & 3 == 0) {
            return Err("AC97 sem resposta");
        }
        out16(bus + PCM_STATUS, 0x1c);
    }
    fence(Ordering::SeqCst);
    Ok(())
}

pub fn init(dev: &mut Device) -> Result<Output, &'static str> {
    if dev.read32(0) != 0x2415_8086 {
        return Err("AC97 desconhecido");
    }
    let mixer = dev.io_base(0, 256).ok_or("AC97 sem mixer")?;
    let bus = dev.io_base(1, 64).ok_or("AC97 sem controle")?;
    if mixer as u32 + 256 > bus as u32 && bus as u32 + 64 > mixer as u32 {
        return Err("AC97 portas sobrepostas");
    }
    if !dev.enable_io() {
        return Err("AC97 portas desativadas");
    }
    // BARs de E/S conferidos. Só a CPU de boot opera esses registradores.
    unsafe {
        out8(bus + PCM_CONTROL, 0); // PCM in desligado
        out8(bus + 0x2b, 0); // microfone desligado
        out32(bus + 0x2c, 2); // liberar o reset do AC-link
        if !wait(|| in32(bus + 0x30) & (1 << 8) != 0) {
            return Err("AC97 sem codec primario");
        }
    }
    reset(bus + PLAYBACK)?;
    unsafe {
        out16(mixer, 0); // reiniciar mixer
        out16(mixer + 0x2a, 0); // VRA desativada, DAC fixo em 48 kHz
        out16(mixer + 0x18, 0x0808); // PCM, ganho unitário
        out16(mixer + RECORD_GAIN, 0x8000); // entrada em silêncio
        out16(mixer + 2, 0x8000); // silêncio até o primeiro teste
    }
    let dma = dma_alloc(BYTES).ok_or("sem memoria de audio")?;
    let entry = descriptor(dma.phys()).ok_or("AC97 fora dos 32 bits")?;
    // Alocação exclusiva e alinhada, controlador ainda sem bus master.
    unsafe { dma.ptr().cast::<[u32; 2]>().write_volatile(entry) };
    dev.enable_bus_master();
    if dev.read16(4) & 5 != 5 {
        return Err("AC97 sem DMA");
    }
    Ok(Output {
        mixer,
        bus,
        dma,
        active: false,
        input: None,
        listening: false,
    })
}

impl Output {
    // A AC97 mantém a saída ativa fornecendo silêncio após esgotar a lista.
    // Encerrar explicitamente o fluxo evita manter o dispositivo ocupado.
    pub fn poll(&mut self) {
        if self.active && unsafe { in8(self.bus + PLAYBACK + PCM_STATUS) } & DCH != 0 {
            unsafe { out8(self.bus + PLAYBACK + PCM_CONTROL, 0) };
            self.active = false;
            crate::log!("AUDIO fim");
        }
    }
    pub fn play(&mut self, volume: u8) -> Result<(), &'static str> {
        let playback = self.bus + PLAYBACK;
        reset(playback)?;
        // Nenhum acesso concorrente após a parada confirmada. O buffer está
        // contido integralmente na alocação e a referência termina antes do DMA.
        let samples = unsafe {
            core::slice::from_raw_parts_mut(self.dma.ptr().add(TABLE).cast::<i16>(), SAMPLES)
        };
        pcm(samples, volume);
        fence(Ordering::SeqCst);
        unsafe {
            out16(self.mixer + 2, if volume == 0 { 0x8000 } else { 0 });
            out32(playback + PCM_BDBAR, self.dma.phys() as u32);
            out8(playback + PCM_LVI, 0);
            out8(playback + PCM_CONTROL, 1); // RPBM sem habilitar interrupções
        }
        self.active = true;
        Ok(())
    }

    pub fn hearing(&self) -> bool {
        self.listening
    }

    /// Inicia uma única gravação de 2,5 s. Não liga o retorno do
    /// microfone nos alto-falantes nem altera o DMA de reprodução.
    pub fn listen(&mut self) -> Result<(), &'static str> {
        if self.listening {
            return Err("Já há uma gravação em andamento");
        }
        reset(self.bus)?;
        if self.input.is_none() {
            self.input = Some(dma_alloc(INPUT_BYTES).ok_or("Sem memória para a entrada de áudio")?);
        }
        let input = self.input.as_ref().ok_or("Entrada de áudio indisponível")?;
        let list = input_descriptors(input.phys()).ok_or("Entrada AC97 fora dos 32 bits")?;
        // SAFETY: o canal está parado, a alocação exclusiva contém a
        // tabela de 32 entradas e o trecho de 48 kHz sem sobreposição.
        unsafe {
            input.ptr().write_bytes(0, INPUT_BYTES);
            input
                .ptr()
                .cast::<[[u32; 2]; BLOCKS]>()
                .write_volatile(list);
            fence(Ordering::SeqCst);
            out16(self.mixer + RECORD_SELECT, 0); // microfone nos dois canais
                                                  // O AC97 do QEMU converte os 4 bits de cada canal em amplitude linear.
                                                  // Zero silencia mesmo com MUTE desativado. Usar 8/15 durante a escuta.
            out16(self.mixer + RECORD_GAIN, 0x0808);
            out32(self.bus + PCM_BDBAR, input.phys() as u32);
            out8(self.bus + PCM_LVI, LAST);
            out8(self.bus + PCM_CONTROL, 1);
        }
        self.listening = true;
        Ok(())
    }

    fn finish_input(&mut self, keep: bool) -> Result<Option<Vec<i16>>, &'static str> {
        self.listening = false;
        // Silenciar a entrada antes de parar o canal. Se o controlador
        // não confirmar DCH, não tocar na área reservada para o DMA.
        unsafe { out16(self.mixer + RECORD_GAIN, 0x8000) };
        reset(self.bus)?;
        let input = self.input.as_ref().ok_or("Entrada de áudio indisponível")?;
        // SAFETY: reset confirmou a parada e aplicou a barreira de memória.
        // A região é exclusiva e não inclui a própria lista de descritores.
        let samples = unsafe {
            core::slice::from_raw_parts_mut(input.ptr().add(TABLE).cast::<i16>(), INPUT_SAMPLES)
        };
        let result = keep.then(|| mono(samples)).transpose();
        erase(samples);
        result
    }

    /// Cada descritor guarda 100 ms. O índice corrente ainda pertence ao
    /// dispositivo. Nunca ler amostras dele ou de blocos futuros.
    pub fn peaks(&self, read: &mut usize, levels: &mut [u8; 32]) -> bool {
        if !self.listening {
            return false;
        }
        let Some(input) = self.input.as_ref() else {
            return false;
        };
        let limit = unsafe { in8(self.bus + PCM_CIV) } as usize;
        if limit >= BLOCKS || *read >= limit {
            return false;
        }
        fence(Ordering::SeqCst);
        while *read < limit {
            // SAFETY: descritor concluído, lista sem repetição, comprimento
            // e endereços validados antes de habilitar a captura.
            let offset = TABLE + *read * BLOCK_SAMPLES * 2;
            let data = unsafe {
                core::slice::from_raw_parts(input.ptr().add(offset).cast::<i16>(), BLOCK_SAMPLES)
            };
            for part in data.as_chunks::<{ BLOCK_SAMPLES / 2 }>().0 {
                levels.rotate_left(1);
                levels[31] = level(part);
            }
            *read += 1;
        }
        true
    }

    pub fn stop_listen(&mut self) -> Result<Option<Vec<i16>>, &'static str> {
        if self.listening {
            self.finish_input(true)
        } else {
            Ok(None)
        }
    }

    pub fn cancel_listen(&mut self) {
        if self.listening {
            if let Err(reason) = self.finish_input(false) {
                crate::log!("AUDIO entrada {reason}");
            }
        }
    }

    /// Consulta não bloqueante. Entrega uma única vez 20.000 amostras
    /// mono de 8 kHz. Não retorna o conteúdo de capturas incompletas.
    pub fn capture(&mut self) -> Result<Option<Vec<i16>>, &'static str> {
        if !self.listening {
            return Ok(None);
        }
        let status = unsafe { in8(self.bus + PCM_STATUS) };
        let index = if status & DCH != 0 {
            unsafe { in8(self.bus + PCM_CIV) }
        } else {
            0
        };
        match captured(status, index) {
            Ok(false) => Ok(None),
            Ok(true) => self.finish_input(true),
            Err(reason) => {
                self.finish_input(false)?;
                Err(reason)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_estereo_200ms_sem_estalos() {
        let mut audio = [0; SAMPLES];
        pcm(&mut audio, 100);
        assert_eq!(audio.len(), 19200);
        assert_eq!(&audio[..2], &[0, 0]);
        assert_eq!(&audio[SAMPLES - 2..], &[0, 0]);
        assert!(audio
            .as_chunks::<2>()
            .0
            .iter()
            .all(|pair| pair[0] == pair[1]));
        assert!(audio
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() <= 1200));
        assert_eq!(audio.iter().copied().max(), Some(12000));
        assert_eq!(audio.iter().copied().min(), Some(-12000));
        assert_eq!(
            audio.windows(2).filter(|p| p[0] == 0 && p[1] > 0).count(),
            150
        );
        assert_eq!(&audio[2048..2176], &audio[2176..2304]);
    }

    #[test]
    fn volume_linear_limitado_e_mudo() {
        let mut audio = [1; SAMPLES];
        let mut reference = [0; SAMPLES];
        pcm(&mut reference, 100);
        for volume in [50, 13, 255, 0] {
            pcm(&mut audio, volume);
            for (&sample, &full) in audio.iter().zip(&reference) {
                let diff = sample as i32 * 100 - full as i32 * volume.min(100) as i32;
                assert!(diff.abs() < 100);
            }
            if volume == 0 {
                assert!(audio.iter().all(|&v| v == 0));
            }
        }
    }

    #[test]
    fn bdl_dentro_de_32_bits_sem_irq_ou_repeticao() {
        assert_eq!(descriptor(0x10_0000), Some([0x10_0100, 19200]));
        assert!(descriptor(0x10_0004).is_none());
        let last = (1_u64 << 32) - BYTES as u64;
        assert!(descriptor(last).is_some());
        assert!(descriptor(last + 8).is_none());
        assert!(descriptor(u64::MAX - 7).is_none());
    }

    #[test]
    fn entrada_cobre_apenas_os_25_blocos_reservados() {
        let last = (1u64 << 32) - INPUT_BYTES as u64;
        for base in [0x10_0000, last] {
            let mut addr = base + TABLE as u64;
            let list = input_descriptors(base).unwrap();
            assert_eq!(list.len(), 25);
            for [start, samples] in list {
                assert_eq!(u64::from(start), addr);
                assert_eq!(samples, 9_600);
                addr += u64::from(samples) * 2;
            }
            assert_eq!(addr, base + INPUT_BYTES as u64);
        }
        for invalid in [4, last + 8, u64::MAX - 7] {
            assert!(input_descriptors(invalid).is_none());
        }
    }

    #[test]
    fn entrada_requer_ultimo_bloco_completo_sem_falha() {
        for i in 0..=LAST {
            assert_eq!(captured(0, i), Ok(false));
            assert_eq!(captured(2, i), Ok(false));
            assert!(captured(DCH, i).is_err());
            assert!(captured(FIFO_ERROR, i).is_err());
            assert!(captured(FIFO_ERROR | DCH | LVBCI, i).is_err());
        }
        assert!(captured(DCH | LVBCI, LAST - 1).is_err());
        assert_eq!(captured(DCH | LVBCI | 2, LAST), Ok(true));
    }

    #[test]
    fn entrada_mono_media_de_seis_quadros_sem_estouro() {
        let mut raw = alloc::vec![0_i16; INPUT_SAMPLES];
        raw[0..12].fill(i16::MAX);
        raw[12..24].fill(i16::MIN);
        for stereo in raw[24..36].as_chunks_mut::<2>().0 {
            stereo.copy_from_slice(&[-900, 600]);
        }
        raw[36] = 1200;
        raw[INPUT_SAMPLES - 1] = -1200;
        let voice = mono(&raw).unwrap();
        erase(&mut raw);
        assert!(raw.iter().all(|&v| v == 0));
        assert_eq!(voice.len(), 20_000);
        assert_eq!(&voice[..4], &[i16::MAX, i16::MIN, -150, 100]);
        assert_eq!(voice.last(), Some(&-100));
        assert!(voice[4..19_999].iter().all(|&v| v == 0));
    }
}
