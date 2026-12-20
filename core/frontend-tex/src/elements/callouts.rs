//! M13 — Caixas de destaque e contentores (`tcolorbox`, `mdframed`, `framed`, `shaded`, `\fbox`).
//!
//! Converte ambientes e comandos de caixa em marcadores preservados pelo Pandoc, mantendo
//! o título rico e todos os blocos internos (parágrafos, listas, matemática, notas de rodapé)
//! intactos para reconstrução limpa em [`Block::Callout`].

use crate::colors_and_tables::ColorPalette;
use std::collections::BTreeMap;
use tex2docx_ir::{Block, Inline};

const PREFIX_CALLOUT_START: &str = "TEX2DOCXCALLOUTSTART";
const MARKER_CALLOUT_END: &str = "TEX2DOCXCALLOUTEND";
const MARKER_CALLOUT_TITLE_START: &str = "TEX2DOCXCALLOUTTITLESTART";
const MARKER_CALLOUT_TITLE_END: &str = "TEX2DOCXCALLOUTTITLEEND";

/// Metadados extraídos das opções de uma caixa LaTeX (`tcolorbox`, `mdframed`, `framed`, `\fbox`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CalloutSpec {
    pub frame_color: Option<String>,
    pub bg_color: Option<String>,
    pub label: Option<String>,
    pub compact: bool,
}

/// Reescreve ambientes `tcolorbox`, `mdframed`, `framed`, `shaded` e `\fbox`/`\framebox`
/// isolados em parágrafo para marcadores estáveis que o Pandoc preserva junto com o conteúdo rico.
pub(crate) fn rewrite_callouts_for_pandoc(
    tex: &str,
    palette: &ColorPalette,
) -> (String, BTreeMap<String, CalloutSpec>) {
    let mut specs = BTreeMap::new();
    let mut next_id = 1usize;

    let body_offset = tex.find("\\begin{document}").unwrap_or(0);
    let preamble = &tex[..body_offset];
    let body = &tex[body_offset..];

    let rewritten_body = rewrite_body_callouts(body, palette, &mut specs, &mut next_id);

    let mut out = String::with_capacity(tex.len() + 128);
    out.push_str(preamble);
    out.push_str(&rewritten_body);
    (out, specs)
}

fn rewrite_body_callouts(
    body: &str,
    palette: &ColorPalette,
    specs: &mut BTreeMap<String, CalloutSpec>,
    next_id: &mut usize,
) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    let mut cursor = 0usize;

    while cursor < body.len() {
        let next_verb = find_next_verbatim_begin(&body[cursor..]).map(|(r, env)| (cursor + r, env));
        let next_env = find_next_callout_env(&body[cursor..]).map(|(r, env)| (cursor + r, env));
        let next_fbox = find_next_standalone_fbox(&body[cursor..]).map(|r| cursor + r);

        // Prioridade pela menor posição no texto
        let earliest_callout = match (next_env, next_fbox) {
            (Some((ep, env)), Some(fp)) if ep <= fp => Some((ep, Some(env))),
            (Some(_), Some(fp)) => Some((fp, None)),
            (Some((ep, env)), None) => Some((ep, Some(env))),
            (None, Some(fp)) => Some((fp, None)),
            (None, None) => None,
        };

        if let Some((v_pos, v_env)) = next_verb
            && earliest_callout.is_none_or(|(cp, _)| v_pos < cp)
        {
            let end_tag = format!("\\end{{{v_env}}}");
            if let Some(rel_end) = body[v_pos..].find(&end_tag) {
                let end = v_pos + rel_end + end_tag.len();
                out.push_str(&body[cursor..end]);
                cursor = end;
                continue;
            }
            out.push_str(&body[cursor..]);
            break;
        }

        let Some((pos, env_opt)) = earliest_callout else {
            out.push_str(&body[cursor..]);
            break;
        };

        out.push_str(&body[cursor..pos]);

        if let Some(env) = env_opt {
            let begin_tag = format!("\\begin{{{env}}}");
            let after_begin = pos + begin_tag.len();
            let Some((inner_end, full_end)) = find_matching_env_end(body, pos, env) else {
                out.push_str(&body[pos..]);
                break;
            };

            let mut content_start = after_begin;
            let ws_after = skip_ws(body, content_start);
            let mut opts_str = "";
            if ws_after < inner_end
                && body.as_bytes()[ws_after] == b'['
                && let Some((opt_inner, opt_end)) = parse_bracket_inner(body, ws_after)
                && opt_end <= inner_end
            {
                opts_str = opt_inner;
                content_start = opt_end;
            }

            let inner_raw = &body[content_start..inner_end];
            // Processa recursivamente caixas aninhadas no interior
            let inner_rewritten = rewrite_body_callouts(inner_raw, palette, specs, next_id);

            let (title_latex, spec) = parse_callout_options(env, opts_str, palette);
            let id = format!("{:03}", *next_id);
            *next_id += 1;
            specs.insert(id.clone(), spec);

            emit_rewritten_callout(&mut out, &id, title_latex.as_deref(), &inner_rewritten);
            cursor = full_end;
        } else {
            // Standalone `\fbox{...}` ou `\framebox[...][...]{...}`
            if let Some((inner_raw, full_end)) = parse_fbox_invocation(body, pos) {
                let id = format!("{:03}", *next_id);
                *next_id += 1;
                specs.insert(
                    id.clone(),
                    CalloutSpec {
                        frame_color: Some("333333".to_string()),
                        bg_color: Some("FFFFFF".to_string()),
                        label: None,
                        compact: true,
                    },
                );
                emit_rewritten_callout(&mut out, &id, None, inner_raw.trim());
                cursor = full_end;
            } else {
                out.push_str(&body[pos..pos + 1]);
                cursor = pos + 1;
            }
        }
    }

    out
}

