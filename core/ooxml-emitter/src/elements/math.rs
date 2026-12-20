//! M17 — Emissão OOXML/OMML de equações numeradas e sistemas `align` multilinha.

use crate::document_xml::EmitState;
use crate::elements::fields::{emit_bookmarked_seq_field, emit_text_run};
use tex2docx_ir::Block;
use tex2docx_math_omml::latex_to_omml_inline;

pub(crate) fn is_align_math_block(block: &Block) -> bool {
    matches!(
        block,
        Block::MathBlock { environment: Some(env), .. }
            if matches!(env.as_str(), "align" | "align*" | "aligned" | "eqnarray" | "eqnarray*")
    )
}

/// Divide uma linha de `align` no primeiro `&` de nível superior (fora de `{...}`).
fn split_first_top_level_amp(latex: &str) -> (&str, &str) {
    let bytes = latex.as_bytes();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'&' if depth == 0 => {
                return (latex[..i].trim(), latex[i + 1..].trim());
            }
            _ => {}
        }
        i += 1;
    }
    ("", latex.trim())
}

/// Estima largura visual aproximada (em unidades de caractere) de um fragmento LaTeX math
/// para centralizar horizontalmente o eixo `&` em blocos `align`.
fn estimate_math_width_units(latex: &str) -> usize {
    let mut units = 0usize;
    let mut chars = latex.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut cmd = String::new();
                while let Some(&nc) = chars.peek() {
                    if nc.is_ascii_alphabetic() {
                        cmd.push(nc);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if cmd.is_empty() {
                    let _ = chars.next();
                    units += 1;
                } else {
                    match cmd.as_str() {
                        "quad" => units += 2,
                        "qquad" => units += 4,
                        "dots" | "cdots" | "ldots" | "pmod" => units += 3,
                        "text" | "textrm" | "mathrm" | "underbrace" | "overbrace" | "overset"
                        | "underset" | "underline" | "cancel" => {}
                        _ => units += 1,
                    }
                }
            }
            '{' | '}' | '^' | '_' | ' ' | '\t' | '\n' => {}
            _ => units += 1,
        }
    }
    units
}

