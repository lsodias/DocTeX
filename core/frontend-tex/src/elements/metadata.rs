//! M07 — Extração de metadados (`\title`, `\subtitle`, `\author`, `\date`, `abstract`, `keywords`).

use crate::pandoc::{ConvertContext, convert_blocks, convert_inlines, inlines_to_plain_text};
use serde_json::Value;
use tex2docx_ir::{Author, Block, Inline, Metadata};

pub(crate) fn convert_metadata(
    meta: &serde_json::Map<String, Value>,
    document_class: Option<String>,
    ctx: &mut ConvertContext<'_>,
) -> Metadata {
    let mut md = Metadata {
        document_class,
        ..Metadata::default()
    };

    if let Some(v) = meta.get("title") {
        md.title = meta_value_to_inlines(v, ctx);
    }
    if let Some(v) = meta.get("subtitle") {
        md.subtitle = meta_value_to_inlines(v, ctx);
    }
    if let Some(v) = meta.get("date") {
        let text = inlines_to_plain_text(&meta_value_to_inlines(v, ctx));
        if !text.is_empty() {
            md.date = Some(text);
        }
    }
    if let Some(v) = meta.get("lang").or_else(|| meta.get("language")) {
        let text = inlines_to_plain_text(&meta_value_to_inlines(v, ctx));
        if !text.is_empty() {
            md.language = Some(text);
        }
    }
    if let Some(v) = meta.get("author").or_else(|| meta.get("authors")) {
        md.authors = meta_value_to_authors(v, ctx);
    }
    if let Some(v) = meta.get("abstract") {
        md.abstract_blocks = meta_value_to_blocks(v, ctx);
    }
    if let Some(v) = meta.get("keywords") {
        md.keywords = meta_value_to_string_list(v, ctx);
    }

    md
}

fn meta_value_to_inlines(val: &Value, ctx: &mut ConvertContext<'_>) -> Vec<Inline> {
    let Some(tag) = val.get("t").and_then(Value::as_str) else {
        return Vec::new();
    };
    let c = val.get("c");
    match tag {
        "MetaInlines" => c
            .and_then(Value::as_array)
            .map(|arr| convert_inlines(arr, &[], ctx))
            .unwrap_or_default(),
        "MetaString" => c
            .and_then(Value::as_str)
            .map(|s| vec![Inline::plain(s)])
            .unwrap_or_default(),
        "MetaBlocks" => {
            let blocks = c
                .and_then(Value::as_array)
                .map(|arr| convert_blocks(arr, ctx))
                .unwrap_or_default();
            blocks
                .into_iter()
                .flat_map(|b| match b {
                    Block::Paragraph { content, .. } => content,
                    _ => Vec::new(),
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn meta_value_to_blocks(val: &Value, ctx: &mut ConvertContext<'_>) -> Vec<Block> {
    let Some(tag) = val.get("t").and_then(Value::as_str) else {
        return Vec::new();
    };
    let c = val.get("c");
    match tag {
        "MetaBlocks" => c
            .and_then(Value::as_array)
            .map(|arr| convert_blocks(arr, ctx))
            .unwrap_or_default(),
        "MetaInlines" | "MetaString" => {
            let inlines = meta_value_to_inlines(val, ctx);
            if inlines.is_empty() {
                Vec::new()
            } else {
                vec![Block::Paragraph {
                    style: None,
                    content: inlines,
                    span: None,
                }]
            }
        }
        _ => Vec::new(),
    }
}

fn meta_value_to_authors(val: &Value, ctx: &mut ConvertContext<'_>) -> Vec<Author> {
    let Some(tag) = val.get("t").and_then(Value::as_str) else {
        return Vec::new();
    };
    match tag {
        "MetaList" => val
            .get("c")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let name = inlines_to_plain_text(&meta_value_to_inlines(item, ctx));
                        (!name.is_empty()).then_some(Author {
                            name,
                            affiliation: None,
                            email: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => {
            let name = inlines_to_plain_text(&meta_value_to_inlines(val, ctx));
            if name.is_empty() {
                Vec::new()
            } else {
                vec![Author {
                    name,
                    affiliation: None,
                    email: None,
                }]
            }
        }
    }
}

fn meta_value_to_string_list(val: &Value, ctx: &mut ConvertContext<'_>) -> Vec<String> {
    if val.get("t").and_then(Value::as_str) == Some("MetaList") {
        return val
            .get("c")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| inlines_to_plain_text(&meta_value_to_inlines(item, ctx)))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
    }
    let single = inlines_to_plain_text(&meta_value_to_inlines(val, ctx));
    if single.is_empty() {
        Vec::new()
    } else {
        vec![single]
    }
}
