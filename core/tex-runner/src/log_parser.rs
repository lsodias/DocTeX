//! Extrator de diagnósticos estruturados a partir do `.log` do motor TeX.

use tex2docx_ir::{Diagnostic, DiagnosticSeverity, SourceSpan};

/// Analisa o conteúdo de um `.log` do `LuaLaTeX`/`pdfLaTeX` e produz diagnósticos acionáveis.
pub fn parse_tex_log(log_content: &str, main_file: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let lines: Vec<&str> = log_content.lines().collect();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        // 1. Pacote / classe ausente (`! LaTeX Error: File `foo.sty' not found.`)
        if let Some(missing_file) = extract_missing_file(line) {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Error,
                code: "TEX002".to_string(),
                message: format!("Arquivo ou pacote TeX não encontrado: '{missing_file}'."),
                suggestion: Some(format!(
                    "Instale o pacote correspondente (ex.: via `tlmgr install` ou TeX Live Utility) para '{missing_file}'."
                )),
                span: Some(SourceSpan {
                    file: Some(main_file.to_string()),
                    line: find_nearby_line_number(&lines, i),
                    column: None,
                }),
            });
            i += 1;
            continue;
        }

        // 2. Erro fatal TeX (`! ...`)
        if let Some(err_msg) = line.strip_prefix("! ") {
            let line_num = find_nearby_line_number(&lines, i);
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Error,
                code: "TEX001".to_string(),
                message: err_msg.trim().to_string(),
                suggestion: None,
                span: Some(SourceSpan {
                    file: Some(main_file.to_string()),
                    line: line_num,
                    column: None,
                }),
            });
            i += 1;
            continue;
        }

        // 3. Referências ou citações indefinidas
        if line.contains("LaTeX Warning:")
            && (line.contains("undefined") || line.contains("multiply-defined"))
        {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "TEX003".to_string(),
                message: line.trim().to_string(),
                suggestion: Some(
                    "Verifique se o rótulo/citação existe e se o projeto possui .bib compilado."
                        .to_string(),
                ),
                span: Some(SourceSpan {
                    file: Some(main_file.to_string()),
                    line: None,
                    column: None,
                }),
            });
        }

        i += 1;
    }

    diagnostics
}

fn extract_missing_file(line: &str) -> Option<&str> {
    let marker = "File `";
    let start = line.find(marker)? + marker.len();
    let rest = &line[start..];
    let end = rest.find("' not found")?;
    Some(&rest[..end])
}

fn find_nearby_line_number(lines: &[&str], from_idx: usize) -> Option<u32> {
    let limit = (from_idx + 8).min(lines.len());
    for l in &lines[from_idx..limit] {
        if let Some(rest) = l.strip_prefix("l.") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u32>()
                && n >= 1
            {
                return Some(n);
            }
        }
    }
    None
}

/// Somente erros de arquivo do LaTeX. O log é entrada não confiável, mesmo
/// com shell escape desativado. Nunca transforme TEX002 genérico em comando.
pub fn missing_package_files(log: &str) -> Vec<String> {
    let mut files = std::collections::BTreeSet::new();
    for line in log.lines() {
        if let Some(file) = line
            .trim()
            .strip_prefix("! LaTeX Error: File `")
            .and_then(|s| s.strip_suffix("' not found."))
            && package_stem(file).is_some()
        {
            files.insert(file.to_owned());
        }
    }
    files.into_iter().collect()
}

pub(crate) fn valid_package(name: &str) -> bool {
    name.len() <= 96
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub(crate) fn package_stem(file: &str) -> Option<&str> {
    let (stem, ext) = file.rsplit_once('.')?;
    (matches!(ext, "sty" | "cls") && valid_package(stem)).then_some(stem)
}

#[cfg(test)]
mod package_tests {
    use super::*;
    #[test]
    fn filters_log_and_deduplicates() {
        let mut log = String::from(
            "! LaTeX Error: File `xcolor.sty' not found.\r\n! LaTeX Error: File `exam-2.cls' not found.\n! LaTeX Error: File `xcolor.sty' not found.\nFile `fake.sty' not found.\n",
        );
        for bad in [
            "--help.sty",
            "-x.sty",
            "../bad.sty",
            "a/b.sty",
            "a\\b.cls",
            "a b.sty",
            "a;b.sty",
            "a|b.sty",
            "a&b.sty",
            "a$.sty",
            "a%.sty",
            "a..b.cls",
            "x.tex",
            "x.png",
            ".sty",
            "é.sty",
            "a\nxyz.sty",
            "a.sty' not found. extra",
        ] {
            log.push_str(&format!("! LaTeX Error: File `{bad}' not found.\n"));
        }
        assert_eq!(missing_package_files(&log), ["exam-2.cls", "xcolor.sty"]);
        assert!(!valid_package(&"a".repeat(97)));
    }
}
