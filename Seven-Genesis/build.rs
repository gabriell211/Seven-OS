//! O kernel e os serviços são Rust. O driver de teste em C é o mesmo do kbuild.
use std::{env, path::PathBuf, process::Command};
#[path = "tools/lake_pack.rs"]
mod lake_pack;
#[path = "src/scenery.rs"]
mod scenery;
fn previews() {
    const W: usize = 288;
    const H: usize = 162;
    let mut pixels = vec![0; W * H];
    let mut rgb = Vec::with_capacity(W * H * 9);
    for v in 1..=3 {
        scenery::draw(&mut pixels, W, H, W, v);
        for color in &pixels {
            rgb.extend_from_slice(&color.to_be_bytes()[1..]);
        }
    }
    std::fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("previews.rgb"),
        rgb,
    )
    .expect("miniaturas");
}
fn main() {
    println!("cargo:rerun-if-changed=tools/gecko_chars.py");
    println!("cargo:rerun-if-changed=third_party/gecko");
    let names = Command::new("python3")
        .args(["-B", "tools/gecko_chars.py"])
        .arg(env::var_os("OUT_DIR").unwrap())
        .status()
        .expect("referências HTML");
    assert!(names.success(), "dados do parser do Gecko");
    println!("cargo:rerun-if-changed=src/scenery.rs");
    println!("cargo:rustc-check-cfg=cfg(genesis_lab_ca)");
    println!("cargo:rerun-if-env-changed=GENESIS_LAB_CA_DER");
    println!("cargo:rerun-if-env-changed=GENESIS_LAB_PROXY");
    previews();
    println!("cargo:rerun-if-changed=tools/pack_ui.py");
    for name in ["icones", "prisma", "titulos", "letras", "hora", "orbit"] {
        println!("cargo:rerun-if-changed=assets/{name}.bin");
    }
    let packed = Command::new("python3")
        .args(["-B", "tools/pack_ui.py"])
        .arg(env::var_os("OUT_DIR").unwrap())
        .status()
        .expect("recursos gráficos");
    assert!(packed.success(), "compactação da interface");
    println!("cargo:rerun-if-changed=drivers");
    println!("cargo:rerun-if-changed=GENESIS_CC");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    if let Some(ca) = env::var_os("GENESIS_LAB_CA_DER") {
        let path = PathBuf::from(ca);
        assert!(
            path.is_absolute() && path.is_file(),
            "certificado de laboratório"
        );
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rustc-cfg=genesis_lab_ca");
        println!("cargo:warning=Somente laboratório. Imagem com raiz TLS de teste.");
    } else {
        assert!(
            env::var_os("GENESIS_LAB_PROXY").is_none(),
            "proxy reservado ao laboratório"
        );
    }
    println!("cargo:rerun-if-changed=tools/lake_pack.rs");
    println!("cargo:rerun-if-changed=assets/lake.rgb");
    let rgb = std::fs::read("assets/lake.rgb").unwrap();
    let packed = lake_pack::pack(&rgb);
    std::fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("lake.slk"),
        packed,
    )
    .unwrap();
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=tools/ring_elf.py");
    let objects = Command::new("python3")
        .args(["-B", "tools/ring_elf.py"])
        .status()
        .expect("montador ELF");
    assert!(objects.success(), "objetos ELF do provedor TLS");
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("edu.o");
    let ok = Command::new(env::var_os("GENESIS_CC").unwrap_or("gcc".into()))
        .args([
            "-m64",
            "-std=gnu11",
            "-O2",
            "-mcmodel=kernel",
            "-mno-red-zone",
            "-mgeneral-regs-only",
            "-ffreestanding",
            "-nostdinc",
            "-fno-pie",
            "-fno-pic",
            "-fno-stack-protector",
            "-fno-asynchronous-unwind-tables",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Idrivers/include",
            "-c",
            "drivers/edu.c",
            "-o",
        ])
        .arg(&obj)
        .status()
        .expect("compilador C de destino x86_64");
    assert!(ok.success(), "compilação de edu.c");
    println!("cargo:rustc-link-arg={}", obj.display());
}
