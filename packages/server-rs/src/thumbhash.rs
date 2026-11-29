
use std::f32::consts::PI;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use image::imageops::FilterType;
use image::DynamicImage;

const MAX_ENCODED_BYTES: usize = 64;

pub fn rgba_to_thumb_hash(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    assert!(w > 0 && h > 0, "ThumbHash image dimensions must be positive");
    assert!(
        w <= 100 && h <= 100,
        "ThumbHash image dimensions must be <= 100x100"
    );
    assert!(
        rgba.len() >= w * h * 4,
        "ThumbHash RGBA buffer too small for {w}x{h}"
    );

    let mut avg_r = 0.0f32;
    let mut avg_g = 0.0f32;
    let mut avg_b = 0.0f32;
    let mut avg_a = 0.0f32;
    for pixel in rgba.chunks_exact(4).take(w * h) {
        let alpha = pixel[3] as f32 / 255.0;
        avg_r += alpha / 255.0 * pixel[0] as f32;
        avg_g += alpha / 255.0 * pixel[1] as f32;
        avg_b += alpha / 255.0 * pixel[2] as f32;
        avg_a += alpha;
    }
    if avg_a > 0.0 {
        avg_r /= avg_a;
        avg_g /= avg_a;
        avg_b /= avg_a;
    }

    let has_alpha = avg_a < (w * h) as f32;
    let l_limit = if has_alpha { 5 } else { 7 };
    let max_wh = w.max(h) as f32;
    let lx = (((l_limit * w) as f32 / max_wh).round() as usize).max(1);
    let ly = (((l_limit * h) as f32 / max_wh).round() as usize).max(1);

    let mut l = Vec::with_capacity(w * h);
    let mut p = Vec::with_capacity(w * h);
    let mut q = Vec::with_capacity(w * h);
    let mut a = Vec::with_capacity(w * h);

    for pixel in rgba.chunks_exact(4).take(w * h) {
        let alpha = pixel[3] as f32 / 255.0;
        let r = avg_r * (1.0 - alpha) + alpha / 255.0 * pixel[0] as f32;
        let g = avg_g * (1.0 - alpha) + alpha / 255.0 * pixel[1] as f32;
        let b = avg_b * (1.0 - alpha) + alpha / 255.0 * pixel[2] as f32;
        l.push((r + g + b) / 3.0);
        p.push((r + g) / 2.0 - b);
        q.push(r - g);
        a.push(alpha);
    }

    let (l_dc, l_ac, l_scale) = encode_channel(&l, w, h, lx.max(3), ly.max(3));
    let (p_dc, p_ac, p_scale) = encode_channel(&p, w, h, 3, 3);
    let (q_dc, q_ac, q_scale) = encode_channel(&q, w, h, 3, 3);
    let (a_dc, a_ac, a_scale) = if has_alpha {
        encode_channel(&a, w, h, 5, 5)
    } else {
        (1.0, Vec::new(), 1.0)
    };

    let is_landscape = w > h;
    let header24: u32 = (63.0 * l_dc.clamp(0.0, 1.0)).round() as u32
        | (((31.5 + 31.5 * p_dc.clamp(-1.0, 1.0)).round() as u32) << 6)
        | (((31.5 + 31.5 * q_dc.clamp(-1.0, 1.0)).round() as u32) << 12)
        | (((31.0 * l_scale.clamp(0.0, 1.0)).round() as u32) << 18)
        | (if has_alpha { 1 << 23 } else { 0 });
    let header16: u16 = (if is_landscape { ly } else { lx }) as u16
        | (((63.0 * p_scale.clamp(0.0, 1.0)).round() as u16) << 3)
        | (((63.0 * q_scale.clamp(0.0, 1.0)).round() as u16) << 9)
        | (if is_landscape { 1 << 15 } else { 0 });

    let mut hash = Vec::with_capacity(25);
    hash.push((header24 & 255) as u8);
    hash.push(((header24 >> 8) & 255) as u8);
    hash.push((header24 >> 16) as u8);
    hash.push((header16 & 255) as u8);
    hash.push((header16 >> 8) as u8);
    let mut is_odd = false;
    if has_alpha {
        hash.push(
            ((15.0 * a_dc.clamp(0.0, 1.0)).round() as u8)
                | (((15.0 * a_scale.clamp(0.0, 1.0)).round() as u8) << 4),
        );
    }

    let ac_slices: [&[f32]; 4] = if has_alpha {
        [&l_ac, &p_ac, &q_ac, &a_ac]
    } else {
        [&l_ac, &p_ac, &q_ac, &[]]
    };
    for ac in ac_slices {
        for &f in ac {
            let nibble = (15.0 * f.clamp(0.0, 1.0)).round() as u8;
            if is_odd {
                *hash.last_mut().unwrap() |= nibble << 4;
            } else {
                hash.push(nibble);
            }
            is_odd = !is_odd;
        }
    }
    hash
}

