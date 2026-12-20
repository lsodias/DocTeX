//! M17 — Promoção de `DisplayMath`, separação de `align`/`gather` e resolução de `\label`.

use crate::pandoc::{ConvertContext, convert_inlines};
use serde_json::Value;
use std::collections::BTreeMap;
use tex2docx_ir::{Block, Inline, LabelEntry};

/// Divide um parágrafo em torno de eventuais `Math(DisplayMath, ...)` para promover
/// equações em destaque diretamente a `Block::MathBlock`.
pub(crate) fn emit_para_with_display_math_split(
    inlines_arr: &[Value],
    style: Option<String>,
    out: &mut Vec<Block>,
    ctx: &mut ConvertContext<'_>,
) {
    let mut pending: Vec<Value> = Vec::new();

    for item in inlines_arr {
        if let Some(display_latex) = extract_display_math(item) {
            flush_pending_paragraph(&mut pending, style.clone(), out, ctx);
            out.extend(parse_display_math_blocks(display_latex, ctx.labels));
        } else {
            pending.push(item.clone());
        }
    }

    flush_pending_paragraph(&mut pending, style, out, ctx);
}

fn flush_pending_paragraph(
    pending: &mut Vec<Value>,
    style: Option<String>,
    out: &mut Vec<Block>,
    ctx: &mut ConvertContext<'_>,
) {
    if pending.is_empty() {
        return;
    }
    let converted = convert_inlines(pending, &[], ctx);
    pending.clear();

    let only_whitespace = converted.iter().all(|inl| match inl {
        Inline::Text { text, .. } => text.trim().is_empty(),
        _ => false,
    });
    if !converted.is_empty() && !only_whitespace {
        out.push(Block::Paragraph {
            style,
            content: converted,
            span: None,
        });
    }
}

fn extract_display_math(node: &Value) -> Option<&str> {
    if node.get("t").and_then(Value::as_str) != Some("Math") {
        return None;
    }
    let arr = node.get("c").and_then(Value::as_array)?;
    if arr.len() < 2 {
        return None;
    }
    if arr[0].get("t").and_then(Value::as_str) == Some("DisplayMath") {
        arr[1].as_str()
    } else {
        None
    }
}

/// Converte um bloco `DisplayMath` em um ou mais `Block::MathBlock`.
///
/// Ambientes multilinhas numerados (`align`, `gather`, `flalign`) com várias linhas são
/// divididos linha a linha preservando o `\label{...}`, `\nonumber`/`\notag` e o número
/// exato do `.aux` de cada linha (para numeração dinâmica individual no Word).
fn parse_display_math_blocks(raw: &str, labels: &BTreeMap<String, LabelEntry>) -> Vec<Block> {
    let trimmed = raw.trim();
    let (env_name, inner_body) = strip_outer_math_environment(trimmed);

    if let Some(ref env) = env_name
        && matches!(env.as_str(), "align" | "gather" | "flalign" | "eqnarray")
    {
        let lines = split_top_level_math_lines(inner_body);
        if lines.len() > 1 {
            let mut blocks = Vec::with_capacity(lines.len());
            for line in lines {
                let suppressed = line.contains("\\nonumber") || line.contains("\\notag");
                let (label, cleaned) = extract_first_label(line);
                let cleaned_latex = cleaned
                    .replace("\\nonumber", "")
                    .replace("\\notag", "")
                    .trim()
                    .to_string();
                if cleaned_latex.is_empty() {
                    continue;
                }
                let numbered = !suppressed;
                let resolved_number = if numbered {
                    label
                        .as_ref()
                        .and_then(|k| labels.get(k))
                        .map(|e| e.resolved_number.clone())
                } else {
                    None
                };
                blocks.push(Block::MathBlock {
                    environment: Some(env.clone()),
                    latex: cleaned_latex,
                    mathml: None,
                    numbered,
                    label: if numbered { label } else { None },
                    resolved_number,
                    span: None,
                });
            }
            if !blocks.is_empty() {
                return blocks;
            }
        }
    }

    let (label, clean_body) = extract_first_label(inner_body);

    let numbered = match (&env_name, &label) {
        (_, Some(_)) => true,
        (Some(env), None) => !env.ends_with('*'),
        (None, None) => false,
    };

    let resolved_number = label
        .as_ref()
        .and_then(|k| labels.get(k))
        .map(|entry| entry.resolved_number.clone());

    let final_latex = match env_name.as_deref() {
        Some("equation" | "equation*") | None => clean_body.trim().to_string(),
        Some(other) => format!(
            "\\begin{{{other}}}\n{}\n\\end{{{other}}}",
            clean_body.trim()
        ),
    };

    vec![Block::MathBlock {
        environment: env_name,
        latex: final_latex,
        mathml: None,
        numbered,
        label,
        resolved_number,
        span: None,
    }]
}

/// Divide linhas por `\\` apenas no nível superior (sem quebrar matrizes aninhadas `\begin{pmatrix}...\end{pmatrix}`).
fn split_top_level_math_lines(body: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    let mut start = 0usize;
    let mut env_depth = 0usize;

    while i < bytes.len() {
        if body[i..].starts_with("\\begin{") {
            env_depth += 1;
            i += "\\begin{".len();
            continue;
        }
        if body[i..].starts_with("\\end{") {
            env_depth = env_depth.saturating_sub(1);
            i += "\\end{".len();
            continue;
        }
        if env_depth == 0 && body[i..].starts_with("\\\\") {
            lines.push(body[start..i].trim());
            i += 2;
            // Pula espaçamento opcional `\\[4pt]`
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len()
                && bytes[i] == b'['
                && let Some(rel_close) = body[i..].find(']')
            {
                i += rel_close + 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }

    let tail = body[start..].trim();
    if !tail.is_empty() {
        lines.push(tail);
    }
    lines
}

fn strip_outer_math_environment(input: &str) -> (Option<String>, &str) {
    let Some(rest) = input.strip_prefix("\\begin{") else {
        return (None, input);
    };
    let Some(close) = rest.find('}') else {
        return (None, input);
    };
    let env = &rest[..close];
    let end_tag = format!("\\end{{{env}}}");
    if let Some(body_with_prefix) = input.strip_suffix(&end_tag) {
        let prefix_len = "\\begin{".len() + env.len() + 1;
        return (Some(env.to_string()), body_with_prefix[prefix_len..].trim());
    }
    (None, input)
}

fn extract_first_label(input: &str) -> (Option<String>, String) {
    let needle = "\\label{";
    let Some(start) = input.find(needle) else {
        return (None, input.to_string());
    };
    let after = start + needle.len();
    let Some(rel_end) = input[after..].find('}') else {
        return (None, input.to_string());
    };
    let label = input[after..after + rel_end].trim().to_string();
    let mut cleaned = String::with_capacity(input.len());
    cleaned.push_str(&input[..start]);
    cleaned.push_str(&input[after + rel_end + 1..]);
    (Some(label), cleaned)
}
