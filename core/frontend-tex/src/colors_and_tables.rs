//! Resolução de cores `xcolor` (`\definecolor`, `\colorlet`, misturas `A!p!B`) e
//! normalização de `colortbl` (`\rowcolor`, `\cellcolor`) e `longtable` para o frontend Pandoc.

use std::collections::BTreeMap;

pub const MARKER_LONG_TABLE: &str = "TEX2DOCXMARKERLONGTABLE";
pub const MARKER_FULL_WIDTH_TABLE: &str = "TEX2DOCXMARKERFULLWIDTHTABLE";
pub const PREFIX_ROW_COLOR: &str = "TEX2DOCXROWCOLOR_";
pub const PREFIX_CELL_COLOR: &str = "TEX2DOCXCELLCOLOR_";

const VERBATIM_ENVS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "lstlisting",
    "minted",
    "Verbatim",
    "BVerbatim",
    "LVerbatim",
];

/// Paleta de cores definida no documento (`\definecolor` e `\colorlet`) + cores padrão `xcolor`.
#[derive(Debug, Clone, Default)]
pub struct ColorPalette {
    custom: BTreeMap<String, (u8, u8, u8)>,
}

impl ColorPalette {
    /// Extrai definições `\definecolor` e `\colorlet` de um documento LaTeX.
    pub fn from_tex(input: &str) -> Self {
        let mut palette = Self::default();
        let bytes = input.as_bytes();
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

                if cmd == "definecolor" || cmd == "providecolor" {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    if let Some((name, after_name)) = parse_braced_group(input, pos) {
                        pos = skip_ws_and_comments(input, after_name);
                        if let Some((model, after_model)) = parse_braced_group(input, pos) {
                            pos = skip_ws_and_comments(input, after_model);
                            if let Some((spec, end_pos)) = parse_braced_group(input, pos) {
                                let key = name.trim().to_string();
                                if let Some(rgb) = parse_color_model(model.trim(), spec.trim())
                                    && (cmd == "definecolor" || !palette.custom.contains_key(&key))
                                {
                                    palette.custom.insert(key, rgb);
                                }
                                i = end_pos;
                                continue;
                            }
                        }
                    }
                } else if cmd == "colorlet" {
                    let mut pos = skip_ws_and_comments(input, cmd_end);
                    if let Some((alias, after_alias)) = parse_braced_group(input, pos) {
                        pos = skip_ws_and_comments(input, after_alias);
                        if let Some((expr, end_pos)) = parse_braced_group(input, pos) {
                            if let Some(rgb) = palette.resolve_rgb(expr.trim()) {
                                palette.custom.insert(alias.trim().to_string(), rgb);
                            }
                            i = end_pos;
                            continue;
                        }
                    }
                }

                i = cmd_end;
                continue;
            }

            let ch = input[i..].chars().next().unwrap();
            i += ch.len_utf8();
        }

        palette
    }

    /// Resolve uma expressão `xcolor` (ex.: `corpblue`, `red!70!black`, `gray!15`, `#1F4E79`)
    /// para 6 dígitos hexadecimais RGB maiúsculos sem `#` (ex.: `"1F4E79"`).
    pub fn resolve_hex(&self, expr: &str) -> Option<String> {
        let (r, g, b) = self.resolve_rgb(expr)?;
        Some(format!("{r:02X}{g:02X}{b:02X}"))
    }

    /// Resolve uma expressão `xcolor` para tupla `(r, g, b)`.
    pub fn resolve_rgb(&self, expr: &str) -> Option<(u8, u8, u8)> {
        let trimmed = expr.trim();
        if trimmed.is_empty() {
            return None;
        }

        // Hex direto (`#1F4E79` ou `1F4E79`)
        if let Some(hex) = parse_hex_rgb(trimmed) {
            return Some(hex);
        }

        // Misturas `xcolor`: `A!p` (= `A!p!white`) ou `A!p!B` (ou encadeadas `A!p!B!q!C`)
        if trimmed.contains('!') {
            let parts: Vec<&str> = trimmed.split('!').collect();
            let mut acc = self.lookup_base_rgb(parts[0].trim())?;
            let mut idx = 1usize;
            while idx < parts.len() {
                let pct: f64 = parts[idx].trim().parse().ok()?;
                let p = pct.clamp(0.0, 100.0) / 100.0;
                let other = if idx + 1 < parts.len() && !parts[idx + 1].trim().is_empty() {
                    self.lookup_base_rgb(parts[idx + 1].trim())?
                } else {
                    (255, 255, 255)
                };
                acc = mix_rgb(acc, other, p);
                idx += 2;
            }
            return Some(acc);
        }

        self.lookup_base_rgb(trimmed)
    }

    fn lookup_base_rgb(&self, name: &str) -> Option<(u8, u8, u8)> {
        if let Some(&rgb) = self.custom.get(name) {
            return Some(rgb);
        }
        let lower = name.to_ascii_lowercase();
        if let Some((_, &rgb)) = self
            .custom
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
        {
            return Some(rgb);
        }
        if let Some(hex) = parse_hex_rgb(name) {
            return Some(hex);
        }
        lookup_builtin_xcolor(&lower)
    }
}

