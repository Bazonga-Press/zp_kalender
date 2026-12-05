//! Gives the Windows program file the "ZP Kalender" logo as its icon. The icon is drawn by
//! src/logo.rs, written as an .ico, compiled with the Windows SDK's rc.exe and linked in.
//! If rc.exe can't be found, the program is built without a file icon (the window still has one).

#[path = "src/logo.rs"]
#[allow(dead_code)]
mod logo;

use std::path::{Path, PathBuf};

fn ico(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in sizes {
        let rgba = logo::logo_rgba(s);
        let mut bmp = Vec::new();
        // BITMAPINFOHEADER, height doubled for the (empty) AND mask
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&(s as i32).to_le_bytes());
        bmp.extend_from_slice(&((s * 2) as i32).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&[0u8; 24]);
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                bmp.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        let mask_row = ((s + 31) / 32 * 4) as usize;
        bmp.extend(std::iter::repeat_n(0u8, mask_row * s as usize));
        images.push(bmp);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, img) in sizes.iter().zip(&images) {
        let d = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[d, d, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

fn find_rc() -> Option<PathBuf> {
    let base = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).collect();
    versions.sort();
    versions.into_iter().rev().map(|v| v.join("x64").join("rc.exe")).find(|p| p.exists())
}

fn main() {
    println!("cargo:rerun-if-changed=src/logo.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico_path = out.join("zp-kalender.ico");
    if std::fs::write(&ico_path, ico(&[16, 24, 32, 48, 64, 256])).is_err() {
        return;
    }
    let rc_path = out.join("zp-kalender.rc");
    let rc_text = format!("1 ICON \"{}\"\n", ico_path.display().to_string().replace('\\', "\\\\"));
    if std::fs::write(&rc_path, rc_text).is_err() {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe nicht gefunden – Programmdatei ohne Symbol");
        return;
    };
    let res_path = out.join("zp-kalender.res");
    let ok = std::process::Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    } else {
        println!("cargo:warning=Symbol konnte nicht eingebunden werden");
    }
}
