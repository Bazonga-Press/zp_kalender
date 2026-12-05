//! Event pictures: read a picture file, make a small copy, and give it as RGBA (for the window)
//! or as a data address (for web pages, so the picture travels inside the Zeta Producer block
//! and needs no upload). The original also uses a small copy (thumbnail width 140 px,
//! eventoverview.html:91); here the copy is limited by height, as it stands next to the text.

use base64::Engine;
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::io::Cursor;

/// Height of the copy embedded in web pages (twice the usual text block, so it stays sharp).
pub const WEB_HEIGHT: u32 = 240;

pub fn load(path: &str) -> Option<DynamicImage> {
    let p = path.trim();
    if p.is_empty() {
        return None;
    }
    image::open(p).ok()
}

/// Width ÷ height.
pub fn aspect(img: &DynamicImage) -> f32 {
    let (w, h) = img.dimensions();
    if h == 0 { 1.0 } else { w as f32 / h as f32 }
}

fn shrink(img: &DynamicImage, max_h: u32) -> DynamicImage {
    let (w, h) = img.dimensions();
    if h <= max_h {
        return img.clone();
    }
    let nw = ((w as f32) * max_h as f32 / h as f32).round().max(1.0) as u32;
    img.resize_exact(nw, max_h, image::imageops::FilterType::Triangle)
}

/// RGBA pixels of a copy at most `max_h` high: (width, height, pixels).
pub fn rgba(img: &DynamicImage, max_h: u32) -> (u32, u32, Vec<u8>) {
    let s = shrink(img, max_h).to_rgba8();
    (s.width(), s.height(), s.into_raw())
}

/// "data:image/…;base64,…" of a small copy: JPEG (quality 80) for photos, PNG when it has transparency.
pub fn data_url(img: &DynamicImage) -> Option<String> {
    let s = shrink(img, WEB_HEIGHT);
    let mut buf = Vec::new();
    let mime = if s.color().has_alpha() {
        s.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png).ok()?;
        "image/png"
    } else {
        let rgb = DynamicImage::ImageRgb8(s.to_rgb8());
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 80);
        enc.encode_image(&rgb).ok()?;
        "image/jpeg"
    };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&buf)))
}
