//! M13 — Emissão OOXML de caixas de destaque e contentores (`tcolorbox`, `mdframed`, `framed`, `\fbox`).
//!
//! Serializa [`Block::Callout`] como uma tabela OOXML de coluna única com borda configurável
//! (`frame_color`), sombreamento (`bg_color`), barra de título opcional com contraste automático,
//! notas de rodapé internas estilo `minipage`/`tcolorbox` (letras sobrescritas `a`, `b`, ... +
//! régua separadora interna) e ajuste compacto (`autofit`) para caixas `\fbox`.

use crate::document_xml::{EmitState, emit_block, emit_inlines};
use crate::parts::xml_escape;
use tex2docx_ir::{Block, Inline, TextMark};

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_callout_block(
    state: &mut EmitState<'_>,
    title: Option<&[Inline]>,
    frame_color: Option<&str>,
    bg_color: Option<&str>,
    label: Option<&str>,
    compact: bool,
    body: &[Block],
    out: &mut String,
) {
    let preceded_by_spacing = state.last_block_was_callout
        || state.suppress_next_parindent
        || !state.has_emitted_content_before;
    state.last_block_was_float = false;
    state.last_block_was_page_break = false;
    state.has_emitted_content_before = true;

    let frame_hex = frame_color.unwrap_or(if compact { "333333" } else { "4A5568" });
    let bg_hex = bg_color.unwrap_or(if compact { "FFFFFF" } else { "F7FAFC" });
    let width_twips = state.content_width_twips;

    // Só emite espaçador antes da caixa quando o bloco anterior não fornece espaçamento próprio
    // (evita vão duplicado logo após títulos `Heading*` ou entre duas caixas consecutivas).
    if !preceded_by_spacing {
        out.push_str(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="140" w:lineRule="exact"/></w:pPr></w:p>
"#,
        );
    }

    out.push_str("<w:tbl>\n");
    if compact {
        let tbl_ind = if state.latex_faithful && !state.suppress_next_parindent {
            state.parindent_twips
        } else {
            0
        };
        out.push_str(&format!(
            r#"<w:tblPr>
  <w:tblW w:w="0" w:type="auto"/>
  <w:jc w:val="left"/>
  <w:tblInd w:w="{tbl_ind}" w:type="dxa"/>
  <w:tblBorders>
    <w:top w:val="single" w:sz="4" w:space="0" w:color="{frame_hex}"/>
    <w:left w:val="single" w:sz="4" w:space="0" w:color="{frame_hex}"/>
    <w:bottom w:val="single" w:sz="4" w:space="0" w:color="{frame_hex}"/>
    <w:right w:val="single" w:sz="4" w:space="0" w:color="{frame_hex}"/>
    <w:insideH w:val="none"/>
    <w:insideV w:val="none"/>
  </w:tblBorders>
  <w:tblLayout w:type="autofit"/>
  <w:tblCellMar>
    <w:top w:w="35" w:type="dxa"/>
    <w:left w:w="75" w:type="dxa"/>
    <w:bottom w:w="35" w:type="dxa"/>
    <w:right w:w="75" w:type="dxa"/>
  </w:tblCellMar>
</w:tblPr>
<w:tblGrid><w:gridCol w:w="1440"/></w:tblGrid>
"#
        ));
    } else {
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
    <w:top w:w="85" w:type="dxa"/>
    <w:left w:w="160" w:type="dxa"/>
    <w:bottom w:w="85" w:type="dxa"/>
    <w:right w:w="160" w:type="dxa"/>
  </w:tblCellMar>
</w:tblPr>
<w:tblGrid><w:gridCol w:w="{width_twips}"/></w:tblGrid>
"#
        ));
    }

    let mut label_emitted = false;

    // Linha opcional de barra de título (estilo `tcolorbox` / `mdframed`)
    if !compact
        && let Some(title_inlines) = title
        && !title_inlines.is_empty()
    {
        let title_text_hex = if is_light_hex_color(frame_hex) {
            "1A202C"
        } else {
            "FFFFFF"
        };
        out.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc>");
        out.push_str(&format!(
            r#"<w:tcPr><w:tcW w:w="{width_twips}" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="{frame_hex}"/><w:tcMar><w:top w:w="45" w:type="dxa"/><w:bottom w:w="45" w:type="dxa"/></w:tcMar><w:vAlign w:val="center"/></w:tcPr>"#
        ));
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:keepNext/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="0" w:firstLine="0"/></w:pPr>"#,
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
    if compact {
        out.push_str(&format!(
            r#"<w:tcPr><w:tcW w:w="0" w:type="auto"/><w:shd w:val="clear" w:color="auto" w:fill="{bg_hex}"/><w:vAlign w:val="center"/></w:tcPr>"#
        ));
    } else {
        out.push_str(&format!(
            r#"<w:tcPr><w:tcW w:w="{width_twips}" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="{bg_hex}"/></w:tcPr>"#
        ));
    }

    let prev_content_width = state.content_width_twips;
    let prev_suppress = state.suppress_next_parindent;
    let inner_width = width_twips.saturating_sub(320).max(1440);
    state.content_width_twips = inner_width;
    state.suppress_next_parindent = true;
    state.last_block_was_callout = false;

    // No LaTeX (`tcolorbox` = `minipage`), `\footnote{...}` é renderizado no rodapé interno da própria caixa
    // com marcadores alfabéticos sobrescritos (`a`, `b`, `c`...) e linha divisória curta.
    let mut internal_footnotes: Vec<Vec<Block>> = Vec::new();
    let rewritten_body: Vec<Block> = body
        .iter()
        .map(|b| extract_callout_footnotes_from_block(b, &mut internal_footnotes))
        .collect();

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

    if compact
        && rewritten_body.len() == 1
        && let Block::Paragraph { content, .. } = &rewritten_body[0]
    {
        cell_xml.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="left"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="0" w:firstLine="0"/></w:pPr>"#,
        );
        emit_inlines(state, content, &mut cell_xml);
        cell_xml.push_str("</w:p>\n");
    } else {
        for block in &rewritten_body {
            emit_block(state, block, None, &mut cell_xml);
        }
    }

    if !internal_footnotes.is_empty() {
        emit_callout_internal_footnotes(state, &internal_footnotes, inner_width, &mut cell_xml);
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

    // Espaçamento único abaixo da caixa (separa tabelas consecutivas no Word em proporção fiel ao LaTeX)
    out.push_str(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="150" w:lineRule="exact"/></w:pPr></w:p>
"#,
    );
    state.suppress_next_parindent = false;
    state.last_block_was_callout = true;
}

