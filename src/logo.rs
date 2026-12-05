//! The "ZP Kalender" logo: a calendar sheet (blue header with two rings) with the letters "ZP".
//! Drawn from shapes, so it needs no picture file; used for the window icon, the header and
//! (through build.rs) the program file's icon. No dependencies, so build.rs can include it too.

const BLUE: [u8; 3] = [0x1b, 0x6e, 0xc2];
const DARK: [u8; 3] = [0x12, 0x3f, 0x70];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// Distance from a point to a line segment.
fn seg_dist(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - ax - t * dx).powi(2) + (y - ay - t * dy).powi(2)).sqrt()
}

/// The letters "Z" and "P" drawn as strokes.
fn letters_hit(x: f32, y: f32) -> bool {
    let w = 0.078; // stroke width
    let h = w / 2.0;
    let (y0, y1) = (0.45 + h, 0.85 - h);
    // Z
    let (zx0, zx1) = (0.17 + h, 0.46 - h);
    let z = seg_dist(x, y, zx0, y0, zx1, y0) <= h
        || seg_dist(x, y, zx1, y0, zx0, y1) <= h
        || seg_dist(x, y, zx0, y1, zx1, y1) <= h;
    // P: stem, top and middle bars, round bowl on the right
    let (px0, px1) = (0.55 + h, 0.84 - h);
    let ym = y0 + 0.56 * (y1 - y0);
    let r = (ym - y0) / 2.0;
    let (cx, cy) = (px1 - r, y0 + r);
    let bowl = x >= cx && (((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r).abs() <= h;
    let p = seg_dist(x, y, px0, y0, px0, y1) <= h
        || seg_dist(x, y, px0, y0, cx, y0) <= h
        || seg_dist(x, y, px0, ym, cx, ym) <= h
        || bowl;
    z || p
}

fn in_round_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}


/// Colour at a point of the unit square (None = transparent).
fn sample(x: f32, y: f32) -> Option<[u8; 3]> {
    // rings above the sheet
    for rx in [0.30_f32, 0.70] {
        if in_round_rect(x, y, rx - 0.045, 0.03, rx + 0.045, 0.24, 0.04) {
            return Some(DARK);
        }
    }
    let (x0, y0, x1, y1, r) = (0.05, 0.12, 0.95, 0.95, 0.13);
    if !in_round_rect(x, y, x0, y0, x1, y1, r) {
        return None;
    }
    // header band
    if y < 0.34 {
        return Some(BLUE);
    }
    // border
    if !in_round_rect(x, y, x0 + 0.045, y0, x1 - 0.045, y1 - 0.045, r - 0.045) {
        return Some(BLUE);
    }
    if letters_hit(x, y) {
        return Some(BLUE);
    }
    Some(WHITE)
}

/// The logo as straight (not premultiplied) RGBA pixels, `size`×`size`, smoothed with 4×4 samples.
pub fn logo_rgba(size: u32) -> Vec<u8> {
    let n = 4u32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..n {
                for sx in 0..n {
                    let x = (px as f32 + (sx as f32 + 0.5) / n as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / n as f32) / size as f32;
                    if let Some(c) = sample(x, y) {
                        r += c[0] as u32;
                        g += c[1] as u32;
                        b += c[2] as u32;
                        a += 1;
                    }
                }
            }
            if a == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                out.extend_from_slice(&[(r / a) as u8, (g / a) as u8, (b / a) as u8, (a * 255 / (n * n)) as u8]);
            }
        }
    }
    out
}
