//! Extração de ambientes gráficos programáticos (`tikzpicture`, `tikzcd`, `pgfpicture`),
//! configurações `pgfplots` (incluindo blocos multilinha `\pgfplotsset`/`\tikzset`),
//! `\graphicspath` e inclusões vetoriais externas `\includegraphics{*.pdf|*.eps}`.

/// Bloco gráfico extraído do corpo do documento `.tex`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedGraphic {
    pub id: String,
    pub environment: String,
    pub raw_block: String,
    /// `true` quando o bloco utiliza ambientes `pgfplots` (`axis`, `semilogxaxis`, `groupplot`, etc.).
    pub uses_pgfplots: bool,
}

/// Referência `\includegraphics[opts]{path}` encontrada no corpo do documento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeGraphicsRef {
    /// Intervalo exato de bytes do comando `\includegraphics[...]{...}` no corpo do documento.
    pub byte_start: usize,
    pub byte_end: usize,
    /// Argumento opcional bruto (incluindo `[...]`), se presente.
    pub options: Option<String>,
    /// Caminho bruto dentro das chaves `{...}`.
    pub raw_path: String,
}

/// Resultado da extração de gráficos de um código-fonte LaTeX.
#[derive(Debug, Clone)]
pub struct ExtractionResult {
    /// Opção de tamanho de fonte herdada de `\documentclass[12pt,...]` (ex.: `"12pt"`).
    pub doc_font_size_opt: Option<String>,
    /// Preâmbulo gráfico herdado (`\usetikzlibrary`, `\usepgfplotslibrary`, `\pgfplotsset`, `\definecolor`, etc.).
    pub graphic_preamble: String,
    /// Diretórios declarados em `\graphicspath{{figs/}{assets/}}`.
    pub graphics_paths: Vec<String>,
    /// Blocos gráficos encontrados na ordem em que aparecem no documento.
    pub graphics: Vec<ExtractedGraphic>,
    /// Código LaTeX com cada bloco substituído por `%%TEX2DOCX_GRAPHIC_<id>%%`.
    pub templated_tex: String,
}

const GRAPHIC_ENVS: &[&str] = &["tikzpicture", "tikzcd", "pgfpicture"];

const PGFPLOTS_INNER_ENVS: &[&str] = &[
    "\\begin{axis}",
    "\\begin{axis}[",
    "\\begin{semilogxaxis}",
    "\\begin{semilogxaxis}[",
    "\\begin{semilogyaxis}",
    "\\begin{semilogyaxis}[",
    "\\begin{loglogaxis}",
    "\\begin{loglogaxis}[",
    "\\begin{polaraxis}",
    "\\begin{polaraxis}[",
    "\\begin{groupplot}",
    "\\begin{groupplot}[",
    "\\addplot",
];

/// Marcador temporário inserido no `.tex` antes de conhecer os caminhos finais dos assets.
pub fn graphic_placeholder(id: &str) -> String {
    format!("%%TEX2DOCX_GRAPHIC_{id}%%")
}

