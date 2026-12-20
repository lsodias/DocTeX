//! M04a / M04b / M06 — Figuras, imagens standalone, proporção de largura e resolução de ativos (`SVG + PNG`).

use crate::pandoc::{ConvertContext, convert_blocks, parse_attr};
use serde_json::Value;
use std::fs;
use std::path::Path;
use tex2docx_graphics::inspect_raster_dimensions_pt;
use tex2docx_ir::{Block, FigureAssets};

pub(crate) fn convert_figure(c: Option<&Value>, ctx: &mut ConvertContext<'_>) -> Option<Block> {
    // Pandoc Figure: [Attr, Caption, [Block]]
    let arr = c?.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let (id, _, _) = parse_attr(&arr[0]);
    let caption = arr[1]
        .as_array()
        .and_then(|cap| cap.get(1))
        .and_then(Value::as_array)
        .map(|bs| {
            convert_blocks(bs, ctx)
                .into_iter()
                .flat_map(|b| match b {
                    Block::Paragraph { content, .. } => content,
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    let (img_src, width_fraction) = find_first_image_info(&arr[2])?;
    let assets = resolve_figure_assets(&img_src, ctx);

    Some(Block::Figure {
        label: (!id.is_empty()).then_some(id),
        caption,
        width_fraction,
        assets,
        span: None,
    })
}

pub(crate) fn try_promote_standalone_image_para(
    inlines_arr: &[Value],
    ctx: &ConvertContext<'_>,
) -> Option<Block> {
    let non_space: Vec<&Value> = inlines_arr
        .iter()
        .filter(|n| {
            !matches!(
                n.get("t").and_then(Value::as_str),
                Some("Space" | "SoftBreak")
            )
        })
        .collect();
    if non_space.len() != 1 || non_space[0].get("t").and_then(Value::as_str) != Some("Image") {
        return None;
    }
    let (img_src, width_fraction) = find_first_image_info(non_space[0])?;
    let assets = resolve_figure_assets(&img_src, ctx);
    Some(Block::Figure {
        label: None,
        caption: None,
        width_fraction,
        assets,
        span: None,
    })
}

fn resolve_figure_assets(img_src: &str, ctx: &ConvertContext<'_>) -> FigureAssets {
    let normalized = img_src.replace('\\', "/");
    if let Some(compiled) = ctx.compiled_graphics.get(&normalized) {
        return FigureAssets {
            svg_path: Some(compiled.svg_path.to_string_lossy().to_string()),
            fallback_png_path: compiled.fallback_png_path.to_string_lossy().to_string(),
            width_pt: Some(compiled.width_pt),
            height_pt: Some(compiled.height_pt),
        };
    }

    // Resolve caminho relativo ao diretório do projeto .tex (com fallback de extensão implícita raster)
    let candidate = Path::new(img_src);
    let mut resolved = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        ctx.working_dir.join(candidate)
    };
    if !resolved.is_file() && resolved.extension().is_none() {
        for ext in ["png", "jpg", "jpeg", "svg"] {
            let mut with_ext = resolved.as_os_str().to_os_string();
            with_ext.push(".");
            with_ext.push(ext);
            let p = std::path::PathBuf::from(with_ext);
            if p.is_file() {
                resolved = p;
                break;
            }
        }
    }

    let (width_pt, height_pt) = fs::read(&resolved)
        .ok()
        .and_then(|bytes| inspect_raster_dimensions_pt(&bytes))
        .map_or((None, None), |(w, h)| (Some(w), Some(h)));

    let resolved_str = resolved.to_string_lossy().to_string();
    let resolved_lower = resolved_str.to_ascii_lowercase();
    if resolved_lower.ends_with(".svg") {
        FigureAssets {
            svg_path: Some(resolved_str.clone()),
            fallback_png_path: resolved_str,
            width_pt,
            height_pt,
        }
    } else {
        FigureAssets {
            svg_path: None,
            fallback_png_path: resolved_str,
            width_pt,
            height_pt,
        }
    }
}

/// Encontra a primeira `Image` no subárvore Pandoc AST e retorna `(src, width_fraction)`.
fn find_first_image_info(val: &Value) -> Option<(String, Option<f64>)> {
    match val {
        Value::Object(map) => {
            if map.get("t").and_then(Value::as_str) == Some("Image")
                && let Some(c_arr) = map.get("c").and_then(Value::as_array)
                && let Some(src) = c_arr
                    .get(2)
                    .and_then(Value::as_array)
                    .and_then(|t| t.first())
                    .and_then(Value::as_str)
                && !src.is_empty()
            {
                let width_frac = c_arr
                    .first()
                    .map(parse_attr)
                    .and_then(|(_, _, kvs)| parse_width_fraction(&kvs));
                return Some((src.to_string(), width_frac));
            }
            for v in map.values() {
                if let Some(found) = find_first_image_info(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_image_info),
        _ => None,
    }
}

/// Converte o atributo `width` do Pandoc AST (ex.: `"80%"`, `"0.75\\textwidth"`, `"0.9\\linewidth"`)
/// em fração normalizada `(0.05..=1.0)` de `\textwidth`.
fn parse_width_fraction(kvs: &[(String, String)]) -> Option<f64> {
    let raw = kvs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("width"))
        .map(|(_, v)| v.trim())?;

    if let Some(pct) = raw.strip_suffix('%') {
        let val = pct.trim().parse::<f64>().ok()?;
        if val > 0.0 && val <= 100.0 {
            return Some((val / 100.0).clamp(0.05, 1.0));
        }
    }

    for unit in ["\\textwidth", "\\linewidth", "\\columnwidth", "\\hsize"] {
        if let Some(prefix) = raw.strip_suffix(unit) {
            let trimmed = prefix.trim();
            let val = if trimmed.is_empty() {
                1.0
            } else {
                trimmed.parse::<f64>().ok()?
            };
            if val > 0.0 && val <= 1.0 {
                return Some(val.clamp(0.05, 1.0));
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::parse_width_fraction;

    #[test]
    fn parses_pandoc_percentage_and_tex_width_fractions() {
        assert_eq!(
            parse_width_fraction(&[("width".to_string(), "80%".to_string())]),
            Some(0.8)
        );
        assert_eq!(
            parse_width_fraction(&[("width".to_string(), "0.75\\textwidth".to_string())]),
            Some(0.75)
        );
        assert_eq!(
            parse_width_fraction(&[("width".to_string(), "\\linewidth".to_string())]),
            Some(1.0)
        );
        assert_eq!(
            parse_width_fraction(&[("width".to_string(), "5cm".to_string())]),
            None
        );
    }
}
