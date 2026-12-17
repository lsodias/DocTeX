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
