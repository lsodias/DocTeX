//! Rasterizador SVG → PNG 2x/3x 100% em Rust puro via `resvg` (sem dependências externas).

use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{Options, Tree};

/// Resultado da rasterização de um SVG vetorial para PNG de reserva (fallback Word).
#[derive(Debug, Clone)]
pub struct RasterizedSvg {
    pub png_bytes: Vec<u8>,
    pub width_pt: f64,
    pub height_pt: f64,
    pub png_width_px: u32,
    pub png_height_px: u32,
}

/// Converte bytes SVG (gerados por `dvisvgm --no-fonts`) em PNG de alta resolução (`scale` >= 2.0).
pub fn rasterize_svg_to_png(svg_bytes: &[u8], scale: f32) -> Result<RasterizedSvg, String> {
    let opts = Options::default();
    let tree = Tree::from_data(svg_bytes, &opts)
        .map_err(|e| format!("falha ao analisar SVG com usvg: {e}"))?;

    let size = tree.size();
    let css_w = size.width();
    let css_h = size.height();
    if css_w <= 0.0 || css_h <= 0.0 {
        return Err("SVG possui dimensões inválidas (<= 0)".to_string());
    }

    // `usvg` normaliza dimensões para CSS px (96 DPI); convertemos de volta para pt (72 DPI)
    let width_pt = f64::from(css_w) * 72.0 / 96.0;
    let height_pt = f64::from(css_h) * 72.0 / 96.0;

    let eff_scale = scale.clamp(1.0, 6.0);
    let px_w = (css_w * eff_scale).ceil().max(1.0) as u32;
    let px_h = (css_h * eff_scale).ceil().max(1.0) as u32;

    let mut pixmap = Pixmap::new(px_w, px_h)
        .ok_or_else(|| format!("falha ao alocar pixmap PNG {px_w}x{px_h}"))?;
    // Fundo branco garante visualização limpa mesmo em temas escuros / visualizadores legados
    pixmap.fill(Color::WHITE);

    let transform = Transform::from_scale(eff_scale, eff_scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let png_bytes = pixmap
        .encode_png()
        .map_err(|e| format!("falha ao codificar PNG: {e}"))?;

    Ok(RasterizedSvg {
        png_bytes,
        width_pt,
        height_pt,
        png_width_px: px_w,
        png_height_px: px_h,
    })
}

/// Extrai dimensões `(width_pt, height_pt)` de uma imagem PNG ou JPEG assumindo 96 DPI padrão.
pub fn inspect_raster_dimensions_pt(bytes: &[u8]) -> Option<(f64, f64)> {
    // PNG: assinatura 8 bytes + IHDR length (4) + "IHDR" (4) + width (4 BE) + height (4 BE)
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return Some((f64::from(w) * 72.0 / 96.0, f64::from(h) * 72.0 / 96.0));
        }
    }

    // JPEG: procura marcador SOF0..SOF3 (0xFF 0xC0..0xC3)
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if matches!(marker, 0xC0..=0xC3) {
                let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]);
                let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]);
                if w > 0 && h > 0 {
                    return Some((f64::from(w) * 72.0 / 96.0, f64::from(h) * 72.0 / 96.0));
                }
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if seg_len < 2 {
                break;
            }
            i += 2 + seg_len;
        }
    }

    None
}
