#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;
mod gecko_chars;
mod office;
mod orbit;
mod orbit_download;
mod orbit_icons;
mod orbit_motion;
mod orbit_tabs;
mod orbit_voice;
mod radeon;
mod voice_features;

#[cfg(not(test))]
#[global_allocator]
static HEAP: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();

mod address;
mod apps;
mod atlas;
mod audio;
mod auth;
mod boot;
mod browser;
mod canvas;
mod clock;
mod compat;
mod console;
mod deflate;
mod desktop;
#[cfg(not(test))]
mod disk;
mod display;
mod edu;
mod elf_loader;
mod fat;
mod fs;
mod gpu;
mod hid;
mod http;
mod icons;
mod image;
mod install_media;
mod installer;
#[cfg(not(test))]
mod internet;
mod keyboard;
#[cfg(not(test))]
mod kpi;
mod lake_unpack;
#[cfg(test)]
mod linux;
mod linux_abi;
mod machine;
mod memory;
mod net_card;
#[cfg(not(test))]
mod net_device;
mod pe_loader;
mod personal;
#[cfg(not(test))]
mod power;
#[cfg(not(test))]
mod privilege;
#[cfg(not(test))]
mod process;
mod scenery;
#[cfg(not(test))]
mod secure_stream;
mod serial;
mod services;
#[path = "android.rs"]
mod sevendroid;
mod store;
mod text;
#[cfg(not(test))]
mod timer;
#[cfg(not(test))]
mod transport;
mod usb;
mod values;
mod wallpaper;
mod win_abi;
mod win_driver;
mod win_heap;
#[cfg(test)]
mod windows;
mod workspace;
mod zfs;

use compat::Device;
#[cfg(not(test))]
use compat::{Driver, PciId};

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::serial::print(format_args!($($arg)*)) }
}

fn video(
    device: &mut Device,
    ready: &mut Option<gpu::Gpu>,
    (w, h): (usize, usize),
) -> Result<(), &'static str> {
    if ready.is_some() {
        return Err("segunda tela sem suporte");
    }
    *ready = Some(gpu::init(device, w as u32, h as u32)?);
    log!("VIDEO virtio-gpu {w}x{h}");
    Ok(())
}

