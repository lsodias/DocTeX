//! Parser balanceado de arquivos `.aux` do LaTeX (ground truth de contadores e rótulos).
//!
//! Suporta:
//! - LaTeX padrão: `\newlabel{key}{{number}{page}}`
//! - `hyperref`: `\newlabel{key}{{number}{page}{title}{anchor}{}}`
//! - `cleveref`: `\newlabel{key@cref}{{[type][...][...]number}{...}}`

use std::collections::{BTreeMap, HashMap};
use tex2docx_ir::{LabelEntry, LabelKind, make_bookmark_id};

/// Extrai o mapa determinístico de rótulos a partir do conteúdo bruto de um arquivo `.aux`.
pub fn parse_aux(aux_content: &str) -> BTreeMap<String, LabelEntry> {
    let mut raw_labels: Vec<(String, Vec<String>)> = Vec::new();
    let mut cref_hints: HashMap<String, LabelKind> = HashMap::new();

    let mut pos = 0;
    let needle = "\\newlabel";
    while let Some(rel) = aux_content[pos..].find(needle) {
        let start = pos + rel + needle.len();
        pos = start;

        let Some((key, after_key)) = read_braced_group(aux_content, start) else {
            continue;
        };
        let Some((payload, after_payload)) = read_braced_group(aux_content, after_key) else {
            continue;
        };
        pos = after_payload;

        let fields = split_top_level_braced_groups(&payload);
        if let Some(base_key) = key.strip_suffix("@cref") {
            if let Some(first) = fields.first()
                && let Some(kind) = parse_cref_kind(first)
            {
                cref_hints.insert(base_key.to_string(), kind);
            }
            continue;
        }

        if !key.is_empty() && !fields.is_empty() {
            raw_labels.push((key, fields));
        }
    }

    let mut result = BTreeMap::new();
    for (key, fields) in raw_labels {
        let resolved_number = clean_aux_value(&fields[0]);
        let resolved_page = fields
            .get(1)
            .and_then(|s| clean_aux_value(s).parse::<u32>().ok())
            .filter(|&p| p >= 1);
        let title = fields
            .get(2)
            .map(|s| clean_aux_value(s))
            .filter(|s| !s.is_empty());
        let anchor = fields.get(3).map(|s| s.trim()).filter(|s| !s.is_empty());

        let kind = infer_label_kind(&key, anchor, cref_hints.get(&key).copied());
        let entry = LabelEntry {
            bookmark_id: make_bookmark_id(&key),
            kind,
            counter_name: kind.default_word_seq_name().map(str::to_string),
            resolved_number,
            resolved_page,
            title,
        };
        result.insert(key, entry);
    }

    result
}

/// Extrai o mapa `\bibcite{key}{label}` do arquivo `.aux` (ground truth das citações).
///
/// Suporta tanto o formato padrão `\bibcite{knuth1984}{1}` quanto o formato `natbib`
/// `\bibcite{knuth1984}{{1}{1984}{{Knuth}}{{}}}`.
pub fn parse_bibcites(aux_content: &str) -> BTreeMap<String, String> {
    let mut citations = BTreeMap::new();
    let needle = "\\bibcite";
    let mut pos = 0;

    while let Some(rel) = aux_content[pos..].find(needle) {
        let start = pos + rel + needle.len();
        pos = start;

        let Some((key, after_key)) = read_braced_group(aux_content, start) else {
            continue;
        };
        let Some((val, after_val)) = read_braced_group(aux_content, after_key) else {
            continue;
        };
        pos = after_val;

        let trimmed_key = key.trim();
        if trimmed_key.is_empty() {
            continue;
        }

        // Em `natbib`, o valor contém 4 grupos aninhados: `{num}{year}{author}{...}`
        let sub_groups = split_top_level_braced_groups(&val);
        let rendered = if sub_groups.len() >= 3 {
            let num = clean_aux_value(&sub_groups[0]);
            let year = clean_aux_value(&sub_groups[1]);
            let author = clean_aux_value(&sub_groups[2]);
            if !num.is_empty() {
                num
            } else if !author.is_empty() && !year.is_empty() {
                format!("{author}, {year}")
            } else {
                clean_aux_value(&val)
            }
        } else {
            clean_aux_value(&val)
        };

        if !rendered.is_empty() {
            citations.insert(trimmed_key.to_string(), rendered);
        }
    }

    citations
}

