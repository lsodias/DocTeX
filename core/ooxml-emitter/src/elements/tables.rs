//! M05a / M05b — Emissão OOXML de tabelas (`tabular`, `booktabs`, `longtable`, `tabularx`,
//! `colortbl`, células mescladas `gridSpan`/`vMerge` e legendas `SEQ Table`).

use crate::document_xml::{EmitState, emit_block, emit_inlines};
use crate::elements::fields::{emit_bookmarked_seq_field, emit_text_run};
use crate::elements::toc::flatten_inlines_plain;
use crate::parts::xml_escape;
use tex2docx_ir::{Block, Inline, TextAlign, TextMark};

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_table_block(
    state: &mut EmitState<'_>,
    label: Option<&str>,
    caption: Option<&[Inline]>,
    booktabs: bool,
    long_table: bool,
    full_width: bool,
    rows: &[tex2docx_ir::TableRow],
    out: &mut String,
) {
    // Legenda da tabela acima com SEQ Table + Bookmark (usando \tablename real do TeX!)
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
        let tab_word = format!("{} ", state.table_label);
        out.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Caption"/></w:pPr>"#);
        emit_text_run(&tab_word, prefix_marks, out);
        emit_bookmarked_seq_field(state, label, "Table", cached, bold_caption_prefix, out);
        if let Some(cap) = caption {
            emit_text_run(": ", prefix_marks, out);
            emit_inlines(state, cap, out);
        }
        out.push_str("</w:p>\n");
        if state.latex_faithful && long_table {
            // No pacote `longtable`, `\caption{...} \\` introduz uma folga vertical adicional
            // (~11pt) acima do `\toprule` em relação ao `\begin{table}` padrão. Usamos parágrafo
            // espaçador exato com `keepNext` (100% determinístico no Word antes de `<w:tbl>`).
            out.push_str(
                r#"<w:p><w:pPr><w:keepNext/><w:spacing w:before="0" w:after="0" w:line="220" w:lineRule="exact"/></w:pPr></w:p>
"#,
            );
        }
    }

    // Calcula largura máxima considerando células mescladas verticalmente (grade 2D)
    let mut grid_cols: usize = 1;
    let mut active_spans: Vec<(usize, u32)> = Vec::new(); // (remaining_rows, colspan_owner_col)
    for row in rows {
        let occupied: usize = active_spans.iter().filter(|(rem, _)| *rem > 0).count();
        let row_new_cols: usize = row.cells.iter().map(|c| c.colspan as usize).sum();
        grid_cols = grid_cols.max(occupied + row_new_cols);
        active_spans.resize(grid_cols, (0, 0));

        let mut col_idx = 0usize;
        for cell in &row.cells {
            while col_idx < grid_cols && active_spans[col_idx].0 > 0 {
                col_idx += 1;
            }
            if col_idx + cell.colspan as usize > grid_cols {
                grid_cols = col_idx + cell.colspan as usize;
                active_spans.resize(grid_cols, (0, 0));
            }
            if cell.rowspan > 1 {
                for slot in &mut active_spans[col_idx..col_idx + cell.colspan as usize] {
                    *slot = (cell.rowspan as usize, cell.colspan);
                }
            }
            col_idx += cell.colspan as usize;
        }
        for slot in &mut active_spans {
            if slot.0 > 0 {
                slot.0 -= 1;
            }
        }
    }

    let max_cols = grid_cols.max(1);
    let table_w = state.content_width_twips;
    let use_autofit = state.latex_faithful && booktabs && !full_width;
    let col_widths =
        compute_proportional_col_widths(rows, max_cols, table_w, state.body_font_size_hp);

    out.push_str("<w:tbl><w:tblPr>");
    if use_autofit {
        out.push_str(r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="autofit"/>"#);
    } else {
        out.push_str(&format!(
            r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
        ));
    }
    out.push_str(r#"<w:jc w:val="center"/>"#);
    if booktabs {
        out.push_str(
            r#"<w:tblBorders>
      <w:top w:val="single" w:sz="6" w:space="0" w:color="000000"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="single" w:sz="6" w:space="0" w:color="000000"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders>"#,
        );
    } else {
        out.push_str(
            r#"<w:tblBorders>
      <w:top w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:left w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:bottom w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:right w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:insideH w:val="single" w:sz="4" w:space="0" w:color="D9D9D9"/>
      <w:insideV w:val="single" w:sz="4" w:space="0" w:color="D9D9D9"/>
    </w:tblBorders>"#,
        );
    }
    let (cell_mar_top, cell_mar_bottom) = if state.latex_faithful && booktabs {
        (0u32, 0u32)
    } else {
        (20u32, 20u32)
    };
    out.push_str(&format!(
        r#"<w:tblCellMar>
      <w:top w:w="{cell_mar_top}" w:type="dxa"/>
      <w:left w:w="120" w:type="dxa"/>
      <w:bottom w:w="{cell_mar_bottom}" w:type="dxa"/>
      <w:right w:w="120" w:type="dxa"/>
    </w:tblCellMar></w:tblPr><w:tblGrid>"#
    ));
    for w in &col_widths {
        out.push_str(&format!(r#"<w:gridCol w:w="{w}"/>"#));
    }
    out.push_str("</w:tblGrid>");

    let span_width = |start_col: usize, span: u32| -> u32 {
        let end = (start_col + span as usize).min(col_widths.len());
        col_widths[start_col..end]
            .iter()
            .copied()
            .sum::<u32>()
            .max(360)
    };

    // Grade de ocupação 2D para emitir `<w:vMerge/>` de continuação exata nas linhas cobertas por `rowspan > 1`
    let mut vmerge_remaining: Vec<u32> = vec![0; max_cols];
    let mut vmerge_colspan: Vec<u32> = vec![1; max_cols];
    let total_rows = rows.len();

    for (row_idx, row) in rows.iter().enumerate() {
        let prev_was_header = row_idx > 0 && rows[row_idx - 1].is_header;
        let is_last_row = row_idx + 1 == total_rows;
        let row_tc_mar = if state.latex_faithful && booktabs {
            let top = if row.is_header {
                30
            } else if prev_was_header {
                35
            } else {
                0
            };
            let bottom = if row.is_header {
                30
            } else if is_last_row {
                35
            } else {
                0
            };
            if top > 0 || bottom > 0 {
                let mut m = String::from("<w:tcMar>");
                if top > 0 {
                    m.push_str(&format!(r#"<w:top w:w="{top}" w:type="dxa"/>"#));
                }
                if bottom > 0 {
                    m.push_str(&format!(r#"<w:bottom w:w="{bottom}" w:type="dxa"/>"#));
                }
                m.push_str("</w:tcMar>");
                Some(m)
            } else {
                None
            }
        } else {
            None
        };
        out.push_str("<w:tr>");
        if row.is_header || long_table {
            out.push_str("<w:trPr>");
            if long_table {
                out.push_str("<w:cantSplit/>");
            }
            if row.is_header {
                out.push_str("<w:tblHeader/>");
            }
            out.push_str("</w:trPr>");
        }
        let mut col_idx: usize = 0;
        let mut cell_iter = row.cells.iter().peekable();

        while col_idx < max_cols {
            if vmerge_remaining[col_idx] > 0 {
                let span = vmerge_colspan[col_idx].max(1);
                let cell_w = span_width(col_idx, span);
                out.push_str("<w:tc><w:tcPr>");
                if use_autofit {
                    out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
                } else {
                    out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
                }
                if span > 1 {
                    out.push_str(&format!(r#"<w:gridSpan w:val="{span}"/>"#));
                }
                out.push_str("<w:vMerge/>");
                if let Some(hex) = row.shading_hex.as_deref() {
                    out.push_str(&format!(
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                        xml_escape(hex)
                    ));
                }
                out.push_str("<w:vAlign w:val=\"center\"/>");
                out.push_str("</w:tcPr><w:p/></w:tc>");

                for offset in 0..span as usize {
                    if col_idx + offset < vmerge_remaining.len() {
                        vmerge_remaining[col_idx + offset] =
                            vmerge_remaining[col_idx + offset].saturating_sub(1);
                    }
                }
                col_idx += span as usize;
                continue;
            }

            let Some(cell) = cell_iter.next() else {
                let cell_w = span_width(col_idx, 1);
                out.push_str("<w:tc><w:tcPr>");
                if use_autofit {
                    out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
                } else {
                    out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
                }
                if let Some(hex) = row.shading_hex.as_deref() {
                    out.push_str(&format!(
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                        xml_escape(hex)
                    ));
                }
                out.push_str("</w:tcPr><w:p/></w:tc>");
                col_idx += 1;
                continue;
            };

            let cell_w = span_width(col_idx, cell.colspan);
            out.push_str("<w:tc><w:tcPr>");
            if use_autofit {
                out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
            } else {
                out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
            }
            if cell.colspan > 1 {
                out.push_str(&format!(r#"<w:gridSpan w:val="{}"/>"#, cell.colspan));
            }
            if cell.rowspan > 1 {
                out.push_str(r#"<w:vMerge w:val="restart"/>"#);
                for offset in 0..cell.colspan as usize {
                    if col_idx + offset < vmerge_remaining.len() {
                        vmerge_remaining[col_idx + offset] = cell.rowspan - 1;
                        vmerge_colspan[col_idx + offset] = cell.colspan;
                    }
                }
            }
            if booktabs && row.is_header {
                out.push_str(
                    r#"<w:tcBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/></w:tcBorders>"#,
                );
            }
            if let Some(hex) = cell.shading_hex.as_deref().or(row.shading_hex.as_deref()) {
                out.push_str(&format!(
                    r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                    xml_escape(hex)
                ));
            }
            if let Some(ref tc_mar) = row_tc_mar {
                out.push_str(tc_mar);
            }
            if state.latex_faithful && cell.rowspan == 1 {
                out.push_str(r#"<w:vAlign w:val="top"/>"#);
            } else {
                out.push_str(r#"<w:vAlign w:val="center"/>"#);
            }
            out.push_str("</w:tcPr>");

            if cell.blocks.is_empty() {
                out.push_str("<w:p/>");
            } else {
                let force_header_bold = row.is_header && !state.latex_faithful;
                for b in &cell.blocks {
                    if let Block::Paragraph { content, .. } = b {
                        let final_content: Vec<Inline> = if force_header_bold {
                            content
                                .iter()
                                .map(|inl| match inl {
                                    Inline::Text { text, marks, color } => {
                                        let mut m = marks.clone();
                                        if !m.contains(&TextMark::Bold) {
                                            m.push(TextMark::Bold);
                                        }
                                        Inline::Text {
                                            text: text.clone(),
                                            marks: m,
                                            color: color.clone(),
                                        }
                                    }
                                    other => other.clone(),
                                })
                                .collect()
                        } else {
                            content.clone()
                        };
                        emit_table_cell_paragraph(state, cell.align, &final_content, out);
                    } else {
                        emit_block(state, b, Some(cell.align), out);
                    }
                }
            }
            out.push_str("</w:tc>");
            col_idx += cell.colspan as usize;
        }
        out.push_str("</w:tr>");
    }

    out.push_str("</w:tbl>\n");
    state.last_block_was_float = true;
}

/// Calcula larguras proporcionais de coluna (em twips) ponderadas pelo conteúdo real de cada coluna,
/// espelhando o comportamento do `tabularx`: colunas curtas (`l`/`r`/`c`) recebem largura real
/// suficiente para caber em uma única linha sem quebrar palavras (`Código`, `Planejado`, `Concluído`),
/// e colunas descritivas longas (`X`) absorvem o restante de `\textwidth`.
fn compute_proportional_col_widths(
    rows: &[tex2docx_ir::TableRow],
    max_cols: usize,
    table_w: u32,
    body_font_size_hp: u32,
) -> Vec<u32> {
    if max_cols <= 1 {
        return vec![table_w.max(360)];
    }

    let mut max_chars = vec![4usize; max_cols];
    for row in rows {
        let mut col = 0usize;
        for cell in &row.cells {
            if cell.colspan == 1 && col < max_cols {
                let len: usize = cell
                    .blocks
                    .iter()
                    .map(|b| match b {
                        Block::Paragraph { content, .. } => {
                            flatten_inlines_plain(content).chars().count()
                        }
                        _ => 0,
                    })
                    .max()
                    .unwrap_or(0);
                max_chars[col] = max_chars[col].max(len);
            }
            col += cell.colspan as usize;
        }
    }

    // Largura aproximada por caractere em twips (~5.5 * half_points => ~132 twips em 12pt) + margem interna (240) + folga (80)
    let char_tw = (f64::from(body_font_size_hp) * 5.5).round().max(80.0);
    let cell_pad_tw = 320.0;
    let min_col = (table_w / (max_cols as u32 * 3)).clamp(480, 960);

    // Identifica colunas curtas (estilo `l`/`r`/`c`) vs. colunas expansíveis (estilo `X` do `tabularx`)
    let max_overall = max_chars.iter().copied().max().unwrap_or(4);
    let is_short: Vec<bool> = max_chars
        .iter()
        .map(|&c| c <= 20 && max_overall > c.saturating_mul(2))
        .collect();
    let has_short = is_short.iter().any(|&s| s);
    let has_wide = is_short.iter().any(|&s| !s);

    let mut widths = vec![min_col; max_cols];
    if has_short && has_wide {
        let mut short_total = 0u32;
        for (i, &short) in is_short.iter().enumerate() {
            if short {
                let needed = ((max_chars[i] as f64) * char_tw + cell_pad_tw).round() as u32;
                widths[i] = needed.max(min_col);
                short_total += widths[i];
            }
        }
        // Garante que colunas curtas nunca consumam mais de 60% da largura total
        let max_short_budget = (table_w * 3) / 5;
        if short_total > max_short_budget && short_total > 0 {
            let scale = f64::from(max_short_budget) / f64::from(short_total);
            short_total = 0;
            for (i, &short) in is_short.iter().enumerate() {
                if short {
                    widths[i] = ((f64::from(widths[i]) * scale).round() as u32).max(min_col);
                    short_total += widths[i];
                }
            }
        }
        let rem = table_w.saturating_sub(short_total);
        let wide_weight_sum: f64 = is_short
            .iter()
            .enumerate()
            .filter(|&(_, &s)| !s)
            .map(|(i, _)| (max_chars[i].max(8)) as f64)
            .sum::<f64>()
            .max(1.0);
        for (i, &short) in is_short.iter().enumerate() {
            if !short {
                let w = ((f64::from(rem) * (max_chars[i].max(8) as f64) / wide_weight_sum).round()
                    as u32)
                    .max(min_col);
                widths[i] = w;
            }
        }
    } else {
        let weights: Vec<f64> = max_chars.iter().map(|&c| (c.min(64) + 3) as f64).collect();
        let total_w: f64 = weights.iter().sum::<f64>().max(1.0);
        for (i, &w) in weights.iter().enumerate() {
            widths[i] = ((f64::from(table_w) * w / total_w).round() as u32).max(min_col);
        }
    }

    // Ajusta eventual diferença de arredondamento na coluna mais larga para que `sum == table_w`
    let sum: u32 = widths.iter().sum();
    if let Some((widest_idx, _)) = widths.iter().enumerate().max_by_key(|&(_, w)| *w) {
        if sum > table_w {
            let excess = sum - table_w;
            widths[widest_idx] = widths[widest_idx].saturating_sub(excess).max(min_col);
        } else if sum < table_w {
            widths[widest_idx] += table_w - sum;
        }
    }
    widths
}

/// Parágrafo dedicado para células de tabela: zera recuo de primeira linha (`firstLine="0"`),
/// suprime hifenização automática dentro de células (como o LaTeX em colunas `l`/`r`/`c`)
/// e usa espaçamento compacto fiel ao `booktabs` do LaTeX.
fn emit_table_cell_paragraph(
    state: &mut EmitState<'_>,
    align: TextAlign,
    inlines: &[Inline],
    out: &mut String,
) {
    let jc = match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
    };
    if state.latex_faithful {
        let cell_line_tw = ((f64::from(state.body_font_size_hp) * 10.0) * 1.204).round() as u32;
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="0" w:line="{cell_line_tw}" w:lineRule="exact"/><w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>"#
        ));
    } else {
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>"#
        ));
    }
    emit_inlines(state, inlines, out);
    out.push_str("</w:p>\n");
}
