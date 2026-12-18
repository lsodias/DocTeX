//! Pré-processador LaTeX: expansão recursiva de `\input`/`\include`, expansão de macros
//! personalizadas (`\newcommand`, `\renewcommand`, `\providecommand`, `\DeclareMathOperator`)
//! e extração de diretivas de documento.

use crate::macros::expand_custom_macros;
use crate::report_directives::extract_header_footer_config;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tex2docx_ir::{Diagnostic, DiagnosticSeverity, HeaderFooterConfig, SourceSpan};

/// Resultado do pré-processamento do projeto `.tex`.
#[derive(Debug, Clone)]
pub struct PreprocessedTex {
    pub content: String,
    pub document_class: Option<String>,
    pub uses_booktabs: bool,
    pub header_footer: Option<HeaderFooterConfig>,
    pub included_files: Vec<PathBuf>,
    pub macros_defined: usize,
    pub macro_expansions: usize,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lê o arquivo `.tex` principal, expande recursivamente `\input{...}` e `\include{...}`
/// (protegendo contra ciclos), expande macros personalizadas e extrai metadados do preâmbulo.
pub fn preprocess_tex(main_tex: &Path) -> io::Result<PreprocessedTex> {
    preprocess_tex_with_options(main_tex, true)
}

/// Variante de [`preprocess_tex`] que permite habilitar ou desabilitar a expansão de macros.
pub fn preprocess_tex_with_options(
    main_tex: &Path,
    expand_macros: bool,
) -> io::Result<PreprocessedTex> {
    let mut visited = HashSet::new();
    let mut included_files = Vec::new();
    let mut diagnostics = Vec::new();

    let canonical = fs::canonicalize(main_tex)?;
    let root_dir = canonical
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    visited.insert(canonical.clone());

    let raw_expanded = expand_file(
        &canonical,
        &root_dir,
        &mut visited,
        &mut included_files,
        &mut diagnostics,
    )?;

    let (content, macros_defined, macro_expansions) = if expand_macros {
        let macro_res = expand_custom_macros(&raw_expanded);
        diagnostics.extend(macro_res.diagnostics);
        (
            macro_res.content,
            macro_res.macros_defined,
            macro_res.macro_expansions,
        )
    } else {
        (raw_expanded, 0, 0)
    };

    let document_class = extract_document_class(&content);
    let uses_booktabs = content.contains("\\usepackage{booktabs}")
        || content.contains("\\toprule")
        || content.contains("\\midrule");
    let header_footer = extract_header_footer_config(&content);

    Ok(PreprocessedTex {
        content,
        document_class,
        uses_booktabs,
        header_footer,
        included_files,
        macros_defined,
        macro_expansions,
        diagnostics,
    })
}

fn expand_file(
    file_path: &Path,
    root_dir: &Path,
    visited: &mut HashSet<PathBuf>,
    included_files: &mut Vec<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> io::Result<String> {
    let raw = fs::read_to_string(file_path)?;
    let file_label = file_path.file_name().map_or_else(
        || file_path.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    );
    let current_dir = file_path.parent().unwrap_or(root_dir);

    let mut out = String::with_capacity(raw.len());

    for (idx, line) in raw.lines().enumerate() {
        let line_no = (idx + 1) as u32;
        let active_code = strip_line_comment(line);

        if let Some((directive, target)) = find_include_directive(active_code) {
            if let Some(resolved) = resolve_tex_target(current_dir, root_dir, target) {
                match fs::canonicalize(&resolved) {
                    Ok(canon) => {
                        if visited.contains(&canon) {
                            diagnostics.push(Diagnostic {
                                severity: DiagnosticSeverity::Warning,
                                code: "FE010".to_string(),
                                message: format!(
                                    "Ciclo detectado em \\{directive}{{{target}}}; inclusão ignorada."
                                ),
                                suggestion: None,
                                span: Some(SourceSpan {
                                    file: Some(file_label.clone()),
                                    line: Some(line_no),
                                    column: None,
                                }),
                            });
                        } else {
                            visited.insert(canon.clone());
                            included_files.push(canon.clone());
                            let expanded = expand_file(
                                &canon,
                                root_dir,
                                visited,
                                included_files,
                                diagnostics,
                            )?;
                            visited.remove(&canon);
                            out.push_str(&expanded);
                            if !expanded.ends_with('\n') {
                                out.push('\n');
                            }
                            continue;
                        }
                    }
                    Err(_) => {
                        diagnostics.push(Diagnostic {
                            severity: DiagnosticSeverity::Warning,
                            code: "FE011".to_string(),
                            message: format!(
                                "Arquivo referenciado por \\{directive}{{{target}}} não encontrado."
                            ),
                            suggestion: None,
                            span: Some(SourceSpan {
                                file: Some(file_label.clone()),
                                line: Some(line_no),
                                column: None,
                            }),
                        });
                    }
                }
            } else {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "FE011".to_string(),
                    message: format!(
                        "Arquivo referenciado por \\{directive}{{{target}}} não encontrado."
                    ),
                    suggestion: None,
                    span: Some(SourceSpan {
                        file: Some(file_label.clone()),
                        line: Some(line_no),
                        column: None,
                    }),
                });
            }
        }

        out.push_str(line);
        out.push('\n');
    }

    Ok(out)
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

fn find_include_directive(line: &str) -> Option<(&'static str, &str)> {
    let trimmed = line.trim();
    for directive in ["input", "include"] {
        let prefix = format!("\\{directive}{{");
        if let Some(rest) = trimmed.strip_prefix(&prefix)
            && let Some(end) = rest.find('}')
        {
            let after = rest[end + 1..].trim();
            if after.is_empty() {
                return Some((directive, rest[..end].trim()));
            }
        }
    }
    None
}

fn resolve_tex_target(current_dir: &Path, root_dir: &Path, target: &str) -> Option<PathBuf> {
    let candidates = [
        current_dir.join(target),
        current_dir.join(format!("{target}.tex")),
        root_dir.join(target),
        root_dir.join(format!("{target}.tex")),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn extract_document_class(content: &str) -> Option<String> {
    for line in content.lines() {
        let code = strip_line_comment(line);
        let Some(idx) = code.find("\\documentclass") else {
            continue;
        };
        let mut rest = code[idx + "\\documentclass".len()..].trim_start();
        if let Some(after_bracket) = rest.strip_prefix('[')
            && let Some(close) = after_bracket.find(']')
        {
            rest = after_bracket[close + 1..].trim_start();
        }
        if let Some(after_brace) = rest.strip_prefix('{')
            && let Some(close) = after_brace.find('}')
        {
            let cls = after_brace[..close].trim();
            if !cls.is_empty() {
                return Some(cls.to_string());
            }
        }
    }
    None
}
