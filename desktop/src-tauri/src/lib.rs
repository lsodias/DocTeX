//! Biblioteca principal do DocTeX Desktop (Tauri v2).

pub mod commands;
pub mod service;

use tauri::{Emitter, WindowEvent};

pub const EVENT_DROP_PATHS: &str = "doctex://file-drop";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                let strings: Vec<String> = paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                let _ = window.emit(EVENT_DROP_PATHS, strings);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::resolve_project,
            commands::compile_document,
            commands::inspect_source_snippet,
            commands::get_environment_status,
            commands::install_cmu_fonts,
            commands::get_tinytex_plan_cmd,
            commands::install_tinytex,
            commands::prepare_bundled_environment,
            commands::open_local_path,
            commands::open_issue_tracker,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao inicializar o aplicativo DocTeX Desktop");
}