/// Emite um sistema `align` multilinha em uma única tabela sem bordas de 3 colunas
/// (`[LHS alinhado à direita, RHS alinhado à esquerda, (X) alinhado à direita]`),
/// garantindo alinhamento vertical perfeito no operador `&` (ex.: `=`, `\leq`) e numeração `SEQ Equation` por linha.
pub(crate) fn emit_aligned_equation_table(
    state: &mut EmitState<'_>,
    blocks: &[Block],
    out: &mut String,
) {
    state.last_block_was_float = false;

    struct AlignRow<'a> {
        lhs: &'a str,
        rhs: &'a str,
        numbered: bool,
        label: Option<&'a str>,
        resolved_number: Option<&'a str>,
    }

    let mut rows: Vec<AlignRow<'_>> = Vec::with_capacity(blocks.len());
    let mut max_lhs = 0usize;
    let mut max_rhs = 0usize;

    for b in blocks {
        if let Block::MathBlock {
            latex,
            numbered,
            label,
            resolved_number,
            ..
        } = b
        {
            let (lhs, rhs) = split_first_top_level_amp(latex);
            max_lhs = max_lhs.max(estimate_math_width_units(lhs));
            max_rhs = max_rhs.max(estimate_math_width_units(rhs));
            rows.push(AlignRow {
                lhs,
                rhs,
                numbered: *numbered,
                label: label.as_deref(),
                resolved_number: resolved_number.as_deref(),
            });
        }
    }
    if rows.is_empty() {
        return;
    }

    let table_w = state.content_width_twips;
    let num_w = (table_w / 9).clamp(640, 1000);
    let usable_eq = table_w.saturating_sub(num_w);
    let lhs_est = (max_lhs as u32) * 105;
    let rhs_est = (max_rhs as u32) * 105;
    let total_est = (lhs_est + rhs_est).min(usable_eq);
    let left_pad = table_w.saturating_sub(total_est) / 2;
    let lhs_w = (left_pad + lhs_est).clamp(usable_eq / 5, usable_eq * 3 / 5);
    let rhs_w = usable_eq.saturating_sub(lhs_w).max(1200);

    out.push_str("<w:tbl><w:tblPr>");
    out.push_str(&format!(
        r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
    ));
    out.push_str(
        r#"<w:tblBorders>
      <w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders><w:tblCellMar>
      <w:top w:w="15" w:type="dxa"/>
      <w:left w:w="0" w:type="dxa"/>
      <w:bottom w:w="15" w:type="dxa"/>
      <w:right w:w="0" w:type="dxa"/>
    </w:tblCellMar></w:tblPr>"#,
    );
    out.push_str(&format!(
        r#"<w:tblGrid><w:gridCol w:w="{lhs_w}"/><w:gridCol w:w="{rhs_w}"/><w:gridCol w:w="{num_w}"/></w:tblGrid>"#
    ));

    let total_rows = rows.len();
    for (
        idx,
        AlignRow {
            lhs,
            rhs,
            numbered,
            label,
            resolved_number,
        },
    ) in rows.into_iter().enumerate()
    {
        let sp_before = if idx == 0 { 100 } else { 20 };
        let sp_after = if idx + 1 == total_rows { 100 } else { 20 };

        out.push_str("<w:tr>");

        // Coluna 1: LHS alinhado à direita contra o eixo `&` usando `<m:oMathParaPr><m:jc m:val="right"/>`
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{lhs_w}" w:type="dxa"/><w:tcMar><w:right w:w="60" w:type="dxa"/></w:tcMar><w:vAlign w:val="center"/></w:tcPr>"#
        ));
        if lhs.is_empty() {
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr></w:p>"#
            ));
        } else {
            let omml = latex_to_omml_inline(lhs);
            state.diagnostics.extend(omml.diagnostics);
            let xml = if state.math_font != "Cambria Math" {
                omml.xml.replace("Cambria Math", &state.math_font)
            } else {
                omml.xml
            };
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr><m:oMathPara><m:oMathParaPr><m:jc m:val="right"/></m:oMathParaPr>{xml}</m:oMathPara></w:p>"#
            ));
        }
        out.push_str("</w:tc>");

        // Coluna 2: RHS alinhado à esquerda a partir do eixo `&` usando `<m:oMathParaPr><m:jc m:val="left"/>`
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{rhs_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>"#
        ));
        if rhs.is_empty() {
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr></w:p>"#
            ));
        } else {
            let omml = latex_to_omml_inline(rhs);
            state.diagnostics.extend(omml.diagnostics);
            let xml = if state.math_font != "Cambria Math" {
                omml.xml.replace("Cambria Math", &state.math_font)
            } else {
                omml.xml
            };
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr><m:oMathPara><m:oMathParaPr><m:jc m:val="left"/></m:oMathParaPr>{xml}</m:oMathPara></w:p>"#
            ));
        }
        out.push_str("</w:tc>");

        // Coluna 3: número `(X)` alinhado à direita (se linha numerada)
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{num_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr>"#
        ));
        if numbered {
            let cached_num = resolved_number
                .or_else(|| {
                    label
                        .and_then(|k| state.doc.labels.get(k))
                        .map(|e| e.resolved_number.as_str())
                })
                .unwrap_or("1");
            emit_text_run("(", &[], out);
            emit_bookmarked_seq_field(state, label, "Equation", cached_num, false, out);
            emit_text_run(")", &[], out);
        }
        out.push_str("</w:p></w:tc></w:tr>");
    }

    out.push_str("</w:tbl>\n");
}

/// Emite uma equação numerada em tabela sem bordas de 3 colunas (equação centralizada + número `(X)` à direita)
/// usando campo dinâmico `SEQ Equation \* ARABIC` envolvido por Bookmark.
pub(crate) fn emit_numbered_equation_table(
    state: &mut EmitState<'_>,
    omml_para_xml: &str,
    label: Option<&str>,
    resolved_number: Option<&str>,
    out: &mut String,
) {
    let table_w = state.content_width_twips;
    let side_w = (table_w / 9).clamp(640, 1000);
    let center_w = table_w.saturating_sub(2 * side_w);
    let cached_num = resolved_number
        .or_else(|| {
            label
                .and_then(|k| state.doc.labels.get(k))
                .map(|e| e.resolved_number.as_str())
        })
        .unwrap_or("1");

    out.push_str("<w:tbl><w:tblPr>");
    out.push_str(&format!(
        r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
    ));
    out.push_str(
        r#"<w:tblBorders>
      <w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders></w:tblPr>"#,
    );
    out.push_str(&format!(
        r#"<w:tblGrid><w:gridCol w:w="{side_w}"/><w:gridCol w:w="{center_w}"/><w:gridCol w:w="{side_w}"/></w:tblGrid>"#
    ));
    out.push_str("<w:tr>");

    // Coluna 1 (espaçador esquerdo)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{side_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p/></w:tc>"#
    ));

    // Coluna 2 (equação OMML centralizada)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{center_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="120" w:after="110"/></w:pPr>"#
    ));
    out.push_str(omml_para_xml);
    out.push_str("</w:p></w:tc>");

    // Coluna 3 (número `(X)` alinhado à direita com campo SEQ + Bookmark)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{side_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="120" w:after="110"/></w:pPr>"#
    ));
    emit_text_run("(", &[], out);
    emit_bookmarked_seq_field(state, label, "Equation", cached_num, false, out);
    emit_text_run(")", &[], out);
    out.push_str("</w:p></w:tc></w:tr></w:tbl>\n");
}
