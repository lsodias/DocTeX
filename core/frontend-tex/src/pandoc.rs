//! Adapter de Pandoc JSON AST (`pandoc -f latex -t json`) para a IR Canônica (`tex2docx-ir`).

use crate::colors_and_tables::{
    ColorPalette, MARKER_FULL_WIDTH_TABLE, MARKER_LONG_TABLE, PREFIX_CELL_COLOR, PREFIX_ROW_COLOR,
};
use crate::report_directives::{MARKER_LOF, MARKER_LOT, MARKER_PAGE_BREAK, MARKER_TOC};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tex2docx_graphics::{CompiledGraphic, inspect_raster_dimensions_pt};
use tex2docx_ir::{
    Author, Block, Diagnostic, DiagnosticSeverity, Document, FigureAssets, GeneratedListKind,
    Inline, LabelEntry, Metadata, RefKind, TableCell, TableRow, TextAlign, TextMark,
};

/// Localiza o binário `pandoc` no PATH ou em caminhos padrão (macOS/Windows/Linux).
pub fn find_pandoc(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        return p.is_file().then(|| p.to_path_buf());
    }

    let exe = if cfg!(windows) {
        "pandoc.exe"
    } else {
        "pandoc"
    };

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let mut standard_dirs = Vec::new();
    if cfg!(target_os = "macos") {
        standard_dirs.push(PathBuf::from("/opt/homebrew/bin"));
        standard_dirs.push(PathBuf::from("/usr/local/bin"));
    } else if cfg!(windows) {
        if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            standard_dirs.push(local.join("Pandoc"));
        }
        standard_dirs.push(PathBuf::from(r"C:\Program Files\Pandoc"));
    } else {
        standard_dirs.push(PathBuf::from("/usr/bin"));
        standard_dirs.push(PathBuf::from("/usr/local/bin"));
    }

    standard_dirs
        .into_iter()
        .map(|d| d.join(exe))
        .find(|p| p.is_file())
}