/// Lê o próximo grupo `{...}` respeitando aninhamento de chaves e escapes `\{` / `\}`.
pub(crate) fn read_braced_group(input: &str, mut start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    if start >= bytes.len() || bytes[start] != b'{' {
        return None;
    }

    let mut depth: usize = 0;
    let mut i = start;
    let content_start = start + 1;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            // Pula caractere escapado (ex.: \{, \}, \\)
            i += 2;
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some((input[content_start..i].to_string(), i + 1));
            }
        }
        i += 1;
    }

    None
}

fn split_top_level_braced_groups(payload: &str) -> Vec<String> {
    let mut groups = Vec::new();
    let mut pos = 0;
    while pos < payload.len() {
        if let Some((group, next_pos)) = read_braced_group(payload, pos) {
            groups.push(group);
            pos = next_pos;
        } else {
            break;
        }
    }
    groups
}

fn parse_cref_kind(first_field: &str) -> Option<LabelKind> {
    let trimmed = first_field.trim();
    let rest = trimmed.strip_prefix('[')?;
    let end = rest.find(']')?;
    kind_from_name(&rest[..end])
}

fn infer_label_kind(
    key: &str,
    hyperref_anchor: Option<&str>,
    cref_hint: Option<LabelKind>,
) -> LabelKind {
    // 1. Âncora do hyperref (fonte mais precisa quando disponível, ex.: "equation.2.1", "table.1")
    if let Some(anchor) = hyperref_anchor {
        let prefix = anchor.split('.').next().unwrap_or(anchor);
        if let Some(kind) = kind_from_name(prefix) {
            return kind;
        }
    }

    // 2. Dica do cleveref (`key@cref`)
    if let Some(kind) = cref_hint {
        return kind;
    }

    // 3. Convenção de prefixo da chave (`eq:`, `sec:`, `fig:`, `tab:`, `thm:`, ...)
    let lower = key.to_ascii_lowercase();
    let key_prefix = lower
        .split([':', '-', '_'])
        .next()
        .unwrap_or(lower.as_str());
    match key_prefix {
        "eq" | "eqn" | "equation" => LabelKind::Equation,
        "sec" | "subsec" | "subsubsec" | "section" | "chap" | "ch" | "app" | "appendix" => {
            LabelKind::Section
        }
        "fig" | "figure" | "subfig" => LabelKind::Figure,
        "tab" | "tbl" | "table" => LabelKind::Table,
        "thm" | "theorem" | "lem" | "lemma" | "prop" | "proposition" | "cor" | "corollary"
        | "def" | "defn" | "definition" | "rem" | "remark" => LabelKind::Theorem,
        "lst" | "listing" | "alg" | "algorithm" => LabelKind::Listing,
        "fn" | "footnote" => LabelKind::Footnote,
        _ => LabelKind::Other,
    }
}

fn kind_from_name(name: &str) -> Option<LabelKind> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "equation" | "ams" | "align" | "gather" | "multline" | "subequations" => {
            Some(LabelKind::Equation)
        }
        "section" | "subsection" | "subsubsection" | "chapter" | "part" | "paragraph"
        | "appendix" => Some(LabelKind::Section),
        "figure" | "subfigure" => Some(LabelKind::Figure),
        "table" | "subtable" | "longtable" => Some(LabelKind::Table),
        "theorem" | "lemma" | "proposition" | "corollary" | "definition" | "remark" | "example"
        | "axiom" => Some(LabelKind::Theorem),
        "lstlisting" | "listing" | "algorithm" => Some(LabelKind::Listing),
        "footnote" | "hfootnote" => Some(LabelKind::Footnote),
        _ => None,
    }
}

fn clean_aux_value(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // Remove \relax / \protect comuns no .aux
    s = s.replace("\\relax", "").replace("\\protect", "");
    // Desembrulha chaves externas redundantes (ex.: "{{1}}" -> "1")
    loop {
        let t = s.trim();
        if t.starts_with('{')
            && t.ends_with('}')
            && let Some((inner, end)) = read_braced_group(t, 0)
            && end == t.len()
        {
            s = inner;
            continue;
        }
        break;
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
