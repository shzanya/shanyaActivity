#[path = "src/icon.rs"]
mod icon;

use std::env;
use std::fs;
use std::path::PathBuf;

const ICON_SIZES: [usize; 5] = [256, 64, 48, 32, 16];

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let ico = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("shanyaActivity.ico");
    fs::write(&ico, ico_file(&ICON_SIZES)).expect("write icon");

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(&ico.to_string_lossy())
        .set("ProductName", "shanyaActivity")
        .set("FileDescription", "shanyaActivity")
        .set("LegalCopyright", "MIT License, shzanya");
    if let Err(err) = resource.compile() {
        println!("cargo:warning=icon resource skipped: {err}");
    }
}

fn ico_file(sizes: &[usize]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&size| dib(size)).collect();
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((sizes.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * sizes.len();
    for (&size, image) in sizes.iter().zip(&images) {
        let dimension = if size >= 256 { 0 } else { size as u8 };
        out.extend([dimension, dimension, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((image.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    images.iter().for_each(|image| out.extend(image));
    out
}

fn dib(size: usize) -> Vec<u8> {
    let rgba = icon::render(size);
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend((size as i32).to_le_bytes());
    out.extend((size as i32 * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((size * size * 4 + mask_row * size) as u32).to_le_bytes());
    out.extend([0u8; 16]);

    for row in rgba.chunks_exact(size * 4).rev() {
        for px in row.as_chunks::<4>().0 {
            out.extend([px[2], px[1], px[0], px[3]]);
        }
    }
    out.extend(vec![0u8; mask_row * size]);
    out
}
