use std::f32::consts::PI;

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

    let mut l = Vec::with_capacity(w * h); // luminance
    let mut p = Vec::with_capacity(w * h); // yellow blue
    let mut q = Vec::with_capacity(w * h); // red green
    let mut a = Vec::with_capacity(w * h); // alpha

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

    // write the constants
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

pub fn thumb_hash_to_approximate_aspect_ratio(hash: &[u8]) -> Option<f32> {
    if hash.len() < 5 {
        return None;
    }
    let header = hash[3];
    let has_alpha = (hash[2] & 0x80) != 0;
    let is_landscape = (hash[4] & 0x80) != 0;
    let lx = if is_landscape {
        if has_alpha {
            5
        } else {
            7
        }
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

pub fn thumb_hash_to_rgba(hash: &[u8]) -> Result<(usize, usize, Vec<u8>), &'static str> {
    if hash.len() < 5 {
        return Err("thumbhash too short");
    }

    // read the constants
    let header24 = hash[0] as u32 | ((hash[1] as u32) << 8) | ((hash[2] as u32) << 16);
    let header16 = hash[3] as u16 | ((hash[4] as u16) << 8);
    let l_dc = (header24 & 63) as f32 / 63.0;
    let p_dc = ((header24 >> 6) & 63) as f32 / 31.5 - 1.0;
    let q_dc = ((header24 >> 12) & 63) as f32 / 31.5 - 1.0;
    let l_scale = ((header24 >> 18) & 31) as f32 / 31.0;
    let has_alpha = (header24 >> 23) != 0;
    let p_scale = ((header16 >> 3) & 63) as f32 / 63.0;
    let q_scale = ((header16 >> 9) & 63) as f32 / 63.0;
    let is_landscape = (header16 >> 15) != 0;
    let lx = (if is_landscape {
        if has_alpha {
            5
        } else {
            7
        }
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
            return Err("thumbhash missing alpha header");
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
    let mut decode_channel = |nx: usize, ny: usize, scale: f32| -> Result<Vec<f32>, &'static str> {
        let mut ac = Vec::new();
        for cy in 0..ny {
            let mut cx = if cy > 0 { 0 } else { 1 };
            while cx * ny < nx * (ny - cy) {
                let byte_idx = ac_start + (ac_index >> 1);
                let byte = *hash.get(byte_idx).ok_or("thumbhash truncated")?;
                let nibble = (byte >> ((ac_index & 1) << 2)) & 15;
                ac.push((nibble as f32 / 7.5 - 1.0) * scale);
                ac_index += 1;
                cx += 1;
            }
        }
        Ok(ac)
    };

    let l_ac = decode_channel(lx, ly, l_scale)?;
    let p_ac = decode_channel(3, 3, p_scale * 1.25)?;
    let q_ac = decode_channel(3, 3, q_scale * 1.25)?;
    let a_ac = if has_alpha {
        decode_channel(5, 5, a_scale)?
    } else {
        Vec::new()
    };

    let ratio =
        thumb_hash_to_approximate_aspect_ratio(hash).ok_or("invalid thumbhash aspect ratio")?;
    let w = ((if ratio > 1.0 { 32.0 } else { 32.0 * ratio }).round() as usize).max(1);
    let h = ((if ratio > 1.0 { 32.0 / ratio } else { 32.0 }).round() as usize).max(1);
    let mut rgba = vec![0u8; w * h * 4];
    let cx_stop = lx.max(if has_alpha { 5 } else { 3 });
    let cy_stop = ly.max(if has_alpha { 5 } else { 3 });
    let mut fx = vec![0.0f32; cx_stop];
    let mut fy = vec![0.0f32; cy_stop];

    let mut i = 0;
    for y in 0..h {
        for (cy, slot) in fy.iter_mut().enumerate() {
            *slot = (PI / h as f32 * (y as f32 + 0.5) * cy as f32).cos();
        }
        for x in 0..w {
            let mut l = l_dc;
            let mut p = p_dc;
            let mut q = q_dc;
            let mut a = a_dc;

            for (cx, slot) in fx.iter_mut().enumerate() {
                *slot = (PI / w as f32 * (x as f32 + 0.5) * cx as f32).cos();
            }

            // decode l
            let mut j = 0;
            for cy in 0..ly {
                let fy2 = fy[cy] * 2.0;
                let mut cx = if cy > 0 { 0 } else { 1 };
                while cx * ly < lx * (ly - cy) {
                    l += l_ac[j] * fx[cx] * fy2;
                    j += 1;
                    cx += 1;
                }
            }

            let mut j = 0;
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

            // decode a
            if has_alpha {
                let mut j = 0;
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
            rgba[i] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            i += 4;
        }
    }

    Ok((w, h, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_orange_round_trip() {
        let w = 16;
        let h = 16;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&[249, 115, 22, 255]);
        }
        let hash = rgba_to_thumb_hash(w, h, &rgba);
        assert!(hash.len() >= 15 && hash.len() <= 35, "len={}", hash.len());
        let ratio = thumb_hash_to_approximate_aspect_ratio(&hash).unwrap();
        assert!((ratio - 1.0).abs() < 0.01);

        let (dw, dh, out) = thumb_hash_to_rgba(&hash).unwrap();
        assert_eq!(dw, 32);
        assert_eq!(dh, 32);
        assert_eq!(out.len(), dw * dh * 4);
        let center = (dh / 2 * dw + dw / 2) * 4;
        assert!((out[center] as i32 - 249).abs() <= 10, "r={}", out[center]);
        assert!((out[center + 1] as i32 - 115).abs() <= 10, "g={}", out[center + 1]);
        assert!((out[center + 2] as i32 - 22).abs() <= 10, "b={}", out[center + 2]);
        assert_eq!(out[center + 3], 255);
    }

    #[test]
    fn landscape_and_portrait_aspect_ratios() {
        let mut landscape = vec![0u8; 64 * 32 * 4];
        for px in landscape.chunks_exact_mut(4) {
            px.copy_from_slice(&[40, 120, 200, 255]);
        }
        let lh = rgba_to_thumb_hash(64, 32, &landscape);
        let lr = thumb_hash_to_approximate_aspect_ratio(&lh).unwrap();
        assert!(lr > 1.5, "expected landscape ratio > 1.5, got {lr}");
        let (lw, lhh, _) = thumb_hash_to_rgba(&lh).unwrap();
        assert!(lw > lhh);

        let mut portrait = vec![0u8; 32 * 64 * 4];
        for px in portrait.chunks_exact_mut(4) {
            px.copy_from_slice(&[200, 60, 80, 255]);
        }
        let ph = rgba_to_thumb_hash(32, 64, &portrait);
        let pr = thumb_hash_to_approximate_aspect_ratio(&ph).unwrap();
        assert!(pr < 0.7, "expected portrait ratio < 0.7, got {pr}");
        let (pw, phh, _) = thumb_hash_to_rgba(&ph).unwrap();
        assert!(phh > pw);
    }

    #[test]
    fn alpha_channel_round_trip() {
        let w = 20;
        let h = 20;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let alpha = if x < w / 2 && y < h / 2 { 0 } else { 255 };
                rgba.extend_from_slice(&[50, 200, 100, alpha]);
            }
        }
        let hash = rgba_to_thumb_hash(w, h, &rgba);
        assert_ne!(hash[2] & 0x80, 0, "has_alpha bit should be set");
        let (dw, dh, out) = thumb_hash_to_rgba(&hash).unwrap();
        let top_left_a = out[3];
        let bottom_right_a = out[((dh - 1) * dw + (dw - 1)) * 4 + 3];
        assert!(bottom_right_a > top_left_a);
    }

    #[test]
    fn rejects_malformed_hashes() {
        assert!(thumb_hash_to_approximate_aspect_ratio(&[]).is_none());
        assert!(thumb_hash_to_approximate_aspect_ratio(&[0, 1, 2, 3]).is_none());
        assert!(thumb_hash_to_rgba(&[0, 1, 2]).is_err());
        assert!(thumb_hash_to_rgba(&[0, 0, 0, 7, 0]).is_err());
    }
}