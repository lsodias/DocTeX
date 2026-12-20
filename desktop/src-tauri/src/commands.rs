//! Comandos IPC Tauri v2 expostos à interface gráfica do DocTeX Desktop.

use crate::service::compiler::{CompileOutcome, CompileRequest, run_compile_pipeline};
use crate::service::diagnostics::{SourceSnippet, read_source_snippet};
use crate::service::environment::{
    BootstrapResult, EnvironmentStatus, FontInstallDto, TinyTexInstallResult, TinyTexPlan,
    get_tinytex_plan, inspect_environment, install_cmu_fonts_action,
    prepare_bundled_environment_action, run_tinytex_install,
};
use crate::service::project::{ProjectResolution, resolve_project_input};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

pub const EVENT_COMPILE_PROGRESS: &str = "doctex://compile-progress";
pub const ISSUE_TRACKER_URL: &str = "https://github.com/lsodias/DocTeX/issues/new/choose";

/// Permite abrir externamente apenas URLs oficiais pré-autorizadas do repositório DocTeX.
pub fn validate_official_external_url(raw: &str) -> Result<&'static str, String> {
    match raw.trim() {
        ISSUE_TRACKER_URL => Ok(ISSUE_TRACKER_URL),
        "https://github.com/lsodias/DocTeX/discussions" => {
            Ok("https://github.com/lsodias/DocTeX/discussions")
        }
        other => Err(format!("URL externa não autorizada: '{other}'")),
    }
}

/// Valida se um caminho local pode ser aberto com segurança pelo aplicativo padrão do SO.
pub fn validate_openable_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("caminho vazio.".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.exists() {
        return Err(format!("caminho não encontrado: '{}'", path.display()));
    }
    if path.is_dir() {
        return Ok(path);
    }
    let allowed = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "docx" | "pdf" | "tex" | "json" | "log" | "bib"
            )
        });
    if !allowed {
        return Err(format!(
            "extensão não permitida para abertura direta: '{}'",
            path.display()
        ));
    }
    Ok(path)
}

#[tauri::command]
pub fn resolve_project(path: String) -> Result<ProjectResolution, String> {
    resolve_project_input(PathBuf::from(path.trim()).as_path())
}

#[tauri::command]
pub async fn compile_document(
    app: AppHandle,
    request: CompileRequest,
) -> Result<CompileOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_compile_pipeline(&request, |event| {
            let _ = app.emit(EVENT_COMPILE_PROGRESS, &event);
        })
    })
    .await
    .map_err(|e| format!("falha interna na thread de compilação: {e}"))?
}

#[tauri::command]
pub fn inspect_source_snippet(
    file: String,
    line: u32,
    context_lines: Option<u32>,
) -> Result<SourceSnippet, String> {
    let ctx = context_lines.unwrap_or(6).min(30);
    read_source_snippet(PathBuf::from(file.trim()).as_path(), line, ctx)
}

#[tauri::command]
pub async fn get_environment_status() -> Result<EnvironmentStatus, String> {
    tauri::async_runtime::spawn_blocking(inspect_environment)
        .await
        .map_err(|e| format!("falha ao inspecionar ambiente: {e}"))
}

#[tauri::command]
pub async fn install_cmu_fonts() -> Result<FontInstallDto, String> {
    tauri::async_runtime::spawn_blocking(install_cmu_fonts_action)
        .await
        .map_err(|e| format!("falha ao instalar fontes CMU: {e}"))?
}

#[tauri::command]
pub async fn get_tinytex_plan_cmd() -> Result<TinyTexPlan, String> {
    tauri::async_runtime::spawn_blocking(get_tinytex_plan)
        .await
        .map_err(|e| format!("falha ao consultar plano TinyTeX: {e}"))?
}

#[tauri::command]
pub async fn install_tinytex() -> Result<TinyTexInstallResult, String> {
    tauri::async_runtime::spawn_blocking(run_tinytex_install)
        .await
        .map_err(|e| format!("falha ao executar instalador TinyTeX: {e}"))?
}

#[tauri::command]
pub async fn prepare_bundled_environment() -> Result<BootstrapResult, String> {
    tauri::async_runtime::spawn_blocking(prepare_bundled_environment_action)
        .await
        .map_err(|e| format!("falha ao preparar ambiente embutido: {e}"))?
}

#[tauri::command]
pub fn open_local_path(app: AppHandle, path: String) -> Result<(), String> {
    let valid = validate_openable_path(&path)?;
    app.opener()
        .open_path(valid.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| format!("não foi possível abrir '{}': {e}", valid.display()))
}

#[tauri::command]
pub fn open_issue_tracker(app: AppHandle) -> Result<(), String> {
    let url = validate_official_external_url(ISSUE_TRACKER_URL)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("não foi possível abrir o navegador em '{url}': {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_official_doctex_external_urls() {
        assert_eq!(
            validate_official_external_url(ISSUE_TRACKER_URL).unwrap(),
            ISSUE_TRACKER_URL
        );
        assert!(validate_official_external_url("https://example.com").is_err());
        assert!(validate_official_external_url("javascript:alert(1)").is_err());
        assert!(validate_official_external_url("file:///etc/passwd").is_err());
    }
}