/// Reescreve `longtable` (removendo cabeçalhos/rodapés duplicados entre `\endfirsthead`..`\endhead`
/// e injetando marcador `MARKER_LONG_TABLE`), `\rowcolor`, `\cellcolor` e `\textcolor[model]{spec}`
/// antes de enviar o código LaTeX ao Pandoc.
pub fn rewrite_tables_and_colors_for_pandoc(input: &str, palette: &ColorPalette) -> String {
    let body_start = find_begin_document_end(input).unwrap_or(0);
    let mut body = normalize_longtable_environments(&input[body_start..]);
    body = mark_full_width_tables(&body);
    body = rewrite_color_commands_in_body(&body, palette);

    let mut out = String::with_capacity(body_start + body.len() + 32);
    out.push_str(&input[..body_start]);
    out.push_str(&body);
    out
}

/// Injeta `MARKER_FULL_WIDTH_TABLE` antes de ambientes `table` (ou `tabularx`/`tabular*` soltos)
/// que utilizam `tabularx` ou `tabular*`, preservando a largura total (`\textwidth`) no DOCX
/// enquanto tabelas `tabular`/`longtable` comuns continuam com auto-fit centralizado fiel ao LaTeX.
fn mark_full_width_tables(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    let mut rest = body;

    loop {
        let next_table = find_command_outside_comments(rest, "\\begin{table}");
        let next_tabularx = find_command_outside_comments(rest, "\\begin{tabularx}");
        let next_tabular_star = find_command_outside_comments(rest, "\\begin{tabular*}");

        let next_direct = match (next_tabularx, next_tabular_star) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };

        let Some(pos) = (match (next_table, next_direct) {
            (Some(t), Some(d)) => Some(t.min(d)),
            (a, b) => a.or(b),
        }) else {
            out.push_str(rest);
            return out;
        };

        out.push_str(&rest[..pos]);
        let after = &rest[pos..];

        if next_table == Some(pos) {
            if let Some(rel_end) = after.find("\\end{table}") {
                let end_idx = rel_end + "\\end{table}".len();
                let block = &after[..end_idx];
                let has_full_width = find_command_outside_comments(block, "\\begin{tabularx}")
                    .is_some()
                    || find_command_outside_comments(block, "\\begin{tabular*}").is_some();
                if has_full_width {
                    out.push_str("\n\n");
                    out.push_str(MARKER_FULL_WIDTH_TABLE);
                    out.push_str("\n\n");
                }
                out.push_str(block);
                rest = &after[end_idx..];
                continue;
            }
            out.push_str(after);
            return out;
        }

        // `tabularx` ou `tabular*` fora de `\begin{table}`
        let end_cmd = if after.starts_with("\\begin{tabularx}") {
            "\\end{tabularx}"
        } else {
            "\\end{tabular*}"
        };
        out.push_str("\n\n");
        out.push_str(MARKER_FULL_WIDTH_TABLE);
        out.push_str("\n\n");
        if let Some(rel_end) = after.find(end_cmd) {
            let end_idx = rel_end + end_cmd.len();
            out.push_str(&after[..end_idx]);
            rest = &after[end_idx..];
        } else {
            out.push_str(after);
            return out;
        }
    }
}

fn normalize_longtable_environments(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    let mut rest = body;

    while let Some(rel_start) = find_command_outside_comments(rest, "\\begin{longtable}") {
        out.push_str(&rest[..rel_start]);
        let after_start = &rest[rel_start..];
        let Some(rel_end) = after_start.find("\\end{longtable}") else {
            out.push_str(after_start);
            return out;
        };
        let env_end = rel_end + "\\end{longtable}".len();
        let env_block = &after_start[..env_end];

        out.push_str("\n\n");
        out.push_str(MARKER_LONG_TABLE);
        out.push_str("\n\n");
        out.push_str(&deduplicate_longtable_sections(env_block));

        rest = &after_start[env_end..];
    }

    out.push_str(rest);
    out
}

