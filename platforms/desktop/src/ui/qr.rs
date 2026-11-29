use gpui::{canvas, div, fill, point, prelude::*, px, size, AnyElement, Bounds, Hsla,};
use qrcode::{Color, EcLevel, QrCode};

pub fn render_qr_matrix(data: &str, module_px: f32, dark: Hsla, light: Hsla) -> AnyElement {
    let code = match QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M)
        .or_else(|_| QrCode::new(data.as_bytes()))
    {
        Ok(c) => c,
        Err(_) => {
            return div()
                .size(px(160.0))
                .bg(light)
                .border_1()
                .border_color(dark)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .text_color(dark)
                .child("QR unavailable")
                .into_any_element();
        }
    };

    let width = code.width();
    let colors = code.into_colors();
    let quiet: usize = 4;
    let total_modules = width + quiet * 2;
    let module_px = module_px.max(1.0);
    let total_px = total_modules as f32 * module_px;

    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for y in 0..width {
        let mut x = 0;
        while x < width {
            if colors[y * width + x] == Color::Dark {
                let start = x;
                while x < width && colors[y * width + x] == Color::Dark {
                    x += 1;
                }
                runs.push((start + quiet, y + quiet, x - start));
            } else {
                x += 1;
            }
        }
    }

    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window.paint_quad(fill(bounds, light));
            let cell_w = bounds.size.width / (total_modules as f32);
            let cell_h = bounds.size.height / (total_modules as f32);
            for &(x, y, len) in &runs {
                let rect = Bounds {
                    origin: point(
                        bounds.origin.x + cell_w * (x as f32),
                        bounds.origin.y + cell_h * (y as f32),
                    ),
                    size: size(cell_w * (len as f32), cell_h),
                };
                window.paint_quad(fill(rect, dark));
            }
        },
    )
    .w(px(total_px))
    .h(px(total_px))
    .flex_shrink_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_orangchat_login_uri_into_qr_matrix() {
        let uri = "orangchat://login?token=0123456789abcdef0123456789abcdef";
        let code = QrCode::with_error_correction_level(uri.as_bytes(), EcLevel::M)
            .expect("QR should encode login URI");
        assert!(code.width() >= 21);
        let colors = code.into_colors();
        assert!(colors.contains(&Color::Dark));
        assert!(colors.contains(&Color::Light));
    }
}