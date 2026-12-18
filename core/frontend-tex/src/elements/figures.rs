//! M04a / M04b / M06 — Figuras, imagens standalone e resolução de ativos (`SVG + PNG`).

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

    let img_src = find_first_image_src(&arr[2])?;
    let assets = resolve_figure_assets(&img_src, ctx);

    Some(Block::Figure {
        label: (!id.is_empty()).then_some(id),
        caption,
        width_fraction: None,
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
    let img_src = find_first_image_src(non_space[0])?;
    let assets = resolve_figure_assets(&img_src, ctx);
    Some(Block::Figure {
        label: None,
        caption: None,
        width_fraction: None,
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

    // Resolve caminho relativo ao diretório do projeto .tex
    let candidate = Path::new(img_src);
    let resolved = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        ctx.working_dir.join(candidate)
    };
    let (width_pt, height_pt) = fs::read(&resolved)
        .ok()
        .and_then(|bytes| inspect_raster_dimensions_pt(&bytes))
        .map_or((None, None), |(w, h)| (Some(w), Some(h)));

    let resolved_str = resolved.to_string_lossy().to_string();
    if normalized.ends_with(".svg") {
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

fn find_first_image_src(val: &Value) -> Option<String> {
    match val {
        Value::Object(map) => {
            if map.get("t").and_then(Value::as_str) == Some("Image")
                && let Some(src) = map
                    .get("c")
                    .and_then(Value::as_array)
                    .and_then(|a| a.get(2))
                    .and_then(Value::as_array)
                    .and_then(|t| t.first())
                    .and_then(Value::as_str)
                && !src.is_empty()
            {
                return Some(src.to_string());
            }
            for v in map.values() {
                if let Some(found) = find_first_image_src(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_image_src),
        _ => None,
    }
}