fn callout_footnote_marker(index: usize) -> String {
    let ch = (b'a' + (index % 26) as u8) as char;
    let repeat = (index / 26) + 1;
    std::iter::repeat_n(ch, repeat).collect()
}

fn extract_callout_footnotes_from_inlines(
    inlines: &[Inline],
    collected: &mut Vec<Vec<Block>>,
) -> Vec<Inline> {
    let mut out = Vec::with_capacity(inlines.len());
    for inl in inlines {
        match inl {
            Inline::Footnote { blocks } => {
                let idx = collected.len();
                collected.push(blocks.clone());
                out.push(Inline::Text {
                    text: callout_footnote_marker(idx),
                    marks: vec![TextMark::Italic, TextMark::Superscript],
                    color: None,
                });
            }
            Inline::Link { url, content } => out.push(Inline::Link {
                url: url.clone(),
                content: extract_callout_footnotes_from_inlines(content, collected),
            }),
            other => out.push(other.clone()),
        }
    }
    out
}

fn extract_callout_footnotes_from_block(block: &Block, collected: &mut Vec<Vec<Block>>) -> Block {
    match block {
        Block::Paragraph {
            style,
            content,
            span,
        } => Block::Paragraph {
            style: style.clone(),
            content: extract_callout_footnotes_from_inlines(content, collected),
            span: span.clone(),
        },
        Block::List {
            ordered,
            items,
            span,
        } => Block::List {
            ordered: *ordered,
            items: items
                .iter()
                .map(|item| {
                    item.iter()
                        .map(|b| extract_callout_footnotes_from_block(b, collected))
                        .collect()
                })
                .collect(),
            span: span.clone(),
        },
        Block::Theorem {
            kind,
            title,
            label,
            numbered,
            body,
            span,
        } => Block::Theorem {
            kind: kind.clone(),
            title: title
                .as_ref()
                .map(|t| extract_callout_footnotes_from_inlines(t, collected)),
            label: label.clone(),
            numbered: *numbered,
            body: body
                .iter()
                .map(|b| extract_callout_footnotes_from_block(b, collected))
                .collect(),
            span: span.clone(),
        },
        other => other.clone(),
    }
}

