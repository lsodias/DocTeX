//! Enriquecimento de diagnósticos da IR com sugestões acionáveis e leitor contextual de código `.tex`.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tex2docx_ir::{Diagnostic, DiagnosticSeverity};

const MAX_SNIPPET_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// Diagnóstico pronto para o painel clicável do aplicativo desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesktopDiagnostic {
    pub code: String,
    pub severity: String,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub suggestion: String,
}

/// Linha individual retornada no visor contextual de código-fonte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SnippetLine {
    pub number: u32,
    pub text: String,
    pub highlighted: bool,
}

/// Trecho contextual de código-fonte exibido quando o usuário clica em um diagnóstico.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceSnippet {
    pub file: String,
    pub target_line: u32,
    pub total_lines: u32,
    pub lines: Vec<SnippetLine>,
}

/// Converte diagnósticos da IR para o formato rico do Desktop com sugestões acionáveis.
pub fn enrich_diagnostics(
    diagnostics: &[Diagnostic],
    default_tex_path: &Path,
) -> Vec<DesktopDiagnostic> {
    let default_dir = default_tex_path.parent().unwrap_or_else(|| Path::new("."));
    diagnostics
        .iter()
        .map(|diag| {
            let severity = match diag.severity {
                DiagnosticSeverity::Error => "error",
                DiagnosticSeverity::Warning => "warning",
                DiagnosticSeverity::Info => "info",
            }
            .to_string();

            let resolved_file = diag.span.as_ref().map(|span| {
                resolve_diagnostic_file(
                    span.file.as_deref().unwrap_or_default(),
                    default_dir,
                    default_tex_path,
                )
            });

            let suggestion = diag
                .suggestion
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| derive_suggestion(&diag.code, &diag.message));

            DesktopDiagnostic {
                code: diag.code.clone(),
                severity,
                message: diag.message.clone(),
                file: resolved_file,
                line: diag.span.as_ref().and_then(|s| s.line),
                column: diag.span.as_ref().and_then(|s| s.column),
                suggestion,
            }
        })
        .collect()
}

fn resolve_diagnostic_file(raw_file: &str, base_dir: &Path, fallback: &Path) -> String {
    let candidate = PathBuf::from(raw_file);
    if candidate.is_absolute() && candidate.is_file() {
        return candidate.to_string_lossy().into_owned();
    }
    let joined = base_dir.join(&candidate);
    if joined.is_file() {
        return joined.to_string_lossy().into_owned();
    }
    if fallback.is_file() && raw_file.trim().is_empty() {
        return fallback.to_string_lossy().into_owned();
    }
    raw_file.to_string()
}

/// Deriva uma orientação prática em português a partir do código/mensagem do diagnóstico.
pub fn derive_suggestion(code: &str, message: &str) -> String {
    let code_upper = code.to_ascii_uppercase();
    let msg_lower = message.to_ascii_lowercase();

    if code_upper.contains("OMML") || msg_lower.contains("omml") || msg_lower.contains("math") {
        return "Revise a expressão matemática no arquivo .tex; prefira ambientes padrão (equation, align, cases) ou macros declaradas com \\newcommand.".to_string();
    }
    if code_upper.contains("FONT") || msg_lower.contains("cmu") || msg_lower.contains("fonte") {
        return "Abra o Assistente de Ambiente e clique em 'Instalar fontes CMU' para garantir fidelidade tipográfica no Word.".to_string();
    }
    if code_upper.contains("TEX") || msg_lower.contains("lualatex") || msg_lower.contains(".sty") {
        return "Verifique a instalação do LuaLaTeX/TinyTeX no Assistente de Ambiente ou habilite a instalação opcional de pacotes CTAN.".to_string();
    }
    if code_upper.contains("GRAPHICS")
        || code_upper.contains("TIKZ")
        || msg_lower.contains("includegraphics")
        || msg_lower.contains("tikz")
    {
        return "Confirme que a figura existe no caminho informado (ou em \\graphicspath) e que dvisvgm/pdftocairo estão disponíveis.".to_string();
    }
    if code_upper.contains("LABEL")
        || code_upper.contains("REF")
        || msg_lower.contains("rótulo")
        || msg_lower.contains("label")
    {
        return "Execute a compilação com o motor TeX habilitado (sem --no-tex) para resolver todos os contadores do arquivo .aux.".to_string();
    }
    if code_upper.contains("TEMPLATE") || msg_lower.contains("template") {
        return "Valide o arquivo .docx de referência escolhido ou selecione um dos perfis embutidos (Fiel 1:1, ABNT, IEEE, Corporativo).".to_string();
    }
    if code_upper.contains("MACRO") || msg_lower.contains("macro") {
        return "Declare macros personalizadas no preâmbulo com \\newcommand ou \\DeclareMathOperator antes do \\begin{document}.".to_string();
    }

    "Clique neste item para inspecionar o trecho correspondente no arquivo .tex e revisar o comando sinalizado.".to_string()
}

/// Lê um trecho contextual em torno de `target_line` (1-indexada) para exibição no painel clicável.
pub fn read_source_snippet(
    file: &Path,
    target_line: u32,
    context_lines: u32,
) -> Result<SourceSnippet, String> {
    let meta = fs::metadata(file)
        .map_err(|e| format!("não foi possível acessar '{}': {e}", file.display()))?;
    if !meta.is_file() {
        return Err(format!("'{}' não é um arquivo legível.", file.display()));
    }
    if meta.len() > MAX_SNIPPET_FILE_BYTES {
        return Err(format!(
            "arquivo '{}' excede o limite de inspeção ({MAX_SNIPPET_FILE_BYTES} bytes).",
            file.display()
        ));
    }

    let raw = fs::read_to_string(file)
        .map_err(|e| format!("falha ao ler texto UTF-8 de '{}': {e}", file.display()))?;
    let all_lines: Vec<&str> = raw.lines().collect();
    let total_lines = all_lines.len() as u32;
    let clamped_target = target_line.max(1).min(total_lines.max(1));
    let start = clamped_target.saturating_sub(context_lines).max(1);
    let end = clamped_target
        .saturating_add(context_lines)
        .min(total_lines);

    let mut lines = Vec::new();
    for line_no in start..=end {
        if let Some(text) = all_lines.get((line_no - 1) as usize) {
            lines.push(SnippetLine {
                number: line_no,
                text: (*text).to_string(),
                highlighted: line_no == clamped_target,
            });
        }
    }

    Ok(SourceSnippet {
        file: file.to_string_lossy().into_owned(),
        target_line: clamped_target,
        total_lines,
        lines,
    })
}