fn emit_rewritten_callout(out: &mut String, id: &str, title_latex: Option<&str>, inner_body: &str) {
    out.push_str("\n\n");
    out.push_str(PREFIX_CALLOUT_START);
    out.push_str(id);
    out.push_str("\n\n");
    if let Some(title) = title_latex
        && !title.trim().is_empty()
    {
        out.push_str(MARKER_CALLOUT_TITLE_START);
        out.push_str("\n\n");
        out.push_str(title.trim());
        out.push_str("\n\n");
        out.push_str(MARKER_CALLOUT_TITLE_END);
        out.push_str("\n\n");
    }
    out.push_str(inner_body.trim());
    out.push_str("\n\n");
    out.push_str(MARKER_CALLOUT_END);
    out.push_str("\n\n");
}

fn parse_callout_options(
    env: &str,
    opts_str: &str,
    palette: &ColorPalette,
) -> (Option<String>, CalloutSpec) {
    let mut title_latex: Option<String> = None;
    let mut frame_color: Option<String> = None;
    let mut bg_color: Option<String> = None;
    let mut label: Option<String> = None;

    for (raw_key, raw_val) in split_top_level_kvs(opts_str) {
        let key = raw_key.trim().to_ascii_lowercase();
        let val = strip_outer_braces(raw_val.trim());
        match key.as_str() {
            "title" | "frametitle" => {
                if !val.is_empty() {
                    title_latex = Some(val.to_string());
                }
            }
            "colframe" | "linecolor" | "frametitlebackgroundcolor" => {
                if let Some(hex) = palette.resolve_hex(val) {
                    frame_color = Some(hex);
                }
            }
            "colback" | "backgroundcolor" => {
                if let Some(hex) = palette.resolve_hex(val) {
                    bg_color = Some(hex);
                }
            }
            "label" if !val.is_empty() => {
                label = Some(val.to_string());
            }
            _ => {}
        }
    }

    // Cores padrão fieis aos pacotes LaTeX quando omitidas
    if frame_color.is_none() {
        frame_color = Some(match env {
            "tcolorbox" => "404040".to_string(),
            "shaded" => "CBD5E0".to_string(),
            _ => "4A5568".to_string(),
        });
    }
    if bg_color.is_none() {
        bg_color = Some(match env {
            "tcolorbox" | "shaded" => "F5F5F5".to_string(),
            _ => "FFFFFF".to_string(),
        });
    }

    (
        title_latex,
        CalloutSpec {
            frame_color,
            bg_color,
            label,
            compact: false,
        },
    )
}

/// Agrupa blocos entre marcadores `TEX2DOCXCALLOUTSTART<id>` e `TEX2DOCXCALLOUTEND`
/// em nós [`Block::Callout`], preservando blocos aninhados (inclusive caixas dentro de caixas).
pub(crate) fn fold_callout_blocks(
    blocks: Vec<Block>,
    specs: &BTreeMap<String, CalloutSpec>,
) -> Vec<Block> {
    if specs.is_empty() {
        return blocks;
    }
    let mut iter = blocks.into_iter().peekable();
    fold_callout_stream(&mut iter, specs, false)
}

