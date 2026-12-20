//! Parser rico de arquivos `.bbl` (BibTeX `\bibitem`) preservando itálico, negrito e código.

use crate::aux_parser::read_braced_group;
use tex2docx_ir::{BibliographyEntry, Inline, TextMark};

/// Extrai entradas `\bibitem[label]{key} texto...` de um arquivo `.bbl`.
pub fn parse_bbl(bbl_content: &str) -> Vec<BibliographyEntry> {
    let mut entries = Vec::new();
    let needle = "\\bibitem";
    let mut starts = Vec::new();

    let mut search_from = 0;
    while let Some(rel) = bbl_content[search_from..].find(needle) {
        let abs = search_from + rel;
        starts.push(abs);
        search_from = abs + needle.len();
    }

    for (idx, &start) in starts.iter().enumerate() {
        let mut cursor = start + needle.len();
        let end_of_entry = if idx + 1 < starts.len() {
            starts[idx + 1]
        } else {
            bbl_content[start..]
                .find("\\end{thebibliography}")
                .map_or(bbl_content.len(), |rel| start + rel)
        };

        // Rótulo opcional `[...]`
        let opt_label = read_bracket_group(bbl_content, cursor).map(|(lbl, next)| {
            cursor = next;
            strip_simple_latex(lbl.trim())
        });

        let Some((key, after_key)) = read_braced_group(bbl_content, cursor) else {
            continue;
        };

        let raw_body = &bbl_content[after_key.min(end_of_entry)..end_of_entry];
        let content = parse_bbl_inlines(raw_body);
        if !key.trim().is_empty() {
            entries.push(BibliographyEntry {
                key: key.trim().to_string(),
                label: opt_label.filter(|s| !s.is_empty()),
                content,
            });
        }
    }

    entries
}

/// Converte texto LaTeX de um `\bibitem` em `Vec<Inline>` estruturados (preservando `\emph`, `{\em ...}`, `\textbf`, `\texttt`).
pub fn parse_bbl_inlines(raw: &str) -> Vec<Inline> {
    let normalized = raw
        .replace("\\newblock", " ")
        .replace("~", " ")
        .replace("\\,", " ")
        .replace("``", "“")
        .replace("''", "”")
        .replace("--", "–")
        .replace("\\&", "&")
        .replace("\\TeX{}", "TeX")
        .replace("\\TeX", "TeX")
        .replace("\\LaTeX{}", "LaTeX")
        .replace("\\LaTeX", "LaTeX");

    let mut out = Vec::new();
    parse_segment(&normalized, &[], &mut out);
    normalize_inlines_whitespace(out)
}