fn stop() -> ! {
    loop {
        unsafe { core::arch::asm!("cli", "hlt", options(nomem, nostack)) }
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    log!("PANIC {info}");
    stop()
}

#[cfg(not(test))]
core::arch::global_asm!(
    r#"
    .section .text.boot,"ax"
    .global _start
    _start:
    cli
    cld
    mov rax, cr0
    and rax, -13
    or rax, 34
    mov cr0, rax
    mov rax, cr4
    or rax, 0x600
    mov cr4, rax
    fninit
    ldmxcsr [rip + .Linitial_mxcsr]
    and rsp, -16
    call genesis_boot
    ud2
    .align 4
    .Linitial_mxcsr: .long 0x1f80
    .text
"#
);
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn genesis_boot() -> ! {
    serial::init();
    log!("Seven Genesis");
    let mut state = unsafe { boot::read() }.expect("protocolo de boot");
    log!("BOOT x86_64 {}", state.firmware);
    unsafe { memory::init(state.region, state.offset) }.expect("memoria");
    const HEAP_SIZE: usize = 6 * 1024 * 1024;
    let pool = memory::dma_alloc(HEAP_SIZE).expect("memória dinâmica");
    unsafe {
        HEAP.lock().init(pool.ptr(), HEAP_SIZE);
        wallpaper::init();
    }
    atlas::init();
    log!("MEM pool={} KiB", state.region.len() / 1024);
    let mut board = apps::Board::default();
    let source = unsafe { boot::installed_source() };
    let mut files = disk::load(&mut board);
    let template = unsafe {
        boot::read_modules(|data| {
            if files == disk::Source::Absent
                && (cfg!(feature = "laboratorio") || source == Some(boot::Installed::Legacy))
            {
                board.start(data);
            }
        })
    };
    log!("MIDIA instalador={}", template.is_some());
    let (w, h) = state
        .frame
        .as_ref()
        .map_or((1024, 768), |f| (f.width, f.height));
    let mut personal: Option<store::Store> = None;
    let mut alternate = None;
    let mut gpt = None;
    let mut ambiguous = false;
    let mut ready = None;
    let mut rv100 = None;
    let mut edu_ready = false;
    let mut output = None;
    let interval = desktop::click_interval();
    let mut usb = None;
    let card = core::cell::RefCell::new(None);
    let bind = |dev: &mut Device| {
        let mut slot = card.borrow_mut();
        if slot.is_some() {
            return Err("segunda placa de rede");
        }
        *slot = Some(net_card::probe(dev)?);
        Ok(())
    };
    let display = compat::register(&mut [
        Driver {
            name: "uhci",
            ids: const { &[PciId::new(0x8086, 0x7020), PciId::new(0x8086, 0x7112)] },
            probe: &mut |dev| {
                if usb.is_some() {
                    return Err("Segundo controlador UHCI");
                }
                usb = Some(usb::probe(dev, interval)?);
                Ok(())
            },
        },
        Driver {
            name: "rtl8139",
            ids: const { &[PciId::new(0x10ec, 0x8139)] },
            probe: &mut |dev| bind(dev),
        },
        Driver {
            name: "e1000",
            ids: const {
                &[
                    PciId::new(0x8086, 0x100e),
                    PciId::new(0x8086, 0x100c),
                    PciId::new(0x8086, 0x100f),
                    PciId::new(0x8086, 0x10d3),
                ]
            },
            probe: &mut |dev| bind(dev),
        },
        Driver {
            name: "virtio-net",
            ids: const { &[PciId::new(0x1af4, 0x1000), PciId::new(0x1af4, 0x1041)] },
            probe: &mut |dev| bind(dev),
        },
        Driver {
            name: "rv100",
            ids: const { &[PciId::new(0x1002, 0x5159)] },
            probe: &mut |dev| {
                if rv100.is_some() {
                    return Err("Segunda Radeon");
                }
                rv100 = Some(radeon::init(dev, w, h)?);
                Ok(())
            },
        },
        Driver {
            name: "virtio-gpu",
            ids: const { &[PciId::new(0x1af4, 0x1050)] },
            probe: &mut |dev| video(dev, &mut ready, (w, h)),
        },
        Driver {
            name: "virtio-blk",
            ids: const { &[PciId::new(0x1af4, 0x1042)] },
            probe: &mut |dev| {
                let handle = store::init(dev)?;
                // Após ejetar a ISO, um destino ainda vazio ou um perfil de
                // outra instalação não pode assumir a sessão pelo índice PCI.
                if !cfg!(feature = "laboratorio")
                    && match source {
                        Some(boot::Installed::Gpt(..)) => !handle.gpt(),
                        Some(boot::Installed::Legacy) => !handle.installed(),
                        None => false,
                    }
                {
                    log!("PERFIL disco secundario ignorado");
                    return Ok(());
                }
                if handle.gpt() {
                    if gpt.is_some() {
                        ambiguous |= matches!(source, Some(boot::Installed::Gpt(..)));
                        return Err("segundo disco GPT");
                    }
                    gpt = Some(handle);
                } else {
                    if let Some(first) = personal.as_ref() {
                        // Uma segunda fila só pode entrar na seleção da ISO. Nunca
                        // misturar um perfil já existente aos discos de instalação.
                        if !cfg!(feature = "laboratorio")
                            && template.is_some()
                            && alternate.is_none()
                            && first.target()
                            && handle.target()
                            && first.location != handle.location
                            && first.large_disk() == handle.large_disk()
                        {
                            alternate = Some(handle);
                        } else {
                            ambiguous |= source == Some(boot::Installed::Legacy);
                            return Err("disco pessoal ja selecionado");
                        }
                    } else {
                        personal = Some(handle);
                    }
                }
                Ok(())
            },
        },
        Driver {
            name: "ac97",
            ids: const { &[PciId::new(0x8086, 0x2415)] },
            probe: &mut |dev| {
                if output.is_some() {
                    return Err("segunda placa de som");
                }
                output = Some(audio::init(dev)?);
                Ok(())
            },
        },
        Driver {
            name: "edu",
            ids: const { &[PciId::new(0x1234, 0x11e8)] },
            probe: &mut |dev| {
                edu::probe(dev)?;
                edu_ready = true;
                Ok(())
            },
        },
    ]);
    let radeon_active = ready.is_none() && rv100.is_some();
    if ready.is_none() {
        if rv100.is_some() {
            state.frame = rv100;
            log!("VIDEO rv100 {w}x{h}");
        } else if state.frame.is_some() {
            log!("VIDEO framebuffer {w}x{h}")
        } else {
            log!("VIDEO ausente")
        }
    }
    let mut machine = None;
    if let Some(drive) = gpt {
        if files == disk::Source::Absent {
            log!(
                "DISCO VirtIO setores={} base_somente_leitura=true",
                zfs::Disk::sectors(&drive)
            );
            let shared = machine::Device::new(drive);
            let (origin, intact) = disk::gpt(&mut board, shared.clone());
            files = origin;
            machine = Some((shared, intact));
        } else {
            files = disk::Source::External;
        }
    }
    let sys = console::System {
        board: &board,
        firmware: state.firmware,
        pool: state.region.len() / 1024,
        virtio: ready.is_some(),
        edu: edu_ready,
    };
    let mut keys = keyboard::Keyboard::new();
    let mouse = keys.enable_mouse();

    log!("MOUSE ps2={mouse} intervalo={interval}");
    let target = personal.as_ref().is_some_and(store::Store::target);
    let legacy = personal.as_ref().is_some_and(store::Store::installed);
    let system = matches!(files, disk::Source::Seven(_)) || legacy;
    let from_disk = source.is_some();
    // Dois clones podem ter os mesmos identificadores de origem. Não
    // carregar preferências nem publicar um diário pelo primeiro endereço.
    let installed = !ambiguous
        && template.is_none()
        && match source {
            Some(boot::Installed::Legacy) => legacy && files == disk::Source::Absent,
            Some(id @ boot::Installed::Gpt(..)) => files == disk::Source::Seven(id),
            None => false,
        };
    // O instalador não precisa ler as preferências de outra instalação.
    if !cfg!(feature = "laboratorio") && !installed && !target {
        personal = None;
    }
    log!(
        "INICIO disco={from_disk} sistema={system} instalado={installed} laboratorio={}",
        cfg!(feature = "laboratorio")
    );
    let mut user = personal::Personal::open(personal);
    user.add_target(alternate);
    let mut first = false;
    if installed && !cfg!(feature = "laboratorio") {
        if legacy {
            first = user.legacy_start();
        } else if let Some(boot::Installed::Gpt(id, _)) = source {
            user.disk_id = id;
            if let Some((dev, intact)) = machine {
                first = user.machine(dev, intact);
            } else {
                let mut data = [0; personal::PREFS_SIZE];
                user.read_only_session(disk::read_session(&mut data), &data);
            }
        }
    }
    let locked = user.pin.is_some() || user.blocked;
    let mut desktop = desktop::Desktop::new(w, h, interval, user);
    desktop.hardware.graphics = display;
    desktop.hardware.radeon = radeon_active;
    desktop.hardware.ps2 = mouse;
    desktop.office.detect();
    if let Some(host) = &usb {
        desktop.hardware.usb = Some(host.model());
        desktop.hardware.keyboard = host.has(hid::Kind::Keyboard);
        desktop.hardware.mouse = host.has(hid::Kind::Mouse);
        desktop.hardware.gamepad = host.has(hid::Kind::Xbox) || host.has(hid::Kind::DualShock);
        log!(
            "USB {} teclado={} mouse={}",
            host.model(),
            host.has(hid::Kind::Keyboard),
            host.has(hid::Kind::Mouse)
        );
    }
    if locked {
        desktop.lock_screen();
    } else if first {
        desktop.welcome();
    }
    if cfg!(feature = "laboratorio") || installed {
        desktop.attach_audio(output);
        let active = card.into_inner();
        if let Some(n) = &active {
            desktop.hardware.nic = Some(n.name());
            log!("ETHERNET {}", n.name());
        }
        desktop.attach_net(active);
        if cfg!(feature = "laboratorio") {
            desktop.offer(template);
        }
    } else {
        desktop.setup_media(template, target, system, ambiguous);
    }
    desktop.time();
    let mut repaint = |desk: &desktop::Desktop, animation_only: bool| {
        if let Some(ref mut output) = ready {
            if !animation_only || !desk.render_motion(output.pixels(), w) {
                desk.render(output.pixels(), w, &sys);
            }
            if let Err(e) = output.present() {
                log!("ERRO {e}");
                stop()
            }
        } else if let Some(ref frame) = state.frame {
            let pixels =
                unsafe { core::slice::from_raw_parts_mut(frame.ptr, frame.stride * frame.height) };
            if !animation_only || !desk.render_motion(pixels, frame.stride) {
                desk.render(pixels, frame.stride, &sys);
            }
            unsafe { core::arch::asm!("sfence", options(nostack, preserves_flags)) };
        }
    };
    keys.set_br(desktop.br());
    repaint(&desktop, false);
    let timer = unsafe { timer::Timer::start(interval) };
    // O contexto CPL3 e o limite de execução dependem do PIT inicializado.
    if installed || cfg!(feature = "laboratorio") {
        for kind in [win_driver::Kind::Edu, win_driver::Kind::Video] {
            match board.driver(kind) {
                Ok(status) => log!("NATIVE {}.sys status={status:08x}", kind.name()),
                Err(e) => log!("NATIVE {}.sys falha={e}", kind.name()),
            }
        }
    }
    log!("GENESIS_READY");
    loop {
        let mut dirty = desktop.time();
        for _ in 0..64 {
            let Some(b) = serial::poll()
                .map(keyboard::Input::Key)
                .or_else(|| keys.poll())
                .or_else(|| usb.as_mut()?.poll(desktop.br()))
            else {
                break;
            };
            dirty |= desktop.input(b, &sys);
            keys.set_br(desktop.br());
        }
        let animation = desktop.animate();
        if dirty || animation {
            repaint(&desktop, !dirty);
            if dirty && desktop.finish_pin() {
                repaint(&desktop, false);
            }
            if dirty && desktop.finish_install(|desk| repaint(desk, false)) {
                repaint(&desktop, false);
            }
        }
        timer.rest();
    }
}