fn fold_callout_stream<I>(
    iter: &mut std::iter::Peekable<I>,
    specs: &BTreeMap<String, CalloutSpec>,
    stop_at_end_marker: bool,
) -> Vec<Block>
where
    I: Iterator<Item = Block>,
{
    let mut out = Vec::new();
    while let Some(block) = iter.next() {
        if stop_at_end_marker && is_marker_paragraph(&block, MARKER_CALLOUT_END) {
            break;
        }
        if let Some(id) = extract_callout_start_id(&block) {
            let mut title: Option<Vec<Inline>> = None;
            if iter
                .peek()
                .is_some_and(|b| is_marker_paragraph(b, MARKER_CALLOUT_TITLE_START))
            {
                let _ = iter.next(); // consome TITLE_START
                let mut title_inlines = Vec::new();
                for tb in iter.by_ref() {
                    if is_marker_paragraph(&tb, MARKER_CALLOUT_TITLE_END) {
                        break;
                    }
                    if let Block::Paragraph { content, .. } = tb {
                        if !title_inlines.is_empty() {
                            title_inlines.push(Inline::plain(" "));
                        }
                        title_inlines.extend(content);
                    }
                }
                if !title_inlines.is_empty() {
                    title = Some(title_inlines);
                }
            }

            let body = fold_callout_stream(iter, specs, true);
            let spec = specs.get(&id).cloned().unwrap_or_default();
            out.push(Block::Callout {
                title,
                frame_color: spec.frame_color,
                bg_color: spec.bg_color,
                label: spec.label,
                compact: spec.compact,
                body,
                span: None,
            });
            continue;
        }

        // Propaga dobramento também dentro de listas e teoremas
        let folded = match block {
            Block::List {
                ordered,
                items,
                span,
            } => Block::List {
                ordered,
                items: items
                    .into_iter()
                    .map(|item| fold_callout_blocks(item, specs))
                    .collect(),
                span,
            },
            Block::Theorem {
                kind,
                title,
                numbered,
                label,
                body,
                span,
            } => Block::Theorem {
                kind,
                title,
                numbered,
                label,
                body: fold_callout_blocks(body, specs),
                span,
            },
            other => other,
        };
        out.push(folded);
    }
    out
}

fn single_plain_marker(block: &Block) -> Option<&str> {
    let Block::Paragraph { content, .. } = block else {
        return None;
    };
    if content.len() != 1 {
        return None;
    }
    if let Inline::Text { text, .. } = &content[0] {
        Some(text.trim())
    } else {
        None
    }
}

fn is_marker_paragraph(block: &Block, expected: &str) -> bool {
    single_plain_marker(block) == Some(expected)
}

fn extract_callout_start_id(block: &Block) -> Option<String> {
    let marker = single_plain_marker(block)?;
    let rest = marker.strip_prefix(PREFIX_CALLOUT_START)?;
    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
        Some(rest.to_string())
    } else {
        None
    }
}

fn find_next_callout_env(slice: &str) -> Option<(usize, &'static str)> {
    const CALLOUT_ENVS: &[&str] = &["tcolorbox", "mdframed", "framed", "shaded"];
    let mut best: Option<(usize, &'static str)> = None;
    for &env in CALLOUT_ENVS {
        let needle = format!("\\begin{{{env}}}");
        if let Some(pos) = slice.find(&needle)
            && !is_inside_line_comment(slice, pos)
            && best.is_none_or(|(b_pos, _)| pos < b_pos)
        {
            best = Some((pos, env));
        }
    }
    best
}

fn find_next_standalone_fbox(slice: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    for needle in ["\\fbox", "\\framebox"] {
        let mut cursor = 0usize;
        while let Some(rel) = slice[cursor..].find(needle) {
            let pos = cursor + rel;
            let after = pos + needle.len();
            if is_inside_line_comment(slice, pos)
                || slice
                    .as_bytes()
                    .get(after)
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                cursor = after;
                continue;
            }
            // Só promove `\fbox`/`\framebox` para Block::Callout quando está isolado na linha
            // (para não quebrar `\fbox{x}` inline no meio de uma frase)
            if is_standalone_on_line(slice, pos)
                && let Some((_, end_pos)) = parse_fbox_invocation(slice, pos)
                && is_line_tail_empty(slice, end_pos)
            {
                if best.is_none_or(|b| pos < b) {
                    best = Some(pos);
                }
                break;
            }
            cursor = after;
        }
    }
    best
}

