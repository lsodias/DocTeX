//! Adapter de Pandoc JSON AST (`pandoc -f latex -t json`) para a IR Canônica (`tex2docx-ir`).
//!
//! A conversão detalhada de cada elemento textual reside nos submódulos de
//! [`crate::elements`] (ADR 0003). Este arquivo mantém a localização/invocação
//! do `pandoc`, o estado `ConvertContext` e o despacho principal de blocos e inlines.

use crate::colors_and_tables::{ColorPalette, MARKER_FULL_WIDTH_TABLE, MARKER_LONG_TABLE};
use crate::elements::{
    citations::{convert_cite, convert_link_or_crossref},
    figures::{convert_figure, try_promote_standalone_image_para},
    math::emit_para_with_display_math_split,
    metadata::convert_metadata,
    tables::convert_table,
    theorems::{detect_theorem_class, extract_theorem_header_and_clean_body},
};
use crate::report_directives::{MARKER_LOF, MARKER_LOT, MARKER_PAGE_BREAK, MARKER_TOC};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tex2docx_graphics::CompiledGraphic;
use tex2docx_ir::{
    Block, Diagnostic, DiagnosticSeverity, Document, GeneratedListKind, Inline, LabelEntry,
    TextMark,
};

/// Caminhos candidatos onde o binário `pandoc` embutido pelo instalador do DocTeX pode residir
/// relativamente ao diretório do executável atual (macOS `.app`, Windows NSIS/MSI, Linux `.deb`/AppImage).
pub fn bundled_pandoc_candidates(exe_dir: &Path, exe_name: &str) -> Vec<PathBuf> {
    vec![
        exe_dir.join("bundled").join(exe_name),
        exe_dir.join("resources").join("bundled").join(exe_name),
        exe_dir
            .join("..")
            .join("Resources")
            .join("bundled")
            .join(exe_name),
        exe_dir
            .join("..")
            .join("Resources")
            .join("resources")
            .join("bundled")
            .join(exe_name),
        exe_dir
            .join("..")
            .join("lib")
            .join("DocTeX")
            .join("bundled")
            .join(exe_name),
        exe_dir
            .join("..")
            .join("lib")
            .join("doctex-desktop")
            .join("bundled")
            .join(exe_name),
    ]
}

/// Localiza exclusivamente um binário `pandoc` embutido no pacote do DocTeX, se presente.
pub fn find_bundled_pandoc() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "pandoc.exe"
    } else {
        "pandoc"
    };
    let exe_path = env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    bundled_pandoc_candidates(exe_dir, exe_name)
        .into_iter()
        .find(|p| p.is_file())
}

/// Localiza o binário `pandoc` (override explícito -> embutido no DocTeX -> PATH -> caminhos padrão).
pub fn find_pandoc(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        return p.is_file().then(|| p.to_path_buf());
    }

    if let Some(bundled) = find_bundled_pandoc() {
        return Some(bundled);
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

pub(crate) struct ConvertContext<'a> {
    pub(crate) labels: &'a BTreeMap<String, LabelEntry>,
    pub(crate) citations: &'a BTreeMap<String, String>,
    pub(crate) compiled_graphics: &'a BTreeMap<String, CompiledGraphic>,
    pub(crate) working_dir: &'a Path,
    pub(crate) uses_booktabs: bool,
    pub(crate) colors: &'a ColorPalette,
    pub(crate) current_color: Option<String>,
    pub(crate) next_table_is_long: bool,
    pub(crate) next_table_is_full_width: bool,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

pub(crate) fn convert_blocks(blocks: &[Value], ctx: &mut ConvertContext<'_>) -> Vec<Block> {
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

pub(crate) fn convert_inlines(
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
        "Link" => convert_link_or_crossref(c, marks, out, ctx),
        "Cite" => convert_cite(c, out, ctx),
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

pub(crate) fn parse_attr(attr: &Value) -> (String, Vec<String>, Vec<(String, String)>) {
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

pub(crate) fn inlines_to_plain_text(inlines: &[Inline]) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn bundled_pandoc_candidates_cover_macos_windows_and_linux_layouts() {
        let root = env::temp_dir().join(format!(
            "doctex-bundled-pandoc-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let macos_bin_dir = root.join("DocTeX.app").join("Contents").join("MacOS");
        let macos_res_dir = root
            .join("DocTeX.app")
            .join("Contents")
            .join("Resources")
            .join("bundled");
        fs::create_dir_all(&macos_bin_dir).unwrap();
        fs::create_dir_all(&macos_res_dir).unwrap();
        let fake_pandoc = macos_res_dir.join("pandoc");
        fs::write(&fake_pandoc, b"binary").unwrap();

        let found = bundled_pandoc_candidates(&macos_bin_dir, "pandoc")
            .into_iter()
            .find(|p| p.is_file());
        assert_eq!(
            found.map(|p| p.canonicalize().unwrap()),
            Some(fake_pandoc.canonicalize().unwrap())
        );

        let win_dir = root.join("ProgramFiles").join("DocTeX");
        fs::create_dir_all(win_dir.join("bundled")).unwrap();
        let fake_win = win_dir.join("bundled").join("pandoc.exe");
        fs::write(&fake_win, b"mz").unwrap();
        let found_win = bundled_pandoc_candidates(&win_dir, "pandoc.exe")
            .into_iter()
            .find(|p| p.is_file());
        assert_eq!(found_win, Some(fake_win));

        let _ = fs::remove_dir_all(&root);
    }
}