fn encode_channel(channel: &[f32], w: usize, h: usize, nx: usize, ny: usize) -> (f32, Vec<f32>, f32) {
    let mut dc = 0.0f32;
    let mut ac = Vec::new();
    let mut scale = 0.0f32;
    let mut fx = vec![0.0f32; w];

    for cy in 0..ny {
        let mut cx = 0;
        while cx * ny < nx * (ny - cy) {
            let mut f = 0.0f32;
            for (x, slot) in fx.iter_mut().enumerate() {
                *slot = (PI / w as f32 * cx as f32 * (x as f32 + 0.5)).cos();
            }
            for y in 0..h {
                let fy = (PI / h as f32 * cy as f32 * (y as f32 + 0.5)).cos();
                let row = &channel[y * w..(y + 1) * w];
                for x in 0..w {
                    f += row[x] * fx[x] * fy;
                }
            }
            f /= (w * h) as f32;
            if cx > 0 || cy > 0 {
                ac.push(f);
                scale = scale.max(f.abs());
            } else {
                dc = f;
            }
            cx += 1;
        }
    }
    if scale > 0.0 {
        for v in &mut ac {
            *v = 0.5 + 0.5 / scale * *v;
        }
    }
    (dc, ac, scale)
}

pub fn from_dynamic_image(img: &DynamicImage) -> Option<String> {
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let resized = if img.width() <= 100 && img.height() <= 100 {
        img.to_rgba8()
    } else {
        img.resize(100, 100, FilterType::Triangle).to_rgba8()
    };
    let (w, h) = resized.dimensions();
    if w == 0 || h == 0 || w > 100 || h > 100 {
        return None;
    }
    let hash = rgba_to_thumb_hash(w as usize, h as usize, resized.as_raw());
    Some(STANDARD.encode(hash))
}

pub fn from_image_bytes(bytes: &[u8]) -> Option<String> {
    let img = image::load_from_memory(bytes).ok()?;
    from_dynamic_image(&img)
}

pub fn sanitize_client_thumbhash(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return None;
    }
    let bytes = STANDARD.decode(trimmed).ok()?;
    if bytes.len() < 5 || bytes.len() > MAX_ENCODED_BYTES {
        return None;
    }
    if (bytes[3] & 7) == 0 {
        return None;
    }
    Some(STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn encodes_dynamic_image_and_resizes_oversized_inputs() {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(320, 180, Rgba([249, 115, 22, 255]));
        let b64 = from_dynamic_image(&DynamicImage::ImageRgba8(img)).unwrap();
        assert_eq!(sanitize_client_thumbhash(Some(&b64)), Some(b64));
    }

    #[test]
    fn rejects_invalid_client_thumbhashes() {
        assert!(sanitize_client_thumbhash(None).is_none());
        assert!(sanitize_client_thumbhash(Some("")).is_none());
        assert!(sanitize_client_thumbhash(Some("not-valid-base64!!!")).is_none());
        assert!(sanitize_client_thumbhash(Some(&STANDARD.encode([1, 2, 3]))).is_none());
        assert!(sanitize_client_thumbhash(Some(&STANDARD.encode([0u8; 80]))).is_none());
    }
}