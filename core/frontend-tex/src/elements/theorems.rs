//! M14 — Detecção e normalização de teoremas, lemas, definições e provas (`amsthm`).

use tex2docx_ir::{Block, Inline, TextMark};

pub(crate) fn detect_theorem_class(classes: &[String]) -> Option<&'static str> {
    for c in classes {
        match c.to_ascii_lowercase().as_str() {
            "theorem" => return Some("Theorem"),
            "lemma" => return Some("Lemma"),
            "proposition" => return Some("Proposition"),
            "corollary" => return Some("Corollary"),
            "definition" => return Some("Definition"),
            "proof" => return Some("Proof"),
            "remark" => return Some("Remark"),
            _ => {}
        }
    }
    None
}

/// Remove o cabeçalho estático injetado pelo Pandoc dentro de ambientes `amsthm`
/// (ex.: `Strong("Teorema 1") + " (Pitágoras). "` ou `Emph("Proof.")`) para que o Emissor OOXML
/// gere numeração dinâmica real (`SEQ Theorem`) sem duplicação.
pub(crate) fn extract_theorem_header_and_clean_body(
    default_kind: &str,
    mut body: Vec<Block>,
) -> (String, Option<Vec<Inline>>, Vec<Block>) {
    let mut kind = default_kind.to_string();
    let mut title: Option<Vec<Inline>> = None;

    if let Some(Block::Paragraph { content, .. }) = body.first_mut()
        && !content.is_empty()
    {
        if default_kind == "Proof" {
            // Pandoc emite `Emph("Proof.")` (ou título customizado do `proof`) no início
            if let Inline::Text { text, marks, .. } = &content[0]
                && marks.contains(&TextMark::Italic)
                && text.trim().ends_with('.')
            {
                let label_clean = text.trim().trim_end_matches('.').trim();
                if !label_clean.is_empty() {
                    kind = label_clean.to_string();
                }
                content.remove(0);
                if let Some(Inline::Text { text: next_t, .. }) = content.first_mut() {
                    *next_t = next_t.trim_start().to_string();
                }
            }
        } else if let Inline::Text { text, marks, .. } = &content[0]
            && marks.contains(&TextMark::Bold)
        {
            // Ex.: "Teorema 1" ou "Teorema 1." ou "Lema 2"
            let raw_head = text.trim().trim_end_matches('.');
            let mut parts: Vec<&str> = raw_head.split_whitespace().collect();
            if parts.len() >= 2
                && parts
                    .last()
                    .is_some_and(|tok| tok.chars().all(|c| c.is_ascii_digit() || c == '.'))
            {
                parts.pop();
            }
            let extracted_kind = parts.join(" ");
            if !extracted_kind.is_empty() {
                kind = extracted_kind;
            }
            content.remove(0);

            // Verifica se o próximo texto começa com `(Título). ` ou `. `
            if let Some(Inline::Text { text: next_t, .. }) = content.first_mut() {
                let trimmed = next_t.trim_start();
                if let Some(after_paren) = trimmed.strip_prefix('(')
                    && let Some(close_idx) = after_paren.find(").")
                {
                    let extracted_title = after_paren[..close_idx].trim();
                    if !extracted_title.is_empty() {
                        title = Some(vec![Inline::plain(extracted_title)]);
                    }
                    *next_t = after_paren[close_idx + 2..].trim_start().to_string();
                } else if let Some(after_dot) = trimmed.strip_prefix('.') {
                    *next_t = after_dot.trim_start().to_string();
                } else {
                    *next_t = trimmed.to_string();
                }
            }
        }
        content.retain(|inl| !matches!(inl, Inline::Text { text, .. } if text.is_empty()));
    }

    (kind, title, body)
}