/// Remove blocos repetitivos de continuação (`\endfirsthead`..`\endhead`, `\endfoot`, `\endlastfoot`)
/// dentro de `longtable` para que o Pandoc não duplique linhas de cabeçalho no corpo da tabela.
fn deduplicate_longtable_sections(env_block: &str) -> String {
    let mut current = env_block.to_string();

    // Se houver `\endfirsthead` seguido de `\endhead`, remove tudo entre os dois (o cabeçalho já está acima de `\endfirsthead`)
    if let Some(first_pos) = current.find("\\endfirsthead")
        && let Some(rel_head) = current[first_pos + "\\endfirsthead".len()..].find("\\endhead")
    {
        let head_end = first_pos + "\\endfirsthead".len() + rel_head + "\\endhead".len();
        let mut next = String::with_capacity(current.len());
        next.push_str(&current[..first_pos]);
        next.push_str("\\endhead");
        next.push_str(&current[head_end..]);
        current = next;
    }

    // Remove blocos de rodapé repetitivo `\endhead ... \endfoot` ou `\endfoot ... \endlastfoot`?
    // Nota: em `longtable`, `\endfoot` encerra o bloco que começou após `\endhead` (antes do corpo real!).
    // Mantemos apenas a remoção segura caso haja ambos `\endfoot` e `\endlastfoot` (evita duplicar rodapé).
    if let Some(foot_pos) = current.find("\\endfoot")
        && let Some(rel_last) = current[foot_pos + "\\endfoot".len()..].find("\\endlastfoot")
    {
        let last_end = foot_pos + "\\endfoot".len() + rel_last + "\\endlastfoot".len();
        let mut next = String::with_capacity(current.len());
        next.push_str(&current[..foot_pos]);
        next.push_str(&current[last_end..]);
        current = next;
    }

    current
}

fn rewrite_color_commands_in_body(input: &str, palette: &ColorPalette) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 64);
    let mut i = 0usize;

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

            if cmd == "rowcolor" || cmd == "cellcolor" {
                if let Some((hex, end_pos)) = parse_color_arg(input, cmd_end, palette) {
                    let prefix = if cmd == "rowcolor" {
                        PREFIX_ROW_COLOR
                    } else {
                        PREFIX_CELL_COLOR
                    };
                    out.push_str(prefix);
                    out.push_str(&hex);
                    out.push(' ');
                    i = end_pos;
                    continue;
                }
            } else if cmd == "textcolor" {
                // Converte `\textcolor[HTML]{1F4E79}{texto}` -> `\textcolor{1F4E79}{texto}` para Pandoc preservar Span
                let probe = skip_ws_and_comments(input, cmd_end);
                if probe < bytes.len()
                    && bytes[probe] == b'['
                    && let Some((hex, end_pos)) = parse_color_arg(input, cmd_end, palette)
                {
                    out.push_str("\\textcolor{");
                    out.push_str(&hex);
                    out.push('}');
                    i = end_pos;
                    continue;
                }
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

fn parse_color_arg(input: &str, pos: usize, palette: &ColorPalette) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    let mut cursor = skip_ws_and_comments(input, pos);
    let mut model: Option<String> = None;

    if cursor < bytes.len()
        && bytes[cursor] == b'['
        && let Some((m, after_m)) = parse_bracket_group(input, cursor)
    {
        model = Some(m);
        cursor = skip_ws_and_comments(input, after_m);
    }

    let (spec, end_pos) = parse_braced_group(input, cursor)?;
    let hex = if let Some(ref m) = model {
        let (r, g, b) = parse_color_model(m.trim(), spec.trim())?;
        format!("{r:02X}{g:02X}{b:02X}")
    } else {
        palette.resolve_hex(spec.trim())?
    };

    Some((hex, end_pos))
}