fn parse_segment(input: &str, marks: &[TextMark], out: &mut Vec<Inline>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut buf = String::new();

    let flush = |buf: &mut String, out: &mut Vec<Inline>| {
        if !buf.is_empty() {
            out.push(Inline::Text {
                text: std::mem::take(buf),
                marks: marks.to_vec(),
                color: None,
            });
        }
    };

    while i < bytes.len() {
        let ch = input[i..].chars().next().unwrap();
        match ch {
            '{' => {
                if let Some((group, next_i)) = read_braced_group(input, i) {
                    let trimmed = group.trim_start();
                    if let Some(rest) = trimmed
                        .strip_prefix("\\em ")
                        .or_else(|| trimmed.strip_prefix("\\it "))
                        .or_else(|| trimmed.strip_prefix("\\itshape "))
                    {
                        flush(&mut buf, out);
                        let mut m = marks.to_vec();
                        if !m.contains(&TextMark::Italic) {
                            m.push(TextMark::Italic);
                        }
                        parse_segment(rest, &m, out);
                    } else if let Some(rest) = trimmed
                        .strip_prefix("\\bf ")
                        .or_else(|| trimmed.strip_prefix("\\bfseries "))
                    {
                        flush(&mut buf, out);
                        let mut m = marks.to_vec();
                        if !m.contains(&TextMark::Bold) {
                            m.push(TextMark::Bold);
                        }
                        parse_segment(rest, &m, out);
                    } else if let Some(rest) = trimmed.strip_prefix("\\tt ") {
                        flush(&mut buf, out);
                        let mut m = marks.to_vec();
                        if !m.contains(&TextMark::Code) {
                            m.push(TextMark::Code);
                        }
                        parse_segment(rest, &m, out);
                    } else {
                        flush(&mut buf, out);
                        parse_segment(&group, marks, out);
                    }
                    i = next_i;
                    continue;
                }
                i += 1;
            }
            '\\' => {
                // Lê nome do comando
                let cmd_start = i + 1;
                let mut cmd_end = cmd_start;
                while cmd_end < bytes.len() && bytes[cmd_end].is_ascii_alphabetic() {
                    cmd_end += 1;
                }
                if cmd_end == cmd_start {
                    // Escape de 1 caractere (ex.: \_, \{, \}, \%)
                    if cmd_start < bytes.len() {
                        let esc = input[cmd_start..].chars().next().unwrap();
                        buf.push(esc);
                        i = cmd_start + esc.len_utf8();
                    } else {
                        i += 1;
                    }
                    continue;
                }
                let cmd = &input[cmd_start..cmd_end];
                match cmd {
                    "emph" | "textit" => {
                        if let Some((arg, next_i)) = read_braced_group(input, cmd_end) {
                            flush(&mut buf, out);
                            let mut m = marks.to_vec();
                            if !m.contains(&TextMark::Italic) {
                                m.push(TextMark::Italic);
                            }
                            parse_segment(&arg, &m, out);
                            i = next_i;
                            continue;
                        }
                    }
                    "textbf" => {
                        if let Some((arg, next_i)) = read_braced_group(input, cmd_end) {
                            flush(&mut buf, out);
                            let mut m = marks.to_vec();
                            if !m.contains(&TextMark::Bold) {
                                m.push(TextMark::Bold);
                            }
                            parse_segment(&arg, &m, out);
                            i = next_i;
                            continue;
                        }
                    }
                    "texttt" | "url" => {
                        if let Some((arg, next_i)) = read_braced_group(input, cmd_end) {
                            flush(&mut buf, out);
                            let mut m = marks.to_vec();
                            if !m.contains(&TextMark::Code) {
                                m.push(TextMark::Code);
                            }
                            parse_segment(&arg, &m, out);
                            i = next_i;
                            continue;
                        }
                    }
                    "textsc" => {
                        if let Some((arg, next_i)) = read_braced_group(input, cmd_end) {
                            flush(&mut buf, out);
                            let mut m = marks.to_vec();
                            if !m.contains(&TextMark::Smallcaps) {
                                m.push(TextMark::Smallcaps);
                            }
                            parse_segment(&arg, &m, out);
                            i = next_i;
                            continue;
                        }
                    }
                    "newblock" | "relax" | "protect" => {}
                    _ => {
                        // Desembrulha argumento se houver, ignorando macro desconhecida simples
                        if let Some((arg, next_i)) = read_braced_group(input, cmd_end) {
                            flush(&mut buf, out);
                            parse_segment(&arg, marks, out);
                            i = next_i;
                            continue;
                        }
                    }
                }
                i = cmd_end;
            }
            '\n' | '\r' | '\t' => {
                buf.push(' ');
                i += ch.len_utf8();
            }
            _ => {
                buf.push(ch);
                i += ch.len_utf8();
            }
        }
    }

    flush(&mut buf, out);
}

fn normalize_inlines_whitespace(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut merged: Vec<Inline> = Vec::new();
    for inl in inlines {
        if let Inline::Text { text, marks, color } = inl {
            let mut collapsed = String::with_capacity(text.len());
            let mut prev_space = false;
            for ch in text.chars() {
                if ch.is_whitespace() {
                    if !prev_space {
                        collapsed.push(' ');
                        prev_space = true;
                    }
                } else {
                    collapsed.push(ch);
                    prev_space = false;
                }
            }
            if collapsed.is_empty() {
                continue;
            }
            if let Some(Inline::Text {
                text: prev_text,
                marks: prev_marks,
                color: prev_color,
            }) = merged.last_mut()
                && *prev_marks == marks
                && *prev_color == color
            {
                if prev_text.ends_with(' ') && collapsed.starts_with(' ') {
                    prev_text.push_str(&collapsed[1..]);
                } else {
                    prev_text.push_str(&collapsed);
                }
                continue;
            }
            merged.push(Inline::Text {
                text: collapsed,
                marks,
                color,
            });
        } else {
            merged.push(inl);
        }
    }

    // Remove espaço inicial da primeira run e espaço final da última
    if let Some(Inline::Text { text, .. }) = merged.first_mut() {
        let trimmed = text.trim_start().to_string();
        *text = trimmed;
    }
    if let Some(Inline::Text { text, .. }) = merged.last_mut() {
        let trimmed = text.trim_end().to_string();
        *text = trimmed;
    }
    merged.retain(|inl| !matches!(inl, Inline::Text { text, .. } if text.is_empty()));
    merged
}

fn strip_simple_latex(s: &str) -> String {
    s.replace(['{', '}'], "")
        .replace('~', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_bracket_group(input: &str, mut start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    if start >= bytes.len() || bytes[start] != b'[' {
        return None;
    }

    let mut depth: usize = 0;
    let mut brace_depth: usize = 0;
    let content_start = start + 1;
    let mut i = start;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        match b {
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'[' if brace_depth == 0 => depth += 1,
            b']' if brace_depth == 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some((input[content_start..i].to_string(), i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }

    None
}
