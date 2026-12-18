//! Validação semântica interna de invariantes da IR Canônica.
//!
//! Garante que um `Document` produzido por qualquer frontend respeite invariantes
//! estruturais antes de chegar ao Emissor OOXML.

use crate::bookmark::is_valid_word_bookmark_id;
use crate::model::{Block, Document, Inline, SCHEMA_VERSION_V1};
use std::collections::HashSet;
use std::fmt;

/// Erro de invariante estrutural da IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// Valida invariantes estruturais de um `Document` (versão do schema, níveis de título,
/// `bookmark_id` válidos e únicos, `colspan`/`rowspan >= 1`, `width_fraction` em `[0.05, 1.0]`, etc.).
pub fn validate_document(doc: &Document) -> Result<(), Vec<ValidationError>> {
    let mut errors = Vec::new();

    if doc.schema_version != SCHEMA_VERSION_V1 {
        errors.push(ValidationError {
            path: "schema_version".to_string(),
            message: format!(
                "versão esperada '{}', encontrada '{}'",
                SCHEMA_VERSION_V1, doc.schema_version
            ),
        });
    }

    let mut seen_bookmarks = HashSet::new();
    for (key, entry) in &doc.labels {
        if !is_valid_word_bookmark_id(&entry.bookmark_id) {
            errors.push(ValidationError {
                path: format!("labels.{key}.bookmark_id"),
                message: format!(
                    "bookmark_id '{}' inválido para OOXML (máx. 40 chars ASCII alfanumérico/_)",
                    entry.bookmark_id
                ),
            });
        }
        if !seen_bookmarks.insert(entry.bookmark_id.clone()) {
            errors.push(ValidationError {
                path: format!("labels.{key}.bookmark_id"),
                message: format!("bookmark_id duplicado '{}'", entry.bookmark_id),
            });
        }
    }

    for (idx, block) in doc.metadata.abstract_blocks.iter().enumerate() {
        validate_block(block, &format!("metadata.abstract[{idx}]"), &mut errors);
    }

    for (idx, block) in doc.blocks.iter().enumerate() {
        validate_block(block, &format!("blocks[{idx}]"), &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_block(block: &Block, path: &str, errors: &mut Vec<ValidationError>) {
    match block {
        Block::Heading {
            level,
            content,
            span,
            ..
        } => {
            if !(1..=6).contains(level) {
                errors.push(ValidationError {
                    path: format!("{path}.level"),
                    message: format!("nível de título fora do intervalo 1..=6: {level}"),
                });
            }
            validate_inlines(content, &format!("{path}.content"), errors);
            validate_span(span.as_ref(), path, errors);
        }
        Block::Paragraph { content, span, .. } => {
            validate_inlines(content, &format!("{path}.content"), errors);
            validate_span(span.as_ref(), path, errors);
        }
        Block::MathBlock { span, .. } => {
            validate_span(span.as_ref(), path, errors);
        }
        Block::List { items, span, .. } => {
            for (i, item_blocks) in items.iter().enumerate() {
                for (j, b) in item_blocks.iter().enumerate() {
                    validate_block(b, &format!("{path}.items[{i}][{j}]"), errors);
                }
            }
            validate_span(span.as_ref(), path, errors);
        }
        Block::Table {
            caption,
            rows,
            span,
            ..
        } => {
            if let Some(cap) = caption {
                validate_inlines(cap, &format!("{path}.caption"), errors);
            }
            for (r, row) in rows.iter().enumerate() {
                if let Some(hex) = &row.shading_hex
                    && !is_valid_hex_color(hex)
                {
                    errors.push(ValidationError {
                        path: format!("{path}.rows[{r}].shading_hex"),
                        message: format!(
                            "cor hexadecimal inválida (esperados 6 dígitos RGB): '{hex}'"
                        ),
                    });
                }
                for (c, cell) in row.cells.iter().enumerate() {
                    if let Some(hex) = &cell.shading_hex
                        && !is_valid_hex_color(hex)
                    {
                        errors.push(ValidationError {
                            path: format!("{path}.rows[{r}].cells[{c}].shading_hex"),
                            message: format!(
                                "cor hexadecimal inválida (esperados 6 dígitos RGB): '{hex}'"
                            ),
                        });
                    }
                    if cell.colspan < 1 {
                        errors.push(ValidationError {
                            path: format!("{path}.rows[{r}].cells[{c}].colspan"),
                            message: "colspan deve ser >= 1".to_string(),
                        });
                    }
                    if cell.rowspan < 1 {
                        errors.push(ValidationError {
                            path: format!("{path}.rows[{r}].cells[{c}].rowspan"),
                            message: "rowspan deve ser >= 1".to_string(),
                        });
                    }
                    for (b_idx, b) in cell.blocks.iter().enumerate() {
                        validate_block(
                            b,
                            &format!("{path}.rows[{r}].cells[{c}].blocks[{b_idx}]"),
                            errors,
                        );
                    }
                }
            }
            validate_span(span.as_ref(), path, errors);
        }
        Block::Figure {
            caption,
            width_fraction,
            assets,
            span,
            ..
        } => {
            if let Some(cap) = caption {
                validate_inlines(cap, &format!("{path}.caption"), errors);
            }
            if let Some(w) = width_fraction
                && !((0.05..=1.0).contains(w))
            {
                errors.push(ValidationError {
                    path: format!("{path}.width_fraction"),
                    message: format!("width_fraction fora do intervalo 0.05..=1.0: {w}"),
                });
            }
            if assets.fallback_png_path.trim().is_empty() {
                errors.push(ValidationError {
                    path: format!("{path}.assets.fallback_png_path"),
                    message: "fallback_png_path é obrigatório para compatibilidade no Word"
                        .to_string(),
                });
            }
            validate_span(span.as_ref(), path, errors);
        }
        Block::Theorem {
            title, body, span, ..
        } => {
            if let Some(t) = title {
                validate_inlines(t, &format!("{path}.title"), errors);
            }
            for (i, b) in body.iter().enumerate() {
                validate_block(b, &format!("{path}.body[{i}]"), errors);
            }
            validate_span(span.as_ref(), path, errors);
        }
        Block::CodeBlock { caption, span, .. } => {
            if let Some(cap) = caption {
                validate_inlines(cap, &format!("{path}.caption"), errors);
            }
            validate_span(span.as_ref(), path, errors);
        }
        Block::PageBreak { span } | Block::GeneratedList { span, .. } => {
            validate_span(span.as_ref(), path, errors);
        }
        Block::Callout {
            title,
            frame_color,
            bg_color,
            body,
            span,
            ..
        } => {
            if let Some(t) = title {
                validate_inlines(t, &format!("{path}.title"), errors);
            }
            if let Some(hex) = frame_color
                && !is_valid_hex_color(hex)
            {
                errors.push(ValidationError {
                    path: format!("{path}.frame_color"),
                    message: format!("cor hexadecimal inválida (esperados 6 dígitos RGB): '{hex}'"),
                });
            }
            if let Some(hex) = bg_color
                && !is_valid_hex_color(hex)
            {
                errors.push(ValidationError {
                    path: format!("{path}.bg_color"),
                    message: format!("cor hexadecimal inválida (esperados 6 dígitos RGB): '{hex}'"),
                });
            }
            for (i, b) in body.iter().enumerate() {
                validate_block(b, &format!("{path}.body[{i}]"), errors);
            }
            validate_span(span.as_ref(), path, errors);
        }
    }
}

fn validate_inlines(inlines: &[Inline], path: &str, errors: &mut Vec<ValidationError>) {
    for (idx, inline) in inlines.iter().enumerate() {
        match inline {
            Inline::Link { content, .. } => {
                validate_inlines(content, &format!("{path}[{idx}].content"), errors);
            }
            Inline::Footnote { blocks } => {
                for (b_idx, b) in blocks.iter().enumerate() {
                    validate_block(b, &format!("{path}[{idx}].blocks[{b_idx}]"), errors);
                }
            }
            Inline::Text { color, .. } => {
                if let Some(hex) = color
                    && !is_valid_hex_color(hex)
                {
                    errors.push(ValidationError {
                        path: format!("{path}[{idx}].color"),
                        message: format!(
                            "cor hexadecimal inválida (esperados 6 dígitos RGB): '{hex}'"
                        ),
                    });
                }
            }
            Inline::MathInline { .. } | Inline::CrossRef { .. } | Inline::Citation { .. } => {}
        }
    }
}

fn is_valid_hex_color(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate_span(
    span: Option<&crate::model::SourceSpan>,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    if let Some(s) = span {
        if let Some(line) = s.line
            && line < 1
        {
            errors.push(ValidationError {
                path: format!("{path}.span.line"),
                message: "line deve ser >= 1".to_string(),
            });
        }
        if let Some(col) = s.column
            && col < 1
        {
            errors.push(ValidationError {
                path: format!("{path}.span.column"),
                message: "column deve ser >= 1".to_string(),
            });
        }
    }
}