/// Executa `pandoc -f latex -t json` sobre o conteúdo LaTeX pré-processado e retorna o JSON AST.
pub fn run_pandoc_ast(
    pandoc_bin: &Path,
    tex_content: &str,
    working_dir: &Path,
) -> Result<Value, String> {
    let mut child = Command::new(pandoc_bin)
        .current_dir(working_dir)
        .args(["-f", "latex", "-t", "json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("falha ao iniciar pandoc: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(tex_content.as_bytes())
            .map_err(|e| format!("falha ao enviar LaTeX ao stdin do pandoc: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("falha ao aguardar pandoc: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "pandoc falhou (status {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("saída JSON inválida do pandoc: {e}"))
}

/// Converte o Pandoc JSON AST para um `Document` IR enriquecido com o mapa de rótulos `.aux`,
/// citações `\bibcite` e gráficos vetorizados (`SVG + PNG`).
pub fn pandoc_ast_to_ir(
    ast: &Value,
    labels: &BTreeMap<String, LabelEntry>,
    citations: &BTreeMap<String, String>,
    compiled_graphics: &BTreeMap<String, CompiledGraphic>,
    working_dir: &Path,
    document_class: Option<String>,
    uses_booktabs: bool,
) -> Document {
    let default_palette = ColorPalette::default();
    pandoc_ast_to_ir_with_colors(
        ast,
        labels,
        citations,
        compiled_graphics,
        working_dir,
        document_class,
        uses_booktabs,
        &default_palette,
    )
}

/// Variante de [`pandoc_ast_to_ir`] com paleta de cores `xcolor` extraída do documento.
#[allow(clippy::too_many_arguments)]
pub fn pandoc_ast_to_ir_with_colors(
    ast: &Value,
    labels: &BTreeMap<String, LabelEntry>,
    citations: &BTreeMap<String, String>,
    compiled_graphics: &BTreeMap<String, CompiledGraphic>,
    working_dir: &Path,
    document_class: Option<String>,
    uses_booktabs: bool,
    colors: &ColorPalette,
) -> Document {
    let mut ctx = ConvertContext {
        labels,
        citations,
        compiled_graphics,
        working_dir,
        uses_booktabs,
        colors,
        current_color: None,
        next_table_is_long: false,
        next_table_is_full_width: false,
        diagnostics: Vec::new(),
    };

    let mut doc = Document::new();
    doc.labels = labels.clone();

    if let Some(meta_obj) = ast.get("meta").and_then(Value::as_object) {
        doc.metadata = convert_metadata(meta_obj, document_class, &mut ctx);
    } else {
        doc.metadata.document_class = document_class;
    }

    if let Some(blocks_arr) = ast.get("blocks").and_then(Value::as_array) {
        doc.blocks = convert_blocks(blocks_arr, &mut ctx);
    }

    doc.diagnostics = ctx.diagnostics;
    doc
}

struct ConvertContext<'a> {
    labels: &'a BTreeMap<String, LabelEntry>,
    citations: &'a BTreeMap<String, String>,
    compiled_graphics: &'a BTreeMap<String, CompiledGraphic>,
    working_dir: &'a Path,
    uses_booktabs: bool,
    colors: &'a ColorPalette,
    current_color: Option<String>,
    next_table_is_long: bool,
    next_table_is_full_width: bool,
    diagnostics: Vec<Diagnostic>,
}

fn convert_metadata(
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

fn convert_blocks(blocks: &[Value], ctx: &mut ConvertContext<'_>) -> Vec<Block> {
    let mut out = Vec::new();
    for b in blocks {
        convert_single_block(b, &mut out, ctx);
    }
    out
}

fn convert_single_block(block: &Value, out: &mut Vec<Block>, ctx: &mut ConvertContext<'_>) {
    let Some(tag) = block.get("t").and_then(Value::as_str) else {
        return;
    };
    let c = block.get("c");

    match tag {
        "Header" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            if arr.len() < 3 {
                return;
            }
            let level = arr[0].as_u64().unwrap_or(1).clamp(1, 6) as u8;
            let (id, classes, _kvs) = parse_attr(&arr[1]);
            let numbered = !classes.iter().any(|cl| cl == "unnumbered");
            let content = arr[2]
                .as_array()
                .map(|inlines| convert_inlines(inlines, &[], ctx))
                .unwrap_or_default();
            out.push(Block::Heading {
                level,
                numbered,
                label: (!id.is_empty()).then_some(id),
                content,
                span: None,
            });
        }
        "Para" | "Plain" => {
            let Some(inlines_arr) = c.and_then(Value::as_array) else {
                return;
            };
            if is_single_str_marker(inlines_arr, MARKER_LONG_TABLE) {
                ctx.next_table_is_long = true;
                return;
            }
            if is_single_str_marker(inlines_arr, MARKER_FULL_WIDTH_TABLE) {
                ctx.next_table_is_full_width = true;
                return;
            }
            if let Some(directive_block) = try_parse_report_directive_marker(inlines_arr) {
                out.push(directive_block);
                return;
            }
            // Se o parágrafo contém apenas uma imagem standalone (ex.: tikzpicture fora de figure), promove para Figure
            if let Some(fig) = try_promote_standalone_image_para(inlines_arr, ctx) {
                out.push(fig);
            } else {
                emit_para_with_display_math_split(inlines_arr, None, out, ctx);
            }
        }
        "BulletList" => {
            let Some(items_arr) = c.and_then(Value::as_array) else {
                return;
            };
            let items = items_arr
                .iter()
                .map(|item| {
                    item.as_array()
                        .map(|bs| convert_blocks(bs, ctx))
                        .unwrap_or_default()
                })
                .collect();
            out.push(Block::List {
                ordered: false,
                items,
                span: None,
            });
        }
        "OrderedList" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            let items = arr
                .get(1)
                .and_then(Value::as_array)
                .map(|items_arr| {
                    items_arr
                        .iter()
                        .map(|item| {
                            item.as_array()
                                .map(|bs| convert_blocks(bs, ctx))
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(Block::List {
                ordered: true,
                items,
                span: None,
            });
        }
        "Table" => {
            if let Some(table_block) = convert_table(c, ctx) {
                out.push(table_block);
            }
        }
        "CodeBlock" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            if arr.len() < 2 {
                return;
            }
            let (id, classes, _) = parse_attr(&arr[0]);
            let code = arr[1].as_str().unwrap_or_default().to_string();
            let language = classes.into_iter().next();
            out.push(Block::CodeBlock {
                language,
                code,
                caption: None,
                label: (!id.is_empty()).then_some(id),
                span: None,
            });
        }
        "BlockQuote" => {
            if let Some(inner) = c.and_then(Value::as_array) {
                for mut b in convert_blocks(inner, ctx) {
                    if let Block::Paragraph { ref mut style, .. } = b
                        && style.is_none()
                    {
                        *style = Some("Quote".to_string());
                    }
                    out.push(b);
                }
            }
        }
        "Div" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            if arr.len() < 2 {
                return;
            }
            let (id, classes, _) = parse_attr(&arr[0]);
            let inner_blocks = arr[1]
                .as_array()
                .map(|bs| convert_blocks(bs, ctx))
                .unwrap_or_default();

            if let Some(default_kind) = detect_theorem_class(&classes) {
                let (kind, title, cleaned_body) =
                    extract_theorem_header_and_clean_body(default_kind, inner_blocks);
                out.push(Block::Theorem {
                    kind,
                    title,
                    numbered: default_kind != "Proof",
                    label: (!id.is_empty()).then_some(id),
                    body: cleaned_body,
                    span: None,
                });
            } else {
                out.extend(inner_blocks);
            }
        }
        "Figure" => {
            if let Some(fig) = convert_figure(c, ctx) {
                out.push(fig);
            }
        }
        "RawBlock" => {
            let raw_text = c
                .and_then(Value::as_array)
                .and_then(|arr| arr.get(1))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            if !raw_text.is_empty() {
                ctx.diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "FE002".to_string(),
                    message: format!(
                        "Bloco LaTeX bruto não mapeado pelo frontend: '{}'",
                        truncate_preview(raw_text, 80)
                    ),
                    suggestion: Some(
                        "Verifique se o ambiente requer suporte dedicado ou externalização gráfica."
                            .to_string(),
                    ),
                    span: None,
                });
            }
        }
        "HorizontalRule" | "Null" => {}
        other => {
            ctx.diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "FE004".to_string(),
                message: format!("Nó de bloco Pandoc não mapeado: '{other}'"),
                suggestion: None,
                span: None,
            });
        }
    }
}

