#![allow(dead_code)]
use std::f32::consts::PI;
use std::sync::Arc;
use gpui::RenderImage;

pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;

    for byte in input.bytes() {
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

pub fn thumb_hash_to_approximate_aspect_ratio(hash: &[u8]) -> Option<f32> {
    if hash.len() < 5 {
        return None;
    }
    let header = hash[3];
    let has_alpha = (hash[2] & 0x80) != 0;
    let is_landscape = (hash[4] & 0x80) != 0;
    let lx = if is_landscape {
        if has_alpha { 5 } else { 7 }
    } else {
        (header & 7) as usize
    };
    let ly = if is_landscape {
        (header & 7) as usize
    } else if has_alpha {
        5
    } else {
        7
    };
    if lx == 0 || ly == 0 {
        return None;
    }
    Some(lx as f32 / ly as f32)
}

pub fn thumb_hash_to_rgba(hash: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if hash.len() < 5 {
        return None;
    }

    // read the constants
    let header24 = (hash[0] as u32) | ((hash[1] as u32) << 8) | ((hash[2] as u32) << 16);
    let header16 = (hash[3] as u16) | ((hash[4] as u16) << 8);
    let l_dc = (header24 & 63) as f32 / 63.0;
    let p_dc = ((header24 >> 6) & 63) as f32 / 31.5 - 1.0;
    let q_dc = ((header24 >> 12) & 63) as f32 / 31.5 - 1.0;
    let l_scale = ((header24 >> 18) & 31) as f32 / 31.0;
    let has_alpha = (header24 >> 23) != 0;
    let p_scale = ((header16 >> 3) & 63) as f32 / 63.0;
    let q_scale = ((header16 >> 9) & 63) as f32 / 63.0;
    let is_landscape = (header16 >> 15) != 0;
    let lx = (if is_landscape {
        if has_alpha { 5 } else { 7 }
    } else {
        (header16 & 7) as usize
    })
    .max(3);
    let ly = (if is_landscape {
        (header16 & 7) as usize
    } else if has_alpha {
        5
    } else {
        7
    })
    .max(3);

    let (a_dc, a_scale) = if has_alpha {
        if hash.len() < 6 {
            return None;
        }
        (
            (hash[5] & 15) as f32 / 15.0,
            (hash[5] >> 4) as f32 / 15.0,
        )
    } else {
        (1.0, 1.0)
    };

    let ac_start = if has_alpha { 6 } else { 5 };
    let mut ac_index = 0usize;
    let mut decode_channel = |nx: usize, ny: usize, scale: f32| -> Vec<f32> {
        let mut ac = Vec::new();
        for cy in 0..ny {
            let mut cx = if cy > 0 { 0 } else { 1 };
            while cx * ny < nx * (ny - cy) {
                let byte_idx = ac_start + (ac_index >> 1);
                let nibble = if byte_idx < hash.len() {
                    ((hash[byte_idx] >> ((ac_index & 1) << 2)) & 15) as f32
                } else {
                    7.5
                };
                ac.push((nibble / 7.5 - 1.0) * scale);
                ac_index += 1;
                cx += 1;
            }
        }
        ac
    };

    let l_ac = decode_channel(lx, ly, l_scale);
    let p_ac = decode_channel(3, 3, p_scale * 1.25);
    let q_ac = decode_channel(3, 3, q_scale * 1.25);
    let a_ac = if has_alpha {
        decode_channel(5, 5, a_scale)
    } else {
        Vec::new()
    };

    let ratio = thumb_hash_to_approximate_aspect_ratio(hash)?;
    let w = (if ratio > 1.0 { 32.0 } else { 32.0 * ratio }).round().max(1.0) as usize;
    let h = (if ratio > 1.0 { 32.0 / ratio } else { 32.0 }).round().max(1.0) as usize;

    let mut rgba = vec![0u8; w * h * 4];
    let mut fx = [0.0f32; 7];
    let mut fy = [0.0f32; 7];
    let max_x = lx.max(if has_alpha { 5 } else { 3 });
    let max_y = ly.max(if has_alpha { 5 } else { 3 });

    for y in 0..h {
        let py = (y as f32 + 0.5) / h as f32;
        for cy in 0..max_y {
            fy[cy] = (PI * py * cy as f32).cos();
        }
        for x in 0..w {
            let px = (x as f32 + 0.5) / w as f32;
            for cx in 0..max_x {
                fx[cx] = (PI * px * cx as f32).cos();
            }

            let mut l = l_dc;
            let mut p = p_dc;
            let mut q = q_dc;
            let mut a = a_dc;

            // l
            let mut j = 0usize;
            for cy in 0..ly {
                let fy2 = fy[cy] * 2.0;
                let mut cx = if cy > 0 { 0 } else { 1 };
                while cx * ly < lx * (ly - cy) {
                    l += l_ac[j] * fx[cx] * fy2;
                    j += 1;
                    cx += 1;
                }
            }

            // p and q
            let mut j = 0usize;
            for cy in 0..3 {
                let fy2 = fy[cy] * 2.0;
                let mut cx = if cy > 0 { 0 } else { 1 };
                while cx < 3 - cy {
                    let f = fx[cx] * fy2;
                    p += p_ac[j] * f;
                    q += q_ac[j] * f;
                    j += 1;
                    cx += 1;
                }
            }

            // a
            if has_alpha {
                let mut j = 0usize;
                for cy in 0..5 {
                    let fy2 = fy[cy] * 2.0;
                    let mut cx = if cy > 0 { 0 } else { 1 };
                    while cx < 5 - cy {
                        a += a_ac[j] * fx[cx] * fy2;
                        j += 1;
                        cx += 1;
                    }
                }
            }

            // convert to rgb
            let b = l - 2.0 / 3.0 * p;
            let r = (3.0 * l - b + q) / 2.0;
            let g = r - q;

            let idx = (y * w + x) * 4;
            rgba[idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[idx + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    Some((w as u32, h as u32, rgba))
}

pub fn decode_base64_to_rgba(b64: &str) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = decode_base64(b64.trim())?;
    thumb_hash_to_rgba(&bytes)
}

pub fn decode_base64_to_render_image(b64: &str) -> Option<Arc<RenderImage>> {
    let (w, h, mut pixels) = decode_base64_to_rgba(b64)?;
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(w, h, pixels)?;
    let frame = image::Frame::new(img);
    Some(Arc::new(RenderImage::new(vec![frame])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_standard_and_unpadded_base64() {
        assert_eq!(decode_base64("SGVsbG8=").as_deref(), Some(b"Hello".as_slice()));
        assert_eq!(decode_base64("SGVsbG8").as_deref(), Some(b"Hello".as_slice()));
        assert!(decode_base64("!!!invalid!!!").is_none());
    }

    #[test]
    fn decodes_thumbhash_to_rgba_and_render_image() {
        let sample_b64 = "1QcSHQRnh493V4dIh4eXh1h4kJUI";
        let (w, h, rgba) = decode_base64_to_rgba(sample_b64).expect("should decode thumbhash");
        assert!(w > 0 && w <= 32);
        assert!(h > 0 && h <= 32);
        assert_eq!(rgba.len(), (w * h * 4) as usize);

        let render_img =
            decode_base64_to_render_image(sample_b64).expect("should build RenderImage");
        let sz = render_img.size(0);
        assert_eq!(sz.width.0 as u32, w);
        assert_eq!(sz.height.0 as u32, h);
    }
}