//! M04a / M04b / M06 — Emissão DrawingML de figuras (`asvg:svgBlip` + fallback PNG) e legendas.

use crate::document_xml::{EmitState, emit_inlines, emit_simple_paragraph};
use crate::elements::fields::{emit_bookmarked_seq_field, emit_text_run};
use std::fs;
use std::path::Path;
use tex2docx_ir::{Diagnostic, DiagnosticSeverity, FigureAssets, Inline, TextMark};

/// 1 twip = 635 EMUs; 1 pt = 12700 EMUs.
const EMU_PER_TWIP: u64 = 635;
const EMU_PER_PT: f64 = 12_700.0;

/// Emite uma figura em DrawingML com `asvg:svgBlip` (vetor SVG) + fallback PNG 2x obrigatório,
/// seguida de legenda com `SEQ Figure \* ARABIC` + Bookmark.
pub(crate) fn emit_figure_block(
    state: &mut EmitState<'_>,
    label: Option<&str>,
    caption: Option<&[Inline]>,
    width_fraction: Option<f64>,
    assets: &FigureAssets,
    out: &mut String,
) {
    let fallback_path = Path::new(&assets.fallback_png_path);
    let fallback_bytes = fs::read(fallback_path).ok();

    if let Some(png_bytes) = fallback_bytes {
        let ext = fallback_path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg"))
            .unwrap_or_else(|| "png".to_string());
        let png_rid = state.alloc_media(&ext, png_bytes);

        let svg_rid = assets
            .svg_path
            .as_deref()
            .and_then(|p| fs::read(p).ok())
            .map(|svg_bytes| state.alloc_media("svg", svg_bytes));

        let (cx, cy) = compute_drawing_emus(assets, width_fraction, state.content_width_twips);
        let doc_pr_id = state.alloc_doc_pr_id();

        let blip_xml = if let Some(s_rid) = svg_rid {
            format!(
                r#"<a:blip r:embed="{png_rid}"><a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip r:embed="{s_rid}"/></a:ext></a:extLst></a:blip>"#
            )
        } else {
            format!(r#"<a:blip r:embed="{png_rid}"/>"#)
        };

        out.push_str(
            r#"<w:p><w:pPr><w:jc w:val="center"/><w:keepNext/><w:spacing w:before="320" w:after="0"/></w:pPr><w:r><w:drawing>"#,
        );
        out.push_str(&format!(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">
  <wp:extent cx="{cx}" cy="{cy}"/>
  <wp:effectExtent l="0" t="0" r="0" b="0"/>
  <wp:docPr id="{doc_pr_id}" name="Picture {doc_pr_id}"/>
  <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr>
  <a:graphic>
    <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
      <pic:pic>
        <pic:nvPicPr>
          <pic:cNvPr id="{doc_pr_id}" name="Picture {doc_pr_id}"/>
          <pic:cNvPicPr/>
        </pic:nvPicPr>
        <pic:blipFill>
          {blip_xml}
          <a:stretch><a:fillRect/></a:stretch>
        </pic:blipFill>
        <pic:spPr>
          <a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </pic:spPr>
      </pic:pic>
    </a:graphicData>
  </a:graphic>
</wp:inline>"#
        ));
        out.push_str("</w:drawing></w:r></w:p>\n");
    } else {
        state.diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "EMIT001".to_string(),
            message: format!(
                "Arquivo de imagem não encontrado ao emitir .docx: '{}'",
                assets.fallback_png_path
            ),
            suggestion: Some(
                "Verifique se o caminho da figura existe em relação ao arquivo .tex principal."
                    .to_string(),
            ),
            span: None,
        });
        emit_simple_paragraph(
            state,
            Some("Caption"),
            None,
            None,
            None,
            &[Inline::Text {
                text: format!("[Imagem ausente: {}]", assets.fallback_png_path),
                marks: vec![TextMark::Italic],
                color: None,
            }],
            out,
        );
    }

    // Legenda da figura abaixo da imagem com SEQ Figure + Bookmark (usando \figurename real do TeX!)
    if caption.is_some() || label.is_some() {
        let cached = label
            .and_then(|l| state.doc.labels.get(l))
            .map(|e| e.resolved_number.as_str())
            .unwrap_or("1");
        let bold_caption_prefix = !state.latex_faithful;
        let prefix_marks: &[TextMark] = if bold_caption_prefix {
            &[TextMark::Bold]
        } else {
            &[]
        };
        let fig_word = format!("{} ", state.figure_label);
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Caption"/><w:spacing w:before="220" w:after="360"/></w:pPr>"#,
        );
        emit_text_run(&fig_word, prefix_marks, out);
        emit_bookmarked_seq_field(state, label, "Figure", cached, bold_caption_prefix, out);
        if let Some(cap) = caption {
            emit_text_run(": ", prefix_marks, out);
            emit_inlines(state, cap, out);
        }
        out.push_str("</w:p>\n");
    }
    state.last_block_was_float = true;
}

fn compute_drawing_emus(
    assets: &FigureAssets,
    width_fraction: Option<f64>,
    content_width_twips: u32,
) -> (u64, u64) {
    let max_width_emu = u64::from(content_width_twips) * EMU_PER_TWIP;
    let raw_w = assets.width_pt.unwrap_or(320.0).max(16.0);
    let raw_h = assets.height_pt.unwrap_or(200.0).max(16.0);
    let aspect = raw_h / raw_w;

    let mut cx = if let Some(frac) = width_fraction {
        (max_width_emu as f64 * frac.clamp(0.05, 1.0)).round() as u64
    } else {
        (raw_w * EMU_PER_PT).round() as u64
    };

    if cx > max_width_emu {
        cx = max_width_emu;
    }
    let cy = ((cx as f64) * aspect).round().max(12_700.0) as u64;
    (cx, cy)
}