fn is_standalone_on_line(slice: &str, pos: usize) -> bool {
    let line_start = slice[..pos].rfind('\n').map_or(0, |i| i + 1);
    let prefix = slice[line_start..pos].trim();
    prefix.is_empty() || prefix == "\\noindent"
}

fn is_line_tail_empty(slice: &str, pos: usize) -> bool {
    let line_end = slice[pos..].find('\n').map_or(slice.len(), |r| pos + r);
    let tail = slice[pos..line_end].trim();
    tail.is_empty() || tail.starts_with('%')
}

fn parse_fbox_invocation(s: &str, start: usize) -> Option<(&str, usize)> {
    let after_cmd = if s[start..].starts_with("\\framebox") {
        start + "\\framebox".len()
    } else if s[start..].starts_with("\\fbox") {
        start + "\\fbox".len()
    } else {
        return None;
    };

    let mut pos = skip_ws(s, after_cmd);
    // `\framebox[width][pos]{content}` pode ter até 2 argumentos opcionais `[...]`
    for _ in 0..2 {
        if pos < s.len()
            && s.as_bytes()[pos] == b'['
            && let Some((_, opt_end)) = parse_bracket_inner(s, pos)
        {
            pos = skip_ws(s, opt_end);
        } else {
            break;
        }
    }

    parse_braced_inner(s, pos)
}

fn find_next_verbatim_begin(slice: &str) -> Option<(usize, &'static str)> {
    const VERB_ENVS: &[&str] = &["verbatim", "lstlisting", "minted"];
    let mut best: Option<(usize, &'static str)> = None;
    for &env in VERB_ENVS {
        let needle = format!("\\begin{{{env}}}");
        if let Some(pos) = slice.find(&needle)
            && !is_inside_line_comment(slice, pos)
            && best.is_none_or(|(b_pos, _)| pos < b_pos)
        {
            best = Some((pos, env));
        }
    }
    best
}

/// Retorna `(indice_inicio_do_\end, indice_apos_\end{env})`.
fn find_matching_env_end(text: &str, start: usize, env: &str) -> Option<(usize, usize)> {
    let begin_tag = format!("\\begin{{{env}}}");
    let end_tag = format!("\\end{{{env}}}");
    let mut depth = 0usize;
    let mut pos = start;

    while pos < text.len() {
        let next_begin = text[pos..].find(&begin_tag).map(|r| pos + r);
        let next_end = text[pos..].find(&end_tag).map(|r| pos + r);
        match (next_begin, next_end) {
            (Some(b), Some(e)) if b < e => {
                depth += 1;
                pos = b + begin_tag.len();
            }
            (_, Some(e)) => {
                depth = depth.saturating_sub(1);
                pos = e + end_tag.len();
                if depth == 0 {
                    return Some((e, pos));
                }
            }
            _ => return None,
        }
    }
    None
}

fn is_inside_line_comment(slice: &str, pos: usize) -> bool {
    let line_start = slice[..pos].rfind('\n').map_or(0, |i| i + 1);
    let bytes = &slice.as_bytes()[line_start..pos];
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'%' {
            return true;
        }
        i += 1;
    }
    false
}

fn skip_ws(s: &str, mut pos: usize) -> usize {
    let bytes = s.as_bytes();
    while pos < bytes.len() {
        if bytes[pos].is_ascii_whitespace() {
            pos += 1;
        } else if bytes[pos] == b'%' {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
        } else {
            break;
        }
    }
    pos
}

fn parse_braced_inner(s: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = s.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'{' {
            depth += 1;
        } else if bytes[i] == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some((&s[start + 1..i], i + 1));
            }
        }
        i += 1;
    }
    None
}