fn parse_color_model(model: &str, spec: &str) -> Option<(u8, u8, u8)> {
    match model {
        "HTML" | "html" => parse_hex_rgb(spec),
        "RGB" => {
            let nums: Vec<u8> = spec
                .split(',')
                .map(|s| s.trim().parse::<u16>().ok().map(|v| v.min(255) as u8))
                .collect::<Option<Vec<_>>>()?;
            (nums.len() == 3).then(|| (nums[0], nums[1], nums[2]))
        }
        "rgb" => {
            let nums: Vec<u8> = spec
                .split(',')
                .map(|s| {
                    s.trim()
                        .parse::<f64>()
                        .ok()
                        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                })
                .collect::<Option<Vec<_>>>()?;
            (nums.len() == 3).then(|| (nums[0], nums[1], nums[2]))
        }
        "gray" | "Gray" => {
            let v = spec.trim().parse::<f64>().ok()?;
            let c = if model == "Gray" && v > 1.0 {
                ((v / 15.0).clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            };
            Some((c, c, c))
        }
        _ => None,
    }
}

fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), p: f64) -> (u8, u8, u8) {
    let blend = |x: u8, y: u8| -> u8 {
        (f64::from(x) * p + f64::from(y) * (1.0 - p))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
}

fn lookup_builtin_xcolor(name_lower: &str) -> Option<(u8, u8, u8)> {
    Some(match name_lower {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "cyan" => (0, 174, 239),
        "magenta" => (236, 0, 140),
        "yellow" => (255, 242, 0),
        "gray" | "grey" => (128, 128, 128),
        "darkgray" | "darkgrey" => (64, 64, 64),
        "lightgray" | "lightgrey" => (191, 191, 191),
        "orange" => (255, 128, 0),
        "purple" => (191, 0, 64),
        "violet" => (128, 0, 128),
        "brown" => (191, 128, 64),
        "teal" => (0, 128, 128),
        "olive" => (128, 128, 0),
        "lime" => (191, 255, 0),
        "pink" => (255, 191, 191),
        "navy" | "navyblue" => (0, 51, 102),
        "royalblue" => (0, 113, 188),
        "midnightblue" => (0, 51, 102),
        "forestgreen" => (34, 139, 34),
        "brickred" => (182, 50, 28),
        "maroon" => (128, 0, 0),
        "slategray" | "slategrey" => (112, 128, 144),
        "steelblue" => (70, 130, 180),
        "crimson" => (220, 20, 60),
        "indigo" => (75, 0, 130),
        "gold" => (212, 175, 55),
        "darkblue" => (0, 0, 139),
        "darkgreen" => (0, 100, 0),
        "darkred" => (139, 0, 0),
        _ => return None,
    })
}

fn find_command_outside_comments(input: &str, needle: &str) -> Option<usize> {
    let mut offset = 0usize;
    for line in input.split_inclusive('\n') {
        let active = strip_line_comment(line);
        if let Some(rel) = active.find(needle) {
            return Some(offset + rel);
        }
        offset += line.len();
    }
    None
}

fn find_begin_document_end(input: &str) -> Option<usize> {
    let needle = "\\begin{document}";
    find_command_outside_comments(input, needle).map(|pos| pos + needle.len())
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
    fn resolves_definecolor_colorlet_and_xcolor_mixtures() {
        let tex = r#"\documentclass{report}
\usepackage{xcolor}
\definecolor{corpblue}{HTML}{1F4E79}
\definecolor{accent}{RGB}{200, 100, 50}
\definecolor{softgray}{gray}{0.9}
\colorlet{headerbg}{corpblue!20}
\begin{document}
Ok.
\end{document}
"#;

        let palette = ColorPalette::from_tex(tex);
        assert_eq!(palette.resolve_hex("corpblue").as_deref(), Some("1F4E79"));
        assert_eq!(palette.resolve_hex("accent").as_deref(), Some("C86432"));
        assert_eq!(palette.resolve_hex("softgray").as_deref(), Some("E6E6E6"));
        assert_eq!(palette.resolve_hex("headerbg").as_deref(), Some("D2DCE4"));
        assert_eq!(
            palette.resolve_hex("red!50!black").as_deref(),
            Some("800000")
        );
        assert_eq!(palette.resolve_hex("#00AAFF").as_deref(), Some("00AAFF"));
    }

    #[test]
    fn rewrites_longtable_deduplicating_firsthead_and_marks_row_and_cell_colors() {
        let tex = r#"\documentclass{report}
\definecolor{corpblue}{HTML}{1F4E79}
\begin{document}
\begin{longtable}{lr}
\caption{KPIs}\label{tab:kpis} \\
\toprule
\rowcolor{corpblue!20}
Indicador & Valor \\
\midrule
\endfirsthead
\toprule
Indicador & Valor \\
\midrule
\endhead
Receita & \cellcolor{yellow!30} 100 \\
\bottomrule
\end{longtable}
\end{document}
"#;

        let palette = ColorPalette::from_tex(tex);
        let rewritten = rewrite_tables_and_colors_for_pandoc(tex, &palette);

        assert_eq!(rewritten.matches(MARKER_LONG_TABLE).count(), 1);
        assert_eq!(
            rewritten.matches("Indicador & Valor").count(),
            1,
            "cabeçalho repetido entre \\endfirsthead e \\endhead deve ser deduplicado"
        );
        assert!(rewritten.contains("TEX2DOCXROWCOLOR_D2DCE4 "));
        assert!(rewritten.contains("TEX2DOCXCELLCOLOR_FFFBB3 "));
    }
}