fn emit_callout_internal_footnotes(
    state: &mut EmitState<'_>,
    footnotes: &[Vec<Block>],
    inner_width_twips: u32,
    out: &mut String,
) {
    // Linha fina horizontal (~38% da largura da caixa, espelhando `\footnoterule` do LaTeX em `tcolorbox`)
    let rule_right = inner_width_twips.saturating_mul(62) / 100;
    out.push_str(&format!(
        r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/><w:pBdr><w:top w:val="single" w:sz="4" w:space="2" w:color="333333"/></w:pBdr><w:ind w:left="0" w:right="{rule_right}" w:firstLine="0"/><w:spacing w:before="90" w:after="20" w:line="20" w:lineRule="exact"/></w:pPr></w:p>
"#
    ));

    for (idx, fn_blocks) in footnotes.iter().enumerate() {
        let marker = Inline::Text {
            text: callout_footnote_marker(idx),
            marks: vec![TextMark::Italic, TextMark::Superscript],
            color: None,
        };
        if fn_blocks.is_empty() {
            out.push_str(
                r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/><w:ind w:left="140" w:firstLine="0"/><w:spacing w:before="0" w:after="0" w:line="210" w:lineRule="auto"/></w:pPr>"#,
            );
            emit_inlines(state, &[marker], out);
            out.push_str("</w:p>\n");
            continue;
        }
        for (b_idx, block) in fn_blocks.iter().enumerate() {
            if let Block::Paragraph { content, .. } = block {
                out.push_str(
                    r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/><w:ind w:left="140" w:firstLine="0"/><w:spacing w:before="0" w:after="0" w:line="210" w:lineRule="auto"/></w:pPr>"#,
                );
                if b_idx == 0 {
                    let mut prefixed = Vec::with_capacity(content.len() + 1);
                    prefixed.push(marker.clone());
                    prefixed.extend(content.iter().cloned());
                    emit_inlines(state, &prefixed, out);
                } else {
                    emit_inlines(state, content, out);
                }
                out.push_str("</w:p>\n");
            } else {
                emit_block(state, block, None, out);
            }
        }
    }
}

fn emit_callout_title_inlines(
    state: &mut EmitState<'_>,
    inlines: &[Inline],
    default_color_hex: &str,
    out: &mut String,
) {
    // Preserva os `marks` reais vindos do LaTeX (ex.: `Resumo \textbf{Executivo}` mantém
    // "Resumo " regular e "Executivo" em negrito, exatamente como o `tcolorbox` no PDF).
    let styled: Vec<Inline> = inlines
        .iter()
        .map(|inl| match inl {
            Inline::Text { text, marks, color } => Inline::Text {
                text: text.clone(),
                marks: marks.clone(),
                color: color
                    .clone()
                    .or_else(|| Some(default_color_hex.to_string())),
            },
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