fn parse_bracket_inner(s: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = s.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        match bytes[i] {
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'[' if brace_depth == 0 => bracket_depth += 1,
            b']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    return Some((&s[start + 1..i], i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_top_level_kvs(opts: &str) -> Vec<(&str, &str)> {
    let mut pairs = Vec::new();
    let bytes = opts.as_bytes();
    let mut start = 0usize;
    let mut brace_depth = 0usize;
    let mut i = 0usize;

    while i <= bytes.len() {
        let is_sep = i == bytes.len() || (bytes[i] == b',' && brace_depth == 0);
        if is_sep {
            let chunk = opts[start..i].trim();
            if let Some((k, v)) = chunk.split_once('=') {
                pairs.push((k, v));
            }
            start = i + 1;
        } else if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 1;
        } else if bytes[i] == b'{' {
            brace_depth += 1;
        } else if bytes[i] == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
        }
        i += 1;
    }
    pairs
}

fn strip_outer_braces(s: &str) -> &str {
    if let Some(inner) = s.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        // Só remove se as chaves externas fecharem exatamente o grupo inteiro
        let mut depth = 0i32;
        for (idx, b) in inner.bytes().enumerate() {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth < 0 && idx < inner.len() {
                        return s;
                    }
                }
                _ => {}
            }
        }
        if depth == 0 {
            return inner.trim();
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_tcolorbox_with_title_xcolor_and_ignores_verbatim() {
        let tex = r#"
\documentclass{article}
\usepackage{xcolor}
\definecolor{brandblue}{HTML}{1F4E79}
\definecolor{brandbg}{HTML}{EBF3FA}
\begin{document}
\begin{verbatim}
\begin{tcolorbox}[title=Ignorar]
nao deve virar callout
\end{tcolorbox}
\end{verbatim}
\begin{tcolorbox}[colback=brandbg, colframe=brandblue, title={Resumo \textbf{T\'ecnico}}]
Primeiro par\'agrafo.
\end{tcolorbox}
\fbox{Caixa simples isolada}
\end{document}
"#;
        let palette = ColorPalette::from_tex(tex);
        let (rewritten, specs) = rewrite_callouts_for_pandoc(tex, &palette);

        assert_eq!(specs.len(), 2);
        assert_eq!(specs["001"].frame_color.as_deref(), Some("1F4E79"));
        assert_eq!(specs["001"].bg_color.as_deref(), Some("EBF3FA"));
        assert!(!specs["001"].compact);
        assert_eq!(specs["002"].frame_color.as_deref(), Some("333333"));
        assert_eq!(specs["002"].bg_color.as_deref(), Some("FFFFFF"));
        assert!(specs["002"].compact);

        assert!(rewritten.contains("TEX2DOCXCALLOUTSTART001"));
        assert!(rewritten.contains("TEX2DOCXCALLOUTTITLESTART"));
        assert!(rewritten.contains("Resumo \\textbf{T\\'ecnico}"));
        assert!(rewritten.contains("TEX2DOCXCALLOUTSTART002"));
        assert!(rewritten.contains("\\begin{tcolorbox}[title=Ignorar]"));
    }

    #[test]
    fn folds_callout_blocks_preserving_nested_structure() {
        let mut specs = BTreeMap::new();
        specs.insert(
            "001".to_string(),
            CalloutSpec {
                frame_color: Some("1F4E79".to_string()),
                bg_color: Some("EBF3FA".to_string()),
                label: Some("box:1".to_string()),
                compact: false,
            },
        );
        let raw_blocks = vec![
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("TEX2DOCXCALLOUTSTART001")],
                span: None,
            },
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("TEX2DOCXCALLOUTTITLESTART")],
                span: None,
            },
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Nota Importante")],
                span: None,
            },
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("TEX2DOCXCALLOUTTITLEEND")],
                span: None,
            },
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Corpo da caixa.")],
                span: None,
            },
            Block::Paragraph {
                style: None,
                content: vec![Inline::plain("TEX2DOCXCALLOUTEND")],
                span: None,
            },
        ];

        let folded = fold_callout_blocks(raw_blocks, &specs);
        assert_eq!(folded.len(), 1);
        match &folded[0] {
            Block::Callout {
                title,
                frame_color,
                bg_color,
                label,
                body,
                ..
            } => {
                assert_eq!(
                    title.as_deref(),
                    Some(&[Inline::plain("Nota Importante")][..])
                );
                assert_eq!(frame_color.as_deref(), Some("1F4E79"));
                assert_eq!(bg_color.as_deref(), Some("EBF3FA"));
                assert_eq!(label.as_deref(), Some("box:1"));
                assert_eq!(body.len(), 1);
            }
            other => panic!("esperava Block::Callout, recebeu {other:?}"),
        }
    }
}
