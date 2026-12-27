//! Packs Typst's fonts, which are half of the module otherwise, and asks for a
//! deep stack.

use std::io::Write;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Deeply nested papers recurse deeply; the default stack is 1 MB.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-link-arg-cdylib=-zstack-size=67108864");
    }

    // One stream for all, as the sizes and weights of a font have much in
    // common. Each font comes after its length.
    let out = std::env::var_os("OUT_DIR").expect("cargo sets it");
    let file = std::fs::File::create(Path::new(&out).join("fonts.br")).unwrap();
    let mut packer = brotli::CompressorWriter::new(file, 1 << 16, 11, 24);
    for font in typst_assets::fonts() {
        packer
            .write_all(&(font.len() as u32).to_le_bytes())
            .unwrap();
        packer.write_all(font).unwrap();
    }
    packer.flush().unwrap();
}
