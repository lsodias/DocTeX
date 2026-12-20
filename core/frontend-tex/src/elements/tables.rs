//! M05a / M05b — Conversão de tabelas (`tabular`, `booktabs`, `longtable`, `tabularx`) e cores `xcolor`.

use crate::colors_and_tables::{PREFIX_CELL_COLOR, PREFIX_ROW_COLOR};
use crate::pandoc::{ConvertContext, convert_blocks, parse_attr};
use serde_json::Value;
use tex2docx_ir::{Block, Inline, TableCell, TableRow, TextAlign};

pub(crate) fn convert_table(c: Option<&Value>, ctx: &mut ConvertContext<'_>) -> Option<Block> {
    let arr = c?.as_array()?;
    if arr.len() < 6 {
        return None;
    }

    let (id, _, _) = parse_attr(&arr[0]);

    // Caption: [short_caption, [Block]]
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

    // ColSpecs: [[Alignment, ColWidth], ...]
    let col_aligns: Vec<TextAlign> = arr[2]
        .as_array()
        .map(|specs| {
            specs
                .iter()
                .map(|spec| {
                    spec.as_array()
                        .and_then(|pair| pair.first())
                        .and_then(parse_alignment)
                        .unwrap_or(TextAlign::Left)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut rows = Vec::new();

    // THead: [attr, [Row]]
    if let Some(head_rows) = arr[3]
        .as_array()
        .and_then(|h| h.get(1))
        .and_then(Value::as_array)
    {
        for r in head_rows {
            if let Some(row) = convert_table_row(r, true, &col_aligns, ctx) {
                rows.push(row);
            }
        }
    }

    // TBodies: [[attr, row_head_cols, head_rows, body_rows], ...]
    if let Some(bodies) = arr[4].as_array() {
        for body in bodies {
            if let Some(b_arr) = body.as_array() {
                if let Some(sub_head) = b_arr.get(2).and_then(Value::as_array) {
                    for r in sub_head {
                        if let Some(row) = convert_table_row(r, true, &col_aligns, ctx) {
                            rows.push(row);
                        }
                    }
                }
                if let Some(body_rows) = b_arr.get(3).and_then(Value::as_array) {
                    for r in body_rows {
                        if let Some(row) = convert_table_row(r, false, &col_aligns, ctx) {
                            rows.push(row);
                        }
                    }
                }
            }
        }
    }

    // TFoot: [attr, [Row]]
    if let Some(foot_rows) = arr[5]
        .as_array()
        .and_then(|f| f.get(1))
        .and_then(Value::as_array)
    {
        for r in foot_rows {
            if let Some(row) = convert_table_row(r, false, &col_aligns, ctx) {
                rows.push(row);
            }
        }
    }

    let long_table = std::mem::take(&mut ctx.next_table_is_long);
    let full_width = std::mem::take(&mut ctx.next_table_is_full_width);

    Some(Block::Table {
        label: (!id.is_empty()).then_some(id),
        caption,
        booktabs: ctx.uses_booktabs,
        long_table,
        full_width,
        rows,
        span: None,
    })
}

fn convert_table_row(
    row: &Value,
    is_header: bool,
    col_aligns: &[TextAlign],
    ctx: &mut ConvertContext<'_>,
) -> Option<TableRow> {
    let cells_arr = row.as_array()?.get(1)?.as_array()?;
    let mut cells = Vec::with_capacity(cells_arr.len());
    let mut col_cursor = 0usize;
    let mut row_shading_hex: Option<String> = None;

    for cell in cells_arr {
        // Pandoc Cell: [Attr, Alignment, RowSpan, ColSpan, [Block]]
        let Some(c_arr) = cell.as_array() else {
            continue;
        };
        if c_arr.len() < 5 {
            continue;
        }
        let align = parse_alignment(&c_arr[1])
            .or_else(|| col_aligns.get(col_cursor).copied())
            .unwrap_or(TextAlign::Left);
        let rowspan = c_arr[2].as_u64().unwrap_or(1).max(1) as u32;
        let colspan = c_arr[3].as_u64().unwrap_or(1).max(1) as u32;
        let mut blocks = c_arr[4]
            .as_array()
            .map(|bs| convert_blocks(bs, ctx))
            .unwrap_or_default();

        let (found_row_shd, found_cell_shd) = extract_table_color_markers(&mut blocks);
        if row_shading_hex.is_none() && found_row_shd.is_some() {
            row_shading_hex = found_row_shd;
        }

        col_cursor += colspan as usize;
        cells.push(TableCell {
            colspan,
            rowspan,
            align,
            shading_hex: found_cell_shd,
            blocks,
        });
    }

    Some(TableRow {
        is_header,
        shading_hex: row_shading_hex,
        cells,
    })
}

fn extract_table_color_markers(blocks: &mut [Block]) -> (Option<String>, Option<String>) {
    let mut row_hex: Option<String> = None;
    let mut cell_hex: Option<String> = None;

    for block in blocks.iter_mut() {
        if let Block::Paragraph { content, .. } = block {
            for inl in content.iter_mut() {
                if let Inline::Text { text, .. } = inl {
                    loop {
                        let trimmed = text.trim_start();
                        if let Some(rest) = trimmed.strip_prefix(PREFIX_ROW_COLOR)
                            && rest.len() >= 6
                            && rest.as_bytes()[..6].iter().all(u8::is_ascii_hexdigit)
                        {
                            row_hex = Some(rest[..6].to_ascii_uppercase());
                            *text = rest[6..].trim_start().to_string();
                            continue;
                        }
                        if let Some(rest) = trimmed.strip_prefix(PREFIX_CELL_COLOR)
                            && rest.len() >= 6
                            && rest.as_bytes()[..6].iter().all(u8::is_ascii_hexdigit)
                        {
                            cell_hex = Some(rest[..6].to_ascii_uppercase());
                            *text = rest[6..].trim_start().to_string();
                            continue;
                        }
                        break;
                    }
                }
            }
            content.retain(|inl| !matches!(inl, Inline::Text { text, .. } if text.is_empty()));
        }
    }

    (row_hex, cell_hex)
}

fn parse_alignment(val: &Value) -> Option<TextAlign> {
    match val.get("t").and_then(Value::as_str)? {
        "AlignLeft" => Some(TextAlign::Left),
        "AlignCenter" => Some(TextAlign::Center),
        "AlignRight" => Some(TextAlign::Right),
        _ => None, // AlignDefault -> herda de colspecs
    }
}
