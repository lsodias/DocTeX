//! Extração de ambientes gráficos programáticos (`tikzpicture`, `tikzcd`, `pgfpicture`)
//! e diretivas gráficas do preâmbulo LaTeX.

/// Bloco gráfico extraído do corpo do documento `.tex`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedGraphic {
    pub id: String,
    pub environment: String,
    pub raw_block: String,
}

/// Resultado da extração de gráficos de um código-fonte LaTeX.
#[derive(Debug, Clone)]
pub struct ExtractionResult {
    /// Opção de tamanho de fonte herdada de `\documentclass[12pt,...]` (ex.: `"12pt"`).
    pub doc_font_size_opt: Option<String>,
    /// Preâmbulo gráfico herdado (`\usetikzlibrary`, `\usepackage{pgfplots}`, `\definecolor`, etc.).
    pub graphic_preamble: String,
    /// Blocos gráficos encontrados na ordem em que aparecem no documento.
    pub graphics: Vec<ExtractedGraphic>,
    /// Código LaTeX com cada bloco substituído por `%%TEX2DOCX_GRAPHIC_<id>%%`.
    pub templated_tex: String,
}

const GRAPHIC_ENVS: &[&str] = &["tikzpicture", "tikzcd", "pgfpicture"];

/// Marcador temporário inserido no `.tex` antes de conhecer os caminhos finais dos assets.
pub fn graphic_placeholder(id: &str) -> String {
    format!("%%TEX2DOCX_GRAPHIC_{id}%%")
}

/// Extrai todos os blocos `tikzpicture`, `tikzcd` e `pgfpicture` do corpo do documento
/// e coleta bibliotecas/pacotes gráficos relevantes do preâmbulo.
pub fn extract_programmatic_graphics(tex_content: &str) -> ExtractionResult {
    let (preamble, body_start_idx) = match tex_content.find("\\begin{document}") {
        Some(idx) => (&tex_content[..idx], idx),
        None => ("", 0),
    };

    let doc_font_size_opt = extract_doc_font_size_opt(preamble);
    let graphic_preamble = collect_graphic_preamble(preamble);
    let body = &tex_content[body_start_idx..];

    let mut graphics = Vec::new();
    let mut new_body = String::with_capacity(body.len());
    let mut cursor = 0usize;
    let mut next_id = 1usize;

    while cursor < body.len() {
        let Some((rel_pos, env_name)) = find_next_graphic_begin(&body[cursor..]) else {
            new_body.push_str(&body[cursor..]);
            break;
        };

        let env_start = cursor + rel_pos;
        new_body.push_str(&body[cursor..env_start]);

        let Some(env_end) = find_matching_env_end(body, env_start, env_name) else {
            // Ambiente não fechado: mantém original sem corromper o restante
            new_body.push_str(&body[env_start..]);
            break;
        };

        let id = format!("gfx_{next_id:03}");
        next_id += 1;

        graphics.push(ExtractedGraphic {
            id: id.clone(),
            environment: env_name.to_string(),
            raw_block: body[env_start..env_end].to_string(),
        });

        new_body.push_str(&graphic_placeholder(&id));
        cursor = env_end;
    }

    let mut templated_tex = String::with_capacity(tex_content.len());
    templated_tex.push_str(preamble);
    templated_tex.push_str(&new_body);

    ExtractionResult {
        doc_font_size_opt,
        graphic_preamble,
        graphics,
        templated_tex,
    }
}

fn extract_doc_font_size_opt(preamble: &str) -> Option<String> {
    let idx = preamble.find("\\documentclass")?;
    let rest = &preamble[idx + "\\documentclass".len()..];
    let trimmed = rest.trim_start();
    if !trimmed.starts_with('[') {
        return None;
    }
    let end = trimmed.find(']')?;
    let opts = &trimmed[1..end];
    for opt in opts.split(',').map(str::trim) {
        if matches!(opt, "10pt" | "11pt" | "12pt") {
            return Some(opt.to_string());
        }
    }
    None
}

fn find_next_graphic_begin(slice: &str) -> Option<(usize, &'static str)> {
    let mut best: Option<(usize, &'static str)> = None;
    for &env in GRAPHIC_ENVS {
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

fn find_matching_env_end(text: &str, start: usize, env: &str) -> Option<usize> {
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
                    return Some(pos);
                }
            }
            _ => return None,
        }
    }
    None
}

fn is_inside_line_comment(slice: &str, pos: usize) -> bool {
    let line_start = slice[..pos].rfind('\n').map_or(0, |i| i + 1);
    let prefix = &slice[line_start..pos];
    let bytes = prefix.as_bytes();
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

/// Coleta linhas seguras do preâmbulo relevantes para renderização TikZ/PGFPlots/tikz-cd.
fn collect_graphic_preamble(preamble: &str) -> String {
    let mut kept = Vec::new();
    let allowed_prefixes = [
        "\\usetikzlibrary",
        "\\usepgfplotslibrary",
        "\\pgfplotsset",
        "\\tikzset",
        "\\definecolor",
        "\\colorlet",
        "\\usepackage{amsmath",
        "\\usepackage{amssymb",
        "\\usepackage{pgfplots",
        "\\usepackage{tikz-cd",
        "\\usepackage{xcolor",
        "\\usepackage[",
    ];

    for line in preamble.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('%') {
            continue;
        }
        if trimmed.starts_with("\\usepackage[") {
            // Mantém apenas pacotes com opções relevantes a matemática/cores/gráficos
            if trimmed.contains("xcolor")
                || trimmed.contains("pgfplots")
                || trimmed.contains("tikz")
                || trimmed.contains("amsmath")
            {
                kept.push(trimmed.to_string());
            }
            continue;
        }
        if allowed_prefixes.iter().any(|p| trimmed.starts_with(p)) {
            kept.push(trimmed.to_string());
        }
    }

    kept.join("\n")
}