/// Extrai todos os blocos `tikzpicture`, `tikzcd` e `pgfpicture` do corpo do documento
/// e coleta bibliotecas/pacotes gráficos (inclusive blocos multilinha `\pgfplotsset`/`\tikzset`)
/// e diretórios de `\graphicspath` do preâmbulo.
pub fn extract_programmatic_graphics(tex_content: &str) -> ExtractionResult {
    let (preamble, body_start_idx) = match tex_content.find("\\begin{document}") {
        Some(idx) => (&tex_content[..idx], idx),
        None => ("", 0),
    };

    let doc_font_size_opt = extract_doc_font_size_opt(preamble);
    let graphic_preamble = collect_graphic_preamble(preamble);
    let graphics_paths = extract_graphics_paths(preamble);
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

        let raw_block = body[env_start..env_end].to_string();
        let uses_pgfplots = PGFPLOTS_INNER_ENVS
            .iter()
            .any(|pat| raw_block.contains(pat));

        graphics.push(ExtractedGraphic {
            id: id.clone(),
            environment: env_name.to_string(),
            raw_block,
            uses_pgfplots,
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
        graphics_paths,
        graphics,
        templated_tex,
    }
}

/// Extrai diretórios declarados em `\graphicspath{{dir1/}{dir2/}}` no preâmbulo.
pub fn extract_graphics_paths(tex_or_preamble: &str) -> Vec<String> {
    let preamble = match tex_or_preamble.find("\\begin{document}") {
        Some(idx) => &tex_or_preamble[..idx],
        None => tex_or_preamble,
    };
    let mut paths = Vec::new();
    let mut cursor = 0usize;
    let needle = "\\graphicspath";

    while let Some(rel) = preamble[cursor..].find(needle) {
        let cmd_pos = cursor + rel;
        let after_cmd = cmd_pos + needle.len();
        if is_inside_line_comment(preamble, cmd_pos) || is_command_continuation(preamble, after_cmd)
        {
            cursor = after_cmd;
            continue;
        }
        let ws = skip_ws(preamble, after_cmd);
        if let Some((outer_inner, outer_end)) = parse_braced_group(preamble, ws) {
            let mut inner_cursor = 0usize;
            while inner_cursor < outer_inner.len() {
                let s = skip_ws(outer_inner, inner_cursor);
                if s >= outer_inner.len() {
                    break;
                }
                if let Some((dir, next_pos)) = parse_braced_group(outer_inner, s) {
                    let trimmed = dir.trim();
                    if !trimmed.is_empty() {
                        paths.push(trimmed.to_string());
                    }
                    inner_cursor = next_pos;
                } else {
                    inner_cursor = s + 1;
                }
            }
            cursor = outer_end;
        } else {
            cursor = after_cmd;
        }
    }

    paths
}

/// Localiza todas as invocações `\includegraphics[opts]{path}` no corpo do documento
/// (ignorando comentários `%` e ambientes `verbatim`/`lstlisting`/`minted`).
pub fn extract_includegraphics_refs(tex_content: &str) -> Vec<IncludeGraphicsRef> {
    let body_offset = tex_content.find("\\begin{document}").unwrap_or(0);
    let body = &tex_content[body_offset..];

    let mut refs = Vec::new();
    let mut cursor = 0usize;
    let needle = "\\includegraphics";

    while cursor < body.len() {
        // Pula blocos verbatim/lstlisting/minted se aparecerem antes da próxima ocorrência
        let next_inc = body[cursor..].find(needle).map(|r| cursor + r);
        let next_verb = find_next_verbatim_begin(&body[cursor..]).map(|(r, env)| (cursor + r, env));

        if let Some((v_pos, v_env)) = next_verb
            && next_inc.is_none_or(|i_pos| v_pos < i_pos)
        {
            let end_tag = format!("\\end{{{v_env}}}");
            if let Some(rel_end) = body[v_pos..].find(&end_tag) {
                cursor = v_pos + rel_end + end_tag.len();
                continue;
            }
            break;
        }

        let Some(cmd_pos) = next_inc else {
            break;
        };
        let after_cmd = cmd_pos + needle.len();
        if is_inside_line_comment(body, cmd_pos) || is_command_continuation(body, after_cmd) {
            cursor = after_cmd;
            continue;
        }

        let mut pos = skip_ws(body, after_cmd);
        let mut options = None;
        if pos < body.len()
            && body.as_bytes()[pos] == b'['
            && let Some((opt_full, opt_end)) = parse_bracket_group(body, pos)
        {
            options = Some(opt_full.to_string());
            pos = skip_ws(body, opt_end);
        }

        if let Some((raw_path, end_pos)) = parse_braced_group(body, pos) {
            let trimmed = raw_path.trim();
            if !trimmed.is_empty() {
                refs.push(IncludeGraphicsRef {
                    byte_start: body_offset + cmd_pos,
                    byte_end: body_offset + end_pos,
                    options,
                    raw_path: trimmed.to_string(),
                });
            }
            cursor = end_pos;
        } else {
            cursor = after_cmd;
        }
    }

    refs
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

fn is_command_continuation(s: &str, pos: usize) -> bool {
    s.as_bytes().get(pos).is_some_and(u8::is_ascii_alphabetic)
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

/// Analisa um grupo `{...}` balanceado (respeitando escapes `\{`, `\}` e comentários `%`).
/// Retorna `(conteudo_interno, indice_apos_chave_fechamento)`.
fn parse_braced_group(s: &str, start: usize) -> Option<(&str, usize)> {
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
        if bytes[i] == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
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

/// Analisa um grupo opcional `[...]` balanceado (incluindo `{...}` aninhados dentro das opções).
/// Retorna `(texto_completo_com_colchetes, indice_apos_colchete_fechamento)`.
fn parse_bracket_group(s: &str, start: usize) -> Option<(&str, usize)> {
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
        if bytes[i] == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        match bytes[i] {
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'[' if brace_depth == 0 => bracket_depth += 1,
            b']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    return Some((&s[start..=i], i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Especificação de um comando do preâmbulo que deve ser preservado inteiro (inclusive multilinha)
/// no microdocumento `standalone` de gráficos.
struct PreambleCommandSpec {
    name: &'static str,
    allow_optional_arg: bool,
    required_braced_args: usize,
    filter_package: bool,
}

const PREAMBLE_CMD_SPECS: &[PreambleCommandSpec] = &[
    PreambleCommandSpec {
        name: "\\usepackage",
        allow_optional_arg: true,
        required_braced_args: 1,
        filter_package: true,
    },
    PreambleCommandSpec {
        name: "\\usetikzlibrary",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\usepgfplotslibrary",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\pgfplotsset",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\tikzset",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\definecolor",
        allow_optional_arg: true,
        required_braced_args: 3,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\colorlet",
        allow_optional_arg: true,
        required_braced_args: 2,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\pgfplotscreateplotcyclelist",
        allow_optional_arg: false,
        required_braced_args: 2,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\pgfdeclarelayer",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
    PreambleCommandSpec {
        name: "\\pgfsetlayers",
        allow_optional_arg: false,
        required_braced_args: 1,
        filter_package: false,
    },
];

fn is_allowed_graphic_package(pkg_arg: &str) -> bool {
    pkg_arg.split(',').map(str::trim).any(|pkg| {
        matches!(
            pkg,
            "amsmath"
                | "amssymb"
                | "mathtools"
                | "pgfplots"
                | "pgfplotstable"
                | "tikz"
                | "tikz-cd"
                | "xcolor"
                | "siunitx"
        )
    })
}

/// Coleta diretivas seguras do preâmbulo relevantes para renderização TikZ/PGFPlots/tikz-cd,
/// suportando blocos balanceados multilinha (ex.: `\pgfplotsset{\n compat=1.18, ...\n}`).
fn collect_graphic_preamble(preamble: &str) -> String {
    let mut kept: Vec<(usize, String)> = Vec::new();
    let bytes = preamble.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }

        let mut matched = false;
        for spec in PREAMBLE_CMD_SPECS {
            if preamble[i..].starts_with(spec.name)
                && !is_command_continuation(preamble, i + spec.name.len())
            {
                let mut pos = skip_ws(preamble, i + spec.name.len());
                if spec.allow_optional_arg
                    && pos < bytes.len()
                    && bytes[pos] == b'['
                    && let Some((_, opt_end)) = parse_bracket_group(preamble, pos)
                {
                    pos = skip_ws(preamble, opt_end);
                }

                let mut last_braced = "";
                let mut ok = true;
                let mut cmd_end = pos;
                for _ in 0..spec.required_braced_args {
                    pos = skip_ws(preamble, pos);
                    if let Some((inner, end_pos)) = parse_braced_group(preamble, pos) {
                        last_braced = inner;
                        pos = end_pos;
                        cmd_end = end_pos;
                    } else {
                        ok = false;
                        break;
                    }
                }

                if ok {
                    if !spec.filter_package || is_allowed_graphic_package(last_braced) {
                        kept.push((i, preamble[i..cmd_end].trim().to_string()));
                    }
                    i = cmd_end;
                    matched = true;
                    break;
                }
            }
        }

        if !matched {
            i += 1;
        }
    }

    kept.sort_by_key(|(pos, _)| *pos);
    kept.into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("\n")
}