fn is_single_str_marker(inlines_arr: &[Value], expected: &str) -> bool {
    if inlines_arr.len() != 1 {
        return false;
    }
    let node = &inlines_arr[0];
    node.get("t").and_then(Value::as_str) == Some("Str")
        && node.get("c").and_then(Value::as_str) == Some(expected)
}

fn try_parse_report_directive_marker(inlines_arr: &[Value]) -> Option<Block> {
    if inlines_arr.len() != 1 {
        return None;
    }
    let node = &inlines_arr[0];
    if node.get("t").and_then(Value::as_str) != Some("Str") {
        return None;
    }
    let text = node.get("c").and_then(Value::as_str)?;
    match text {
        MARKER_TOC => Some(Block::GeneratedList {
            kind: GeneratedListKind::TableOfContents,
            title: None,
            span: None,
        }),
        MARKER_LOF => Some(Block::GeneratedList {
            kind: GeneratedListKind::ListOfFigures,
            title: None,
            span: None,
        }),
        MARKER_LOT => Some(Block::GeneratedList {
            kind: GeneratedListKind::ListOfTables,
            title: None,
            span: None,
        }),
        MARKER_PAGE_BREAK => Some(Block::PageBreak { span: None }),
        _ => None,
    }
}

/// Divide um parágrafo em torno de eventuais `Math(DisplayMath, ...)` para promover
/// equações em destaque diretamente a `Block::MathBlock`.
fn emit_para_with_display_math_split(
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

fn convert_table(c: Option<&Value>, ctx: &mut ConvertContext<'_>) -> Option<Block> {
    let arr = c?.as_array()?;
    if arr.len() < 6 {
        return None;
    }

    let (id, _, _) = parse_attr(&arr[0]);

    // Caption: [short_caption, [Block]]
    let caption = arr[1]
        .as_array()
        .and_then(|cap| cap.get(1))
        .and_then(Value::as_array)
        .map(|bs| {
            convert_blocks(bs, ctx)
                .into_iter()
                .flat_map(|b| match b {
                    Block::Paragraph { content, .. } => content,
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    // ColSpecs: [[Alignment, ColWidth], ...]
    let col_aligns: Vec<TextAlign> = arr[2]
        .as_array()
        .map(|specs| {
            specs
                .iter()
                .map(|spec| {
                    spec.as_array()
                        .and_then(|pair| pair.first())
                        .and_then(parse_alignment)
                        .unwrap_or(TextAlign::Left)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut rows = Vec::new();

    // THead: [attr, [Row]]
    if let Some(head_rows) = arr[3]
        .as_array()
        .and_then(|h| h.get(1))
        .and_then(Value::as_array)
    {
        for r in head_rows {
            if let Some(row) = convert_table_row(r, true, &col_aligns, ctx) {
                rows.push(row);
            }
        }
    }

    // TBodies: [[attr, row_head_cols, head_rows, body_rows], ...]
    if let Some(bodies) = arr[4].as_array() {
        for body in bodies {
            if let Some(b_arr) = body.as_array() {
                if let Some(sub_head) = b_arr.get(2).and_then(Value::as_array) {
                    for r in sub_head {
                        if let Some(row) = convert_table_row(r, true, &col_aligns, ctx) {
                            rows.push(row);
                        }
                    }
                }
                if let Some(body_rows) = b_arr.get(3).and_then(Value::as_array) {
                    for r in body_rows {
                        if let Some(row) = convert_table_row(r, false, &col_aligns, ctx) {
                            rows.push(row);
                        }
                    }
                }
            }
        }
    }

    // TFoot: [attr, [Row]]
    if let Some(foot_rows) = arr[5]
        .as_array()
        .and_then(|f| f.get(1))
        .and_then(Value::as_array)
    {
        for r in foot_rows {
            if let Some(row) = convert_table_row(r, false, &col_aligns, ctx) {
                rows.push(row);
            }
        }
    }

    let long_table = std::mem::take(&mut ctx.next_table_is_long);
    let full_width = std::mem::take(&mut ctx.next_table_is_full_width);

    Some(Block::Table {
        label: (!id.is_empty()).then_some(id),
        caption,
        booktabs: ctx.uses_booktabs,
        long_table,
        full_width,
        rows,
        span: None,
    })
}

fn convert_table_row(
    row: &Value,
    is_header: bool,
    col_aligns: &[TextAlign],
    ctx: &mut ConvertContext<'_>,
) -> Option<TableRow> {
    let cells_arr = row.as_array()?.get(1)?.as_array()?;
    let mut cells = Vec::with_capacity(cells_arr.len());
    let mut col_cursor = 0usize;
    let mut row_shading_hex: Option<String> = None;

    for cell in cells_arr {
        // Pandoc Cell: [Attr, Alignment, RowSpan, ColSpan, [Block]]
        let Some(c_arr) = cell.as_array() else {
            continue;
        };
        if c_arr.len() < 5 {
            continue;
        }
        let align = parse_alignment(&c_arr[1])
            .or_else(|| col_aligns.get(col_cursor).copied())
            .unwrap_or(TextAlign::Left);
        let rowspan = c_arr[2].as_u64().unwrap_or(1).max(1) as u32;
        let colspan = c_arr[3].as_u64().unwrap_or(1).max(1) as u32;
        let mut blocks = c_arr[4]
            .as_array()
            .map(|bs| convert_blocks(bs, ctx))
            .unwrap_or_default();

        let (found_row_shd, found_cell_shd) = extract_table_color_markers(&mut blocks);
        if row_shading_hex.is_none() && found_row_shd.is_some() {
            row_shading_hex = found_row_shd;
        }

        col_cursor += colspan as usize;
        cells.push(TableCell {
            colspan,
            rowspan,
            align,
            shading_hex: found_cell_shd,
            blocks,
        });
    }

    Some(TableRow {
        is_header,
        shading_hex: row_shading_hex,
        cells,
    })
}

fn extract_table_color_markers(blocks: &mut [Block]) -> (Option<String>, Option<String>) {
    let mut row_hex: Option<String> = None;
    let mut cell_hex: Option<String> = None;

    for block in blocks.iter_mut() {
        if let Block::Paragraph { content, .. } = block {
            for inl in content.iter_mut() {
                if let Inline::Text { text, .. } = inl {
                    loop {
                        let trimmed = text.trim_start();
                        if let Some(rest) = trimmed.strip_prefix(PREFIX_ROW_COLOR)
                            && rest.len() >= 6
                            && rest.as_bytes()[..6].iter().all(u8::is_ascii_hexdigit)
                        {
                            row_hex = Some(rest[..6].to_ascii_uppercase());
                            *text = rest[6..].trim_start().to_string();
                            continue;
                        }
                        if let Some(rest) = trimmed.strip_prefix(PREFIX_CELL_COLOR)
                            && rest.len() >= 6
                            && rest.as_bytes()[..6].iter().all(u8::is_ascii_hexdigit)
                        {
                            cell_hex = Some(rest[..6].to_ascii_uppercase());
                            *text = rest[6..].trim_start().to_string();
                            continue;
                        }
                        break;
                    }
                }
            }
            content.retain(|inl| !matches!(inl, Inline::Text { text, .. } if text.is_empty()));
        }
    }

    (row_hex, cell_hex)
}

fn parse_alignment(val: &Value) -> Option<TextAlign> {
    match val.get("t").and_then(Value::as_str)? {
        "AlignLeft" => Some(TextAlign::Left),
        "AlignCenter" => Some(TextAlign::Center),
        "AlignRight" => Some(TextAlign::Right),
        _ => None, // AlignDefault -> herda de colspecs
    }
}

fn convert_figure(c: Option<&Value>, ctx: &mut ConvertContext<'_>) -> Option<Block> {
    // Pandoc Figure: [Attr, Caption, [Block]]
    let arr = c?.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let (id, _, _) = parse_attr(&arr[0]);
    let caption = arr[1]
        .as_array()
        .and_then(|cap| cap.get(1))
        .and_then(Value::as_array)
        .map(|bs| {
            convert_blocks(bs, ctx)
                .into_iter()
                .flat_map(|b| match b {
                    Block::Paragraph { content, .. } => content,
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    let img_src = find_first_image_src(&arr[2])?;
    let assets = resolve_figure_assets(&img_src, ctx);

    Some(Block::Figure {
        label: (!id.is_empty()).then_some(id),
        caption,
        width_fraction: None,
        assets,
        span: None,
    })
}

fn try_promote_standalone_image_para(
    inlines_arr: &[Value],
    ctx: &ConvertContext<'_>,
) -> Option<Block> {
    let non_space: Vec<&Value> = inlines_arr
        .iter()
        .filter(|n| {
            !matches!(
                n.get("t").and_then(Value::as_str),
                Some("Space" | "SoftBreak")
            )
        })
        .collect();
    if non_space.len() != 1 || non_space[0].get("t").and_then(Value::as_str) != Some("Image") {
        return None;
    }
    let img_src = find_first_image_src(non_space[0])?;
    let assets = resolve_figure_assets(&img_src, ctx);
    Some(Block::Figure {
        label: None,
        caption: None,
        width_fraction: None,
        assets,
        span: None,
    })
}

fn resolve_figure_assets(img_src: &str, ctx: &ConvertContext<'_>) -> FigureAssets {
    let normalized = img_src.replace('\\', "/");
    if let Some(compiled) = ctx.compiled_graphics.get(&normalized) {
        return FigureAssets {
            svg_path: Some(compiled.svg_path.to_string_lossy().to_string()),
            fallback_png_path: compiled.fallback_png_path.to_string_lossy().to_string(),
            width_pt: Some(compiled.width_pt),
            height_pt: Some(compiled.height_pt),
        };
    }

    // Resolve caminho relativo ao diretório do projeto .tex
    let candidate = Path::new(img_src);
    let resolved = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        ctx.working_dir.join(candidate)
    };
    let (width_pt, height_pt) = fs::read(&resolved)
        .ok()
        .and_then(|bytes| inspect_raster_dimensions_pt(&bytes))
        .map_or((None, None), |(w, h)| (Some(w), Some(h)));

    let resolved_str = resolved.to_string_lossy().to_string();
    if normalized.ends_with(".svg") {
        FigureAssets {
            svg_path: Some(resolved_str.clone()),
            fallback_png_path: resolved_str,
            width_pt,
            height_pt,
        }
    } else {
        FigureAssets {
            svg_path: None,
            fallback_png_path: resolved_str,
            width_pt,
            height_pt,
        }
    }
}

fn find_first_image_src(val: &Value) -> Option<String> {
    match val {
        Value::Object(map) => {
            if map.get("t").and_then(Value::as_str) == Some("Image")
                && let Some(src) = map
                    .get("c")
                    .and_then(Value::as_array)
                    .and_then(|a| a.get(2))
                    .and_then(Value::as_array)
                    .and_then(|t| t.first())
                    .and_then(Value::as_str)
                && !src.is_empty()
            {
                return Some(src.to_string());
            }
            for v in map.values() {
                if let Some(found) = find_first_image_src(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_first_image_src),
        _ => None,
    }
}

fn convert_inlines(
    inlines: &[Value],
    active_marks: &[TextMark],
    ctx: &mut ConvertContext<'_>,
) -> Vec<Inline> {
    let mut out = Vec::new();
    for item in inlines {
        convert_single_inline(item, active_marks, &mut out, ctx);
    }
    merge_adjacent_text(out)
}

fn convert_single_inline(
    node: &Value,
    marks: &[TextMark],
    out: &mut Vec<Inline>,
    ctx: &mut ConvertContext<'_>,
) {
    let Some(tag) = node.get("t").and_then(Value::as_str) else {
        return;
    };
    let c = node.get("c");

    match tag {
        "Str" => {
            if let Some(s) = c.and_then(Value::as_str) {
                out.push(Inline::Text {
                    text: s.to_string(),
                    marks: marks.to_vec(),
                    color: ctx.current_color.clone(),
                });
            }
        }
        "Space" | "SoftBreak" => {
            out.push(Inline::Text {
                text: " ".to_string(),
                marks: marks.to_vec(),
                color: ctx.current_color.clone(),
            });
        }
        "LineBreak" => {
            out.push(Inline::Text {
                text: "\n".to_string(),
                marks: marks.to_vec(),
                color: ctx.current_color.clone(),
            });
        }
        "Strong" => push_marked(c, marks, TextMark::Bold, out, ctx),
        "Emph" => push_marked(c, marks, TextMark::Italic, out, ctx),
        "Underline" => push_marked(c, marks, TextMark::Underline, out, ctx),
        "Superscript" => push_marked(c, marks, TextMark::Superscript, out, ctx),
        "Subscript" => push_marked(c, marks, TextMark::Subscript, out, ctx),
        "SmallCaps" => push_marked(c, marks, TextMark::Smallcaps, out, ctx),
        "Code" => {
            if let Some(text) = c
                .and_then(Value::as_array)
                .and_then(|arr| arr.get(1))
                .and_then(Value::as_str)
            {
                let mut m = marks.to_vec();
                if !m.contains(&TextMark::Code) {
                    m.push(TextMark::Code);
                }
                out.push(Inline::Text {
                    text: text.to_string(),
                    marks: m,
                    color: ctx.current_color.clone(),
                });
            }
        }
        "Quoted" => {
            if let Some(arr) = c.and_then(Value::as_array)
                && arr.len() >= 2
            {
                let is_single = arr[0].get("t").and_then(Value::as_str) == Some("SingleQuote");
                let (open, close) = if is_single {
                    ("‘", "’")
                } else {
                    ("“", "”")
                };
                out.push(Inline::Text {
                    text: open.to_string(),
                    marks: marks.to_vec(),
                    color: ctx.current_color.clone(),
                });
                if let Some(inner) = arr[1].as_array() {
                    for item in inner {
                        convert_single_inline(item, marks, out, ctx);
                    }
                }
                out.push(Inline::Text {
                    text: close.to_string(),
                    marks: marks.to_vec(),
                    color: ctx.current_color.clone(),
                });
            }
        }
        "Math" => {
            if let Some(arr) = c.and_then(Value::as_array)
                && arr.len() >= 2
                && let Some(latex) = arr[1].as_str()
            {
                out.push(Inline::MathInline {
                    latex: latex.trim().to_string(),
                    mathml: None,
                });
            }
        }
        "Link" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            if arr.len() < 3 {
                return;
            }
            let (_id, _classes, kvs) = parse_attr(&arr[0]);

            // Detecta referências cruzadas preservadas pelo Pandoc (\ref, \eqref, \autoref, \cref, \pageref)
            let ref_type = kvs
                .iter()
                .find(|(k, _)| k == "reference-type")
                .map(|(_, v)| v.as_str());
            let ref_target = kvs
                .iter()
                .find(|(k, _)| k == "reference")
                .map(|(_, v)| v.as_str());

            if let (Some(rtype), Some(target)) = (ref_type, ref_target) {
                let ref_kind = match rtype {
                    "eqref" => RefKind::Eqref,
                    "autoref" => RefKind::Autoref,
                    "cref" | "Cref" => RefKind::Cref,
                    "pageref" => RefKind::Pageref,
                    _ => RefKind::Ref,
                };

                let fallback_text = if let Some(entry) = ctx.labels.get(target) {
                    Some(match ref_kind {
                        RefKind::Eqref => format!("({})", entry.resolved_number),
                        _ => entry.resolved_number.clone(),
                    })
                } else {
                    ctx.diagnostics.push(Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: "FE001".to_string(),
                        message: format!(
                            "Referência cruzada '{target}' ({rtype}) não encontrada no arquivo .aux."
                        ),
                        suggestion: Some(
                            "Verifique se \\label existe e se o documento compilou sem erros no LuaLaTeX."
                                .to_string(),
                        ),
                        span: None,
                    });
                    Some(format!("??({target})"))
                };

                out.push(Inline::CrossRef {
                    target_label: target.to_string(),
                    ref_kind,
                    fallback_text,
                });
                return;
            }

            let content = arr[1]
                .as_array()
                .map(|inls| convert_inlines(inls, marks, ctx))
                .unwrap_or_default();
            let url = arr[2]
                .as_array()
                .and_then(|t| t.first())
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            out.push(Inline::Link { url, content });
        }
        "Cite" => {
            let Some(arr) = c.and_then(Value::as_array) else {
                return;
            };
            if arr.len() < 2 {
                return;
            }
            let keys: Vec<String> = arr[0]
                .as_array()
                .map(|cites| {
                    cites
                        .iter()
                        .filter_map(|ci| ci.get("citationId").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();

            let rendered = if !ctx.citations.is_empty() && !keys.is_empty() {
                let mut resolved_parts = Vec::with_capacity(keys.len());
                for k in &keys {
                    if let Some(lbl) = ctx.citations.get(k) {
                        resolved_parts.push(lbl.clone());
                    } else {
                        ctx.diagnostics.push(Diagnostic {
                            severity: DiagnosticSeverity::Warning,
                            code: "FE005".to_string(),
                            message: format!(
                                "Chave de citação '{k}' não resolvida no arquivo .aux/.bbl."
                            ),
                            suggestion: Some(
                                "Verifique se a entrada existe no arquivo .bib e se BibTeX/Biber executou."
                                    .to_string(),
                            ),
                            span: None,
                        });
                        resolved_parts.push(format!("?{k}"));
                    }
                }
                Some(format!("[{}]", resolved_parts.join(", ")))
            } else {
                Some(format!("[{}]", keys.join(", ")))
            };

            out.push(Inline::Citation {
                keys,
                rendered_text: rendered,
            });
        }
        "Note" => {
            if let Some(bs) = c.and_then(Value::as_array) {
                out.push(Inline::Footnote {
                    blocks: convert_blocks(bs, ctx),
                });
            }
        }
        "Span" => {
            if let Some(arr) = c.and_then(Value::as_array)
                && arr.len() >= 2
                && let Some(inner) = arr[1].as_array()
            {
                let (_, _, kvs) = parse_attr(&arr[0]);
                let span_color = kvs
                    .iter()
                    .find(|(k, _)| k == "style")
                    .and_then(|(_, style)| extract_css_color_expr(style))
                    .and_then(|expr| ctx.colors.resolve_hex(expr));

                let prev_color = span_color.map(|hex| ctx.current_color.replace(hex));

                for item in inner {
                    convert_single_inline(item, marks, out, ctx);
                }

                if let Some(prev) = prev_color {
                    ctx.current_color = prev;
                }
            }
        }
        "RawInline" => {
            let raw_text = c
                .and_then(Value::as_array)
                .and_then(|arr| arr.get(1))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            if !raw_text.is_empty() {
                ctx.diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "FE003".to_string(),
                    message: format!(
                        "Comando LaTeX inline não mapeado pelo frontend: '{}'",
                        truncate_preview(raw_text, 60)
                    ),
                    suggestion: None,
                    span: None,
                });
            }
        }
        _ => {}
    }
}

fn push_marked(
    c: Option<&Value>,
    marks: &[TextMark],
    new_mark: TextMark,
    out: &mut Vec<Inline>,
    ctx: &mut ConvertContext<'_>,
) {
    let Some(inner) = c.and_then(Value::as_array) else {
        return;
    };
    let mut next_marks = marks.to_vec();
    if !next_marks.contains(&new_mark) {
        next_marks.push(new_mark);
    }
    for item in inner {
        convert_single_inline(item, &next_marks, out, ctx);
    }
}

fn extract_css_color_expr(style: &str) -> Option<&str> {
    for decl in style.split(';') {
        if let Some((prop, val)) = decl.split_once(':')
            && prop.trim().eq_ignore_ascii_case("color")
        {
            let v = val.trim();
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn merge_adjacent_text(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut merged: Vec<Inline> = Vec::with_capacity(inlines.len());
    for inl in inlines {
        if let Inline::Text { text, marks, color } = inl {
            if let Some(Inline::Text {
                text: prev_text,
                marks: prev_marks,
                color: prev_color,
            }) = merged.last_mut()
                && *prev_marks == marks
                && *prev_color == color
            {
                prev_text.push_str(&text);
                continue;
            }
            merged.push(Inline::Text { text, marks, color });
        } else {
            merged.push(inl);
        }
    }
    merged
}

fn parse_attr(attr: &Value) -> (String, Vec<String>, Vec<(String, String)>) {
    let Some(arr) = attr.as_array() else {
        return (String::new(), Vec::new(), Vec::new());
    };
    let id = arr
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let classes = arr
        .get(1)
        .and_then(Value::as_array)
        .map(|cs| {
            cs.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let kvs = arr
        .get(2)
        .and_then(Value::as_array)
        .map(|pairs| {
            pairs
                .iter()
                .filter_map(|p| {
                    let pa = p.as_array()?;
                    Some((
                        pa.first()?.as_str()?.to_string(),
                        pa.get(1)?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    (id, classes, kvs)
}

fn detect_theorem_class(classes: &[String]) -> Option<&'static str> {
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
fn extract_theorem_header_and_clean_body(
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

fn inlines_to_plain_text(inlines: &[Inline]) -> String {
    let mut s = String::new();
    for inl in inlines {
        match inl {
            Inline::Text { text, .. } => s.push_str(text),
            Inline::MathInline { latex, .. } => s.push_str(latex),
            Inline::CrossRef {
                fallback_text,
                target_label,
                ..
            } => {
                s.push_str(fallback_text.as_deref().unwrap_or(target_label));
            }
            Inline::Citation {
                rendered_text,
                keys,
            } => {
                if let Some(rt) = rendered_text {
                    s.push_str(rt);
                } else {
                    s.push_str(&keys.join(", "));
                }
            }
            Inline::Link { content, .. } => s.push_str(&inlines_to_plain_text(content)),
            Inline::Footnote { .. } => {}
        }
    }
    s.trim().to_string()
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let clean: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max_chars {
        clean
    } else {
        let prefix: String = clean.chars().take(max_chars).collect();
        format!("{prefix}…")
    }
}
