//! M13 — Emissão OOXML de caixas de destaque e contentores (`tcolorbox`, `mdframed`, `framed`, `\fbox`).
//!
//! Serializa [`Block::Callout`] como uma tabela OOXML de coluna única com borda configurável
//! (`frame_color`), sombreamento (`bg_color`), barra de título opcional com contraste automático
//! e suporte irrestrito a blocos aninhados (parágrafos, listas, matemática OMML, notas de rodapé).

use crate::document_xml::{EmitState, emit_block, emit_inlines};
use crate::parts::xml_escape;
use tex2docx_ir::{Block, Inline, TextMark};

pub(crate) fn emit_callout_block(
    state: &mut EmitState<'_>,
    title: Option<&[Inline]>,
    frame_color: Option<&str>,
    bg_color: Option<&str>,
    label: Option<&str>,
    body: &[Block],
    out: &mut String,
) {
    state.last_block_was_float = false;
    state.last_block_was_page_break = false;
    state.has_emitted_content_before = true;

    let frame_hex = frame_color.unwrap_or("4A5568");
    let bg_hex = bg_color.unwrap_or("F7FAFC");
    let width_twips = state.content_width_twips;

    // Espaçamento sutil acima da caixa para separar visualmente do texto anterior
    out.push_str(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="120" w:lineRule="exact"/></w:pPr></w:p>
"#,
    );

    out.push_str("<w:tbl>\n");
    out.push_str(&format!(
        r#"<w:tblPr>
  <w:tblW w:w="{width_twips}" w:type="dxa"/>
  <w:jc w:val="center"/>
  <w:tblBorders>
    <w:top w:val="single" w:sz="8" w:space="0" w:color="{frame_hex}"/>
    <w:left w:val="single" w:sz="8" w:space="0" w:color="{frame_hex}"/>
    <w:bottom w:val="single" w:sz="8" w:space="0" w:color="{frame_hex}"/>
    <w:right w:val="single" w:sz="8" w:space="0" w:color="{frame_hex}"/>
    <w:insideH w:val="single" w:sz="6" w:space="0" w:color="{frame_hex}"/>
    <w:insideV w:val="none"/>
  </w:tblBorders>
  <w:tblLayout w:type="fixed"/>
  <w:tblCellMar>
    <w:top w:w="110" w:type="dxa"/>
    <w:left w:w="160" w:type="dxa"/>
    <w:bottom w:w="110" w:type="dxa"/>
    <w:right w:w="160" w:type="dxa"/>
  </w:tblCellMar>
</w:tblPr>
<w:tblGrid><w:gridCol w:w="{width_twips}"/></w:tblGrid>
"#
    ));

    let mut label_emitted = false;

    // Linha opcional de barra de título (estilo `tcolorbox` / `mdframed`)
    if let Some(title_inlines) = title
        && !title_inlines.is_empty()
    {
        let title_text_hex = if is_light_hex_color(frame_hex) {
            "1A202C"
        } else {
            "FFFFFF"
        };
        out.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc>");
        out.push_str(&format!(
            r#"<w:tcPr><w:tcW w:w="{width_twips}" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="{frame_hex}"/><w:tcMar><w:top w:w="80" w:type="dxa"/><w:bottom w:w="80" w:type="dxa"/></w:tcMar></w:tcPr>"#
        ));
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:keepNext/><w:spacing w:before="0" w:after="0"/><w:ind w:left="0" w:firstLine="0"/></w:pPr>"#,
        );
        if let Some(lbl) = label {
            let bm_num = state.alloc_bookmark_num();
            let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
            out.push_str(&format!(
                r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
            ));
            emit_callout_title_inlines(state, title_inlines, title_text_hex, out);
            out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/>"#));
            label_emitted = true;
        } else {
            emit_callout_title_inlines(state, title_inlines, title_text_hex, out);
        }
        out.push_str("</w:p></w:tc></w:tr>\n");
    }

    // Linha principal com o corpo da caixa
    out.push_str("<w:tr><w:tc>");
    out.push_str(&format!(
        r#"<w:tcPr><w:tcW w:w="{width_twips}" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="{bg_hex}"/></w:tcPr>"#
    ));

    let prev_content_width = state.content_width_twips;
    let prev_suppress = state.suppress_next_parindent;
    state.content_width_twips = width_twips.saturating_sub(320).max(1440);
    state.suppress_next_parindent = true;

    let mut cell_xml = String::new();
    if let Some(lbl) = label
        && !label_emitted
    {
        let bm_num = state.alloc_bookmark_num();
        let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
        cell_xml.push_str(&format!(
            r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/><w:bookmarkEnd w:id="{bm_num}"/>"#
        ));
    }

    for block in body {
        emit_block(state, block, None, &mut cell_xml);
    }

    // Invariante ECMA-376: toda `<w:tc>` precisa encerrar com `<w:p>`
    if cell_xml.is_empty() || !cell_xml.trim_end().ends_with("</w:p>") {
        cell_xml.push_str("<w:p/>");
    }

    state.content_width_twips = prev_content_width;
    state.suppress_next_parindent = prev_suppress;

    out.push_str(&cell_xml);
    out.push_str("</w:tc></w:tr>\n");
    out.push_str("</w:tbl>\n");

    // Espaçamento sutil abaixo da caixa
    out.push_str(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="120" w:lineRule="exact"/></w:pPr></w:p>
"#,
    );
    state.suppress_next_parindent = false;
}

fn emit_callout_title_inlines(
    state: &mut EmitState<'_>,
    inlines: &[Inline],
    default_color_hex: &str,
    out: &mut String,
) {
    let styled: Vec<Inline> = inlines
        .iter()
        .map(|inl| match inl {
            Inline::Text { text, marks, color } => {
                let mut next_marks = marks.clone();
                if !next_marks.contains(&TextMark::Bold) {
                    next_marks.push(TextMark::Bold);
                }
                Inline::Text {
                    text: text.clone(),
                    marks: next_marks,
                    color: color
                        .clone()
                        .or_else(|| Some(default_color_hex.to_string())),
                }
            }
            other => other.clone(),
        })
        .collect();
    emit_inlines(state, &styled, out);
}

fn is_light_hex_color(hex: &str) -> bool {
    if hex.len() != 6 {
        return false;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(64);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(64);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(64);
    // Luminância relativa aproximada (BT.601)
    let luma = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
    luma >= 170.0
}
