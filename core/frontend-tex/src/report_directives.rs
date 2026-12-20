//! Extração de diretivas de relatórios corporativos (`fancyhdr`, `\pagestyle`) e
//! reescrita segura de comandos estruturais descartados pelo Pandoc (`\tableofcontents`,
//! `\listoffigures`, `\listoftables`, `\newpage`, `\clearpage`, `\cleardoublepage`, `\pagebreak`).

use tex2docx_ir::HeaderFooterConfig;

pub const MARKER_TOC: &str = "TEX2DOCXMARKERTOC";
pub const MARKER_LOF: &str = "TEX2DOCXMARKERLOF";
pub const MARKER_LOT: &str = "TEX2DOCXMARKERLOT";
pub const MARKER_PAGE_BREAK: &str = "TEX2DOCXMARKERPAGEBREAK";

const VERBATIM_ENVS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "lstlisting",
    "minted",
    "Verbatim",
    "BVerbatim",
    "LVerbatim",
];

/// Extrai a configuração de cabeçalho e rodapé a partir de comandos `fancyhdr` e `\pagestyle`.
///
/// Retorna `None` quando o documento não declara personalização de cabeçalho/rodapé,
/// preservando 100% o comportamento padrão (`plain`) dos documentos existentes.
pub fn extract_header_footer_config(input: &str) -> Option<HeaderFooterConfig> {
    let bytes = input.as_bytes();
    let mut cfg = HeaderFooterConfig::default();
    let mut touched = false;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'\\' {
            if i + 1 >= bytes.len() {
                break;
            }
            if !bytes[i + 1].is_ascii_alphabetic() {
                let ch = input[i + 1..].chars().next().unwrap();
                i += 1 + ch.len_utf8();
                continue;
            }
            let cmd_start = i + 1;
            let mut cmd_end = cmd_start;
            while cmd_end < bytes.len() && bytes[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd = &input[cmd_start..cmd_end];

            if cmd == "begin"
                && let Some(env_end) = try_skip_verbatim_env(input, i)
            {
                i = env_end;
                continue;
            }
            if (cmd == "verb" || cmd == "lstinline")
                && let Some(end_pos) = try_skip_inline_verbatim(input, cmd_end, cmd)
            {
                i = end_pos;
                continue;
            }

            match cmd {
                "pagestyle" => {
                    let pos = skip_ws_and_comments(input, cmd_end);
                    if let Some((style, end_pos)) = parse_braced_group(input, pos) {
                        match style.trim() {
                            "fancy" => {
                                touched = true;
                                cfg.header_rule = true;
                                cfg.suppress_footer = false;
                            }
                            "empty" => {
                                touched = true;
                                cfg.header_left = None;
                                cfg.header_center = None;
                                cfg.header_right = None;
                                cfg.footer_left = None;
                                cfg.footer_center = None;
                                cfg.footer_right = None;
                                cfg.header_rule = false;
                                cfg.footer_rule = false;
                                cfg.suppress_footer = true;
                            }
                            _ => {}
                        }
                        i = end_pos;
                        continue;
                    }
                }
                "fancyhf" => {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    let mut selector = String::new();
                    if pos < bytes.len()
                        && bytes[pos] == b'['
                        && let Some((sel, after_sel)) = parse_bracket_group(input, pos)
                    {
                        selector = sel;
                        pos = skip_ws_and_comments(input, after_sel);
                    }
                    if let Some((raw_val, end_pos)) = parse_braced_group(input, pos) {
                        touched = true;
                        let cleaned = clean_slot_text(&raw_val);
                        if selector.trim().is_empty() && cleaned.is_none() {
                            cfg.header_left = None;
                            cfg.header_center = None;
                            cfg.header_right = None;
                            cfg.footer_left = None;
                            cfg.footer_center = None;
                            cfg.footer_right = None;
                            cfg.suppress_footer = true;
                        } else {
                            apply_fancy_selector(&mut cfg, &selector, cleaned, true, true);
                        }
                        i = end_pos;
                        continue;
                    }
                }
                "fancyhead" => {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    let mut selector = String::new();
                    if pos < bytes.len()
                        && bytes[pos] == b'['
                        && let Some((sel, after_sel)) = parse_bracket_group(input, pos)
                    {
                        selector = sel;
                        pos = skip_ws_and_comments(input, after_sel);
                    }
                    if let Some((raw_val, end_pos)) = parse_braced_group(input, pos) {
                        touched = true;
                        let cleaned = clean_slot_text(&raw_val);
                        if selector.trim().is_empty() {
                            cfg.header_center = cleaned;
                        } else {
                            apply_fancy_selector(&mut cfg, &selector, cleaned, true, false);
                        }
                        i = end_pos;
                        continue;
                    }
                }
                "fancyfoot" => {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    let mut selector = String::new();
                    if pos < bytes.len()
                        && bytes[pos] == b'['
                        && let Some((sel, after_sel)) = parse_bracket_group(input, pos)
                    {
                        selector = sel;
                        pos = skip_ws_and_comments(input, after_sel);
                    }
                    if let Some((raw_val, end_pos)) = parse_braced_group(input, pos) {
                        touched = true;
                        let cleaned = clean_slot_text(&raw_val);
                        if selector.trim().is_empty() {
                            cfg.footer_center = cleaned;
                        } else {
                            apply_fancy_selector(&mut cfg, &selector, cleaned, false, true);
                        }
                        i = end_pos;
                        continue;
                    }
                }
                "lhead" | "chead" | "rhead" | "lfoot" | "cfoot" | "rfoot" => {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    // Ignora argumento opcional `[even-page]` se presente
                    if pos < bytes.len()
                        && bytes[pos] == b'['
                        && let Some((_, after_opt)) = parse_bracket_group(input, pos)
                    {
                        pos = skip_ws_and_comments(input, after_opt);
                    }
                    if let Some((raw_val, end_pos)) = parse_braced_group(input, pos) {
                        touched = true;
                        let cleaned = clean_slot_text(&raw_val);
                        match cmd {
                            "lhead" => cfg.header_left = cleaned,
                            "chead" => cfg.header_center = cleaned,
                            "rhead" => cfg.header_right = cleaned,
                            "lfoot" => {
                                cfg.footer_left = cleaned;
                                cfg.suppress_footer = false;
                            }
                            "cfoot" => {
                                cfg.footer_center = cleaned;
                                cfg.suppress_footer = false;
                            }
                            "rfoot" => {
                                cfg.footer_right = cleaned;
                                cfg.suppress_footer = false;
                            }
                            _ => {}
                        }
                        i = end_pos;
                        continue;
                    }
                }
                "renewcommand" => {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    if pos < bytes.len() && bytes[pos] == b'*' {
                        pos = skip_ws_and_comments(input, pos + 1);
                    }
                    if let Some((target_name, after_name)) = parse_command_arg_name(input, pos)
                        && (target_name == "headrulewidth" || target_name == "footrulewidth")
                    {
                        let val_pos = skip_ws_and_comments(input, after_name);
                        if let Some((raw_width, end_pos)) = parse_braced_group(input, val_pos) {
                            touched = true;
                            let enabled = is_nonzero_rule_width(&raw_width);
                            if target_name == "headrulewidth" {
                                cfg.header_rule = enabled;
                            } else {
                                cfg.footer_rule = enabled;
                            }
                            i = end_pos;
                            continue;
                        }
                    }
                }
                _ => {}
            }

            i = cmd_end;
            continue;
        }

        let ch = input[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }

    if touched { Some(cfg) } else { None }
}

/// Reescreve diretivas estruturais que o Pandoc descartaria silenciosamente
/// (`\tableofcontents`, `\listoffigures`, `\listoftables`, `\newpage`, `\clearpage`,
/// `\cleardoublepage`, `\pagebreak`) em marcadores de parágrafo estáveis.
pub fn rewrite_report_directives_for_pandoc(input: &str) -> String {
    let body_start = find_begin_document_end(input).unwrap_or(0);
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 64);
    out.push_str(&input[..body_start]);

    let mut i = body_start;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&input[start..i]);
            continue;
        }
        if b == b'\\' {
            if i + 1 >= bytes.len() {
                out.push('\\');
                i += 1;
                continue;
            }
            if !bytes[i + 1].is_ascii_alphabetic() {
                let ch = input[i + 1..].chars().next().unwrap();
                let next_i = i + 1 + ch.len_utf8();
                out.push_str(&input[i..next_i]);
                i = next_i;
                continue;
            }

            let cmd_start = i + 1;
            let mut cmd_end = cmd_start;
            while cmd_end < bytes.len() && bytes[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd = &input[cmd_start..cmd_end];

            if cmd == "begin"
                && let Some(env_end) = try_skip_verbatim_env(input, i)
            {
                out.push_str(&input[i..env_end]);
                i = env_end;
                continue;
            }
            if (cmd == "verb" || cmd == "lstinline")
                && let Some(end_pos) = try_skip_inline_verbatim(input, cmd_end, cmd)
            {
                out.push_str(&input[i..end_pos]);
                i = end_pos;
                continue;
            }

            let replacement = match cmd {
                "tableofcontents" => Some((MARKER_TOC, cmd_end)),
                "listoffigures" => Some((MARKER_LOF, cmd_end)),
                "listoftables" => Some((MARKER_LOT, cmd_end)),
                "newpage" | "clearpage" | "cleardoublepage" => Some((MARKER_PAGE_BREAK, cmd_end)),
                "pagebreak" => {
                    let probe = skip_ws_and_comments(input, cmd_end);
                    let end = if probe < bytes.len()
                        && bytes[probe] == b'['
                        && let Some((_, after_opt)) = parse_bracket_group(input, probe)
                    {
                        after_opt
                    } else {
                        cmd_end
                    };
                    Some((MARKER_PAGE_BREAK, end))
                }
                _ => None,
            };

            if let Some((marker, end_pos)) = replacement {
                out.push_str("\n\n");
                out.push_str(marker);
                out.push_str("\n\n");
                i = end_pos;
                continue;
            }

            out.push_str(&input[i..cmd_end]);
            i = cmd_end;
            continue;
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn apply_fancy_selector(
    cfg: &mut HeaderFooterConfig,
    selector: &str,
    val: Option<String>,
    allow_header: bool,
    allow_footer: bool,
) {
    for token in selector.split(',') {
        let up = token.trim().to_ascii_uppercase();
        if up.is_empty() {
            continue;
        }
        let target_h = allow_header && (up.contains('H') || !allow_footer);
        let target_f = allow_footer && (up.contains('F') || !allow_header);
        let left = up.contains('L');
        let center = up.contains('C');
        let right = up.contains('R');

        if target_h {
            if left {
                cfg.header_left = val.clone();
            }
            if center {
                cfg.header_center = val.clone();
            }
            if right {
                cfg.header_right = val.clone();
            }
        }
        if target_f {
            if left {
                cfg.footer_left = val.clone();
                if val.is_some() {
                    cfg.suppress_footer = false;
                }
            }
            if center {
                cfg.footer_center = val.clone();
                if val.is_some() {
                    cfg.suppress_footer = false;
                }
            }
            if right {
                cfg.footer_right = val.clone();
                if val.is_some() {
                    cfg.suppress_footer = false;
                }
            }
        }
    }
}

fn clean_slot_text(raw: &str) -> Option<String> {
    let mut s = raw.replace('~', " ");
    // Remove wrappers de estilo preservando conteúdo interno
    for wrapper in [
        "\\nouppercase",
        "\\textbf",
        "\\textit",
        "\\emph",
        "\\textrm",
        "\\textsf",
        "\\texttt",
        "\\textsc",
        "\\MakeUppercase",
    ] {
        s = unwrap_single_arg_command(&s, wrapper);
    }
    for switch in [
        "\\small",
        "\\footnotesize",
        "\\scriptsize",
        "\\normalsize",
        "\\large",
        "\\bfseries",
        "\\itshape",
        "\\slshape",
        "\\scshape",
        "\\rmfamily",
        "\\sffamily",
    ] {
        s = strip_command_token(&s, switch);
    }
    let normalized = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

fn unwrap_single_arg_command(input: &str, cmd_with_slash: &str) -> String {
    let mut current = input.to_string();
    while let Some(pos) = current.find(cmd_with_slash) {
        let after_cmd = pos + cmd_with_slash.len();
        if current
            .as_bytes()
            .get(after_cmd)
            .is_some_and(u8::is_ascii_alphabetic)
        {
            break;
        }
        let brace_pos = skip_ws_and_comments(&current, after_cmd);
        let Some((inner, end_pos)) = parse_braced_group(&current, brace_pos) else {
            break;
        };
        let mut next = String::with_capacity(current.len());
        next.push_str(&current[..pos]);
        next.push_str(&inner);
        next.push_str(&current[end_pos..]);
        current = next;
    }
    current
}

fn strip_command_token(input: &str, cmd_with_slash: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if input[i..].starts_with(cmd_with_slash) {
            let after = i + cmd_with_slash.len();
            if !bytes.get(after).is_some_and(u8::is_ascii_alphabetic) {
                i = after;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_nonzero_rule_width(raw: &str) -> bool {
    let trimmed = raw.trim();
    let num_str: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    num_str.parse::<f64>().is_ok_and(|v| v > 0.0)
}

fn find_begin_document_end(input: &str) -> Option<usize> {
    let needle = "\\begin{document}";
    let mut offset = 0usize;
    for line in input.split_inclusive('\n') {
        let active = strip_line_comment(line);
        if let Some(rel) = active.find(needle) {
            return Some(offset + rel + needle.len());
        }
        offset += line.len();
    }
    None
}

fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'%' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn parse_command_arg_name(input: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if pos >= bytes.len() {
        return None;
    }
    if bytes[pos] == b'{' {
        let (inner, end_pos) = parse_braced_group(input, pos)?;
        let name = inner.trim().strip_prefix('\\')?;
        return Some((name.to_string(), end_pos));
    }
    if bytes[pos] == b'\\' {
        let start = pos + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end > start {
            return Some((input[start..end].to_string(), end));
        }
    }
    None
}

fn parse_braced_group(input: &str, start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if start >= bytes.len() || bytes[start] != b'{' {
        return None;
    }
    let mut i = start + 1;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if i + 1 < bytes.len() {
                    let ch = input[i + 1..].chars().next().unwrap();
                    i += 1 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((input[start + 1..i].to_string(), i + 1));
                }
                i += 1;
            }
            _ => {
                let ch = input[i..].chars().next().unwrap();
                i += ch.len_utf8();
            }
        }
    }
    None
}

fn parse_bracket_group(input: &str, start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if start >= bytes.len() || bytes[start] != b'[' {
        return None;
    }
    let mut i = start + 1;
    let mut brace_depth = 0usize;
    let mut bracket_depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if i + 1 < bytes.len() {
                    let ch = input[i + 1..].chars().next().unwrap();
                    i += 1 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            b'{' => {
                brace_depth += 1;
                i += 1;
            }
            b'}' => {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            b'[' if brace_depth == 0 => {
                bracket_depth += 1;
                i += 1;
            }
            b']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    return Some((input[start + 1..i].to_string(), i + 1));
                }
                i += 1;
            }
            _ => {
                let ch = input[i..].chars().next().unwrap();
                i += ch.len_utf8();
            }
        }
    }
    None
}

fn try_skip_verbatim_env(input: &str, begin_pos: usize) -> Option<usize> {
    let probe = skip_ws_and_comments(input, begin_pos + "\\begin".len());
    let (env_name, body_start) = parse_braced_group(input, probe)?;
    let matched = *VERBATIM_ENVS.iter().find(|&&e| e == env_name.trim())?;
    let end_tag = format!("\\end{{{matched}}}");
    if let Some(rel_end) = input[body_start..].find(&end_tag) {
        Some(body_start + rel_end + end_tag.len())
    } else {
        Some(input.len())
    }
}

fn try_skip_inline_verbatim(input: &str, mut pos: usize, cmd: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    if cmd == "verb" {
        if pos < bytes.len() && bytes[pos] == b'*' {
            pos += 1;
        }
        let delim = input.get(pos..)?.chars().next()?;
        if delim == '\n' {
            return None;
        }
        let start = pos + delim.len_utf8();
        let rel = input[start..].find(delim)?;
        return Some(start + rel + delim.len_utf8());
    }
    pos = skip_ws_and_comments(input, pos);
    if pos < bytes.len()
        && bytes[pos] == b'['
        && let Some((_, after_opt)) = parse_bracket_group(input, pos)
    {
        pos = skip_ws_and_comments(input, after_opt);
    }
    if pos < bytes.len() && bytes[pos] == b'{' {
        let (_, end_pos) = parse_braced_group(input, pos)?;
        return Some(end_pos);
    }
    let delim = input.get(pos..)?.chars().next()?;
    let start = pos + delim.len_utf8();
    let rel = input[start..].find(delim)?;
    Some(start + rel + delim.len_utf8())
}

fn skip_ws_and_comments(input: &str, mut pos: usize) -> usize {
    let bytes = input.as_bytes();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_fancyhdr_slots_rules_and_dynamic_tokens() {
        let src = r#"\documentclass{report}
\usepackage{fancyhdr}
\pagestyle{fancy}
\fancyhf{}
\lhead{\small Relatório Técnico 2026}
\rhead{\nouppercase{\leftmark}}
\fancyfoot[L]{Confidencial}
\fancyfoot[R]{Página \thepage\ de \pageref{LastPage}}
\renewcommand{\headrulewidth}{0.4pt}
\renewcommand{\footrulewidth}{0.2pt}
\begin{document}
\chapter{Introdução}
\end{document}
"#;

        let cfg = extract_header_footer_config(src).expect("fancyhdr deve ser detectado");
        assert_eq!(cfg.header_left.as_deref(), Some("Relatório Técnico 2026"));
        assert_eq!(cfg.header_center, None);
        assert_eq!(cfg.header_right.as_deref(), Some(r"\leftmark"));
        assert_eq!(cfg.footer_left.as_deref(), Some("Confidencial"));
        assert_eq!(
            cfg.footer_right.as_deref(),
            Some(r"Página \thepage\ de \pageref{LastPage}")
        );
        assert!(cfg.header_rule);
        assert!(cfg.footer_rule);
        assert!(!cfg.suppress_footer);
    }

    #[test]
    fn returns_none_when_no_custom_header_or_footer_is_configured() {
        let src = r#"\documentclass{article}
\begin{document}
Texto normal sem fancyhdr.
\end{document}
"#;
        assert_eq!(extract_header_footer_config(src), None);
    }

    #[test]
    fn rewrites_toc_lof_lot_and_page_breaks_ignoring_comments_and_verbatim() {
        let src = r#"\documentclass{report}
\begin{document}
\tableofcontents
\listoffigures
\listoftables
\newpage
% \clearpage comentado não deve virar marcador
\begin{verbatim}
\tableofcontents
\newpage
\end{verbatim}
Texto antes.
\clearpage
Texto depois.
\end{document}
"#;

        let rewritten = rewrite_report_directives_for_pandoc(src);
        assert_eq!(rewritten.matches(MARKER_TOC).count(), 1);
        assert_eq!(rewritten.matches(MARKER_LOF).count(), 1);
        assert_eq!(rewritten.matches(MARKER_LOT).count(), 1);
        assert_eq!(rewritten.matches(MARKER_PAGE_BREAK).count(), 2);
        assert!(rewritten.contains("% \\clearpage comentado"));
        assert!(
            rewritten.contains("\\begin{verbatim}\n\\tableofcontents\n\\newpage\n\\end{verbatim}")
        );
    }
}
