//! Resolução de arquivos `.tex` e pastas de projeto arrastadas ou selecionadas no Desktop.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Resultado da inspeção de um arquivo `.tex` ou diretório de projeto LaTeX.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectResolution {
    pub input_path: String,
    pub is_directory: bool,
    pub root_dir: String,
    pub selected_tex: String,
    pub candidate_tex_files: Vec<String>,
    pub suggested_output_docx: String,
    pub sibling_pdf: Option<String>,
}

/// Resolve um caminho de entrada (arquivo `.tex` ou diretório de projeto) em um alvo compilável.
pub fn resolve_project_input(path: &Path) -> Result<ProjectResolution, String> {
    if !path.exists() {
        return Err(format!("caminho não encontrado: '{}'", path.display()));
    }

    if path.is_file() {
        let is_tex = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tex"));
        if !is_tex {
            return Err(format!(
                "selecione um arquivo .tex ou uma pasta de projeto (recebido: '{}')",
                path.display()
            ));
        }

        let canonical = path.to_path_buf();
        let root_dir = canonical
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let suggested_output_docx = canonical.with_extension("docx");
        let sibling_pdf = find_sibling_pdf(&canonical);

        return Ok(ProjectResolution {
            input_path: canonical.to_string_lossy().into_owned(),
            is_directory: false,
            root_dir: root_dir.to_string_lossy().into_owned(),
            selected_tex: canonical.to_string_lossy().into_owned(),
            candidate_tex_files: vec![canonical.to_string_lossy().into_owned()],
            suggested_output_docx: suggested_output_docx.to_string_lossy().into_owned(),
            sibling_pdf: sibling_pdf.map(|p| p.to_string_lossy().into_owned()),
        });
    }

    if path.is_dir() {
        let mut entries: Vec<(u8, String, PathBuf)> = Vec::new();
        let read_dir = fs::read_dir(path)
            .map_err(|e| format!("falha ao listar pasta '{}': {e}", path.display()))?;

        for entry in read_dir.flatten() {
            let candidate = entry.path();
            let is_tex = candidate.is_file()
                && candidate
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("tex"));
            if !is_tex {
                continue;
            }

            let file_name = candidate
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let has_documentclass = file_contains_documentclass(&candidate);
            let priority = match (file_name.as_str(), has_documentclass) {
                ("main.tex", true) => 0,
                ("main.tex", false) => 1,
                ("index.tex", true) => 2,
                (_, true) => 3,
                _ => 4,
            };
            entries.push((priority, file_name, candidate));
        }

        if entries.is_empty() {
            return Err(format!(
                "nenhum arquivo .tex encontrado na raiz da pasta '{}'",
                path.display()
            ));
        }

        entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let selected = entries[0].2.clone();
        let candidate_tex_files = entries
            .into_iter()
            .map(|(_, _, p)| p.to_string_lossy().into_owned())
            .collect();
        let suggested_output_docx = selected.with_extension("docx");
        let sibling_pdf = find_sibling_pdf(&selected);

        return Ok(ProjectResolution {
            input_path: path.to_string_lossy().into_owned(),
            is_directory: true,
            root_dir: path.to_string_lossy().into_owned(),
            selected_tex: selected.to_string_lossy().into_owned(),
            candidate_tex_files,
            suggested_output_docx: suggested_output_docx.to_string_lossy().into_owned(),
            sibling_pdf: sibling_pdf.map(|p| p.to_string_lossy().into_owned()),
        });
    }

    Err(format!(
        "tipo de caminho não suportado: '{}'",
        path.display()
    ))
}

/// Localiza um arquivo `.pdf` irmão (mesmo nome-base do `.tex`) para comparação rápida.
pub fn find_sibling_pdf(tex_path: &Path) -> Option<PathBuf> {
    let pdf = tex_path.with_extension("pdf");
    pdf.is_file().then_some(pdf)
}

fn file_contains_documentclass(path: &Path) -> bool {
    let Ok(raw) = fs::read(path) else {
        return false;
    };
    let head_len = raw.len().min(16 * 1024);
    let head = String::from_utf8_lossy(&raw[..head_len]);
    head.lines().any(|line| {
        let trimmed = line.trim_start();
        !trimmed.starts_with('%') && trimmed.contains("\\documentclass")
    })
}
