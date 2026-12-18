use doctex_desktop_lib::commands::validate_openable_path;
use doctex_desktop_lib::service::compiler::{
    BuildMode, CompileRequest, build_emit_config, run_compile_pipeline,
};
use doctex_desktop_lib::service::diagnostics::{
    derive_suggestion, enrich_diagnostics, read_source_snippet,
};
use doctex_desktop_lib::service::environment::{
    get_tinytex_plan_from_script, inspect_environment, locate_setup_tinytex_script,
};
use doctex_desktop_lib::service::project::resolve_project_input;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tex2docx_frontend_tex::find_pandoc;
use tex2docx_ir::{Diagnostic, DiagnosticSeverity, SourceSpan};
use tex2docx_ooxml_emitter::StyleProfile;

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = env::temp_dir().join(format!("doctex-desktop-test-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn resolves_single_tex_file_and_detects_sibling_pdf() {
    let dir = unique_temp_dir("single-file");
    let tex = dir.join("artigo.tex");
    let pdf = dir.join("artigo.pdf");
    fs::write(
        &tex,
        "\\documentclass{article}\n\\begin{document}Oi\\end{document}\n",
    )
    .unwrap();
    fs::write(&pdf, b"%PDF-1.7\n").unwrap();

    let resolved = resolve_project_input(&tex).unwrap();
    assert!(!resolved.is_directory);
    assert_eq!(PathBuf::from(&resolved.selected_tex), tex);
    assert_eq!(
        PathBuf::from(&resolved.suggested_output_docx),
        dir.join("artigo.docx")
    );
    assert_eq!(resolved.sibling_pdf.map(PathBuf::from), Some(pdf));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn resolves_project_directory_prioritizing_main_and_documentclass() {
    let dir = unique_temp_dir("project-dir");
    fs::write(dir.join("chapter1.tex"), "\\section{Intro}\n").unwrap();
    fs::write(
        dir.join("report.tex"),
        "\\documentclass{report}\n\\begin{document}Relatório\\end{document}\n",
    )
    .unwrap();

    let resolved = resolve_project_input(&dir).unwrap();
    assert!(resolved.is_directory);
    assert_eq!(
        Path::new(&resolved.selected_tex)
            .file_name()
            .and_then(|s| s.to_str()),
        Some("report.tex")
    );
    assert_eq!(resolved.candidate_tex_files.len(), 2);

    // Ao adicionar main.tex com \documentclass, ele passa a ter prioridade máxima.
    fs::write(
        dir.join("main.tex"),
        "\\documentclass{article}\n\\begin{document}Principal\\end{document}\n",
    )
    .unwrap();
    let resolved_main = resolve_project_input(&dir).unwrap();
    assert_eq!(
        Path::new(&resolved_main.selected_tex)
            .file_name()
            .and_then(|s| s.to_str()),
        Some("main.tex")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_non_tex_file_and_empty_directory() {
    let dir = unique_temp_dir("invalid-inputs");
    let txt = dir.join("notas.txt");
    fs::write(&txt, "texto").unwrap();

    assert!(resolve_project_input(&txt).is_err());
    assert!(resolve_project_input(&dir).is_err());
    assert!(validate_openable_path(txt.to_str().unwrap()).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn maps_build_modes_and_validates_custom_template_path() {
    let faithful = build_emit_config(BuildMode::Faithful, None).unwrap();
    assert_eq!(faithful.profile, None);
    assert_eq!(faithful.template_path, None);

    let abnt = build_emit_config(BuildMode::Abnt, None).unwrap();
    assert_eq!(abnt.profile, Some(StyleProfile::Abnt));

    let corp = build_emit_config(BuildMode::CorporateReport, None).unwrap();
    assert_eq!(corp.profile, Some(StyleProfile::CorporateReport));

    assert!(build_emit_config(BuildMode::CustomTemplate, None).is_err());
    assert!(build_emit_config(BuildMode::CustomTemplate, Some("/nao/existe/ref.docx")).is_err());
}

#[test]
fn enriches_diagnostics_with_suggestions_and_reads_source_snippet() {
    let dir = unique_temp_dir("snippet");
    let tex = dir.join("main.tex");
    fs::write(
        &tex,
        "\\documentclass{article}\n\\begin{document}\nLinha 3\n\\alpha + \\beta\nLinha 5\n\\end{document}\n",
    )
    .unwrap();

    let diag = Diagnostic {
        code: "OMML_FALLBACK".to_string(),
        severity: DiagnosticSeverity::Warning,
        message: "Macro matemática não reconhecida em OMML.".to_string(),
        span: Some(SourceSpan {
            file: Some("main.tex".to_string()),
            line: Some(4),
            column: Some(1),
        }),
        suggestion: None,
    };
    let explicit_diag = Diagnostic {
        code: "CUSTOM_HINT".to_string(),
        severity: DiagnosticSeverity::Info,
        message: "Aviso informativo.".to_string(),
        span: None,
        suggestion: Some("Sugestão explícita vinda da IR.".to_string()),
    };

    let enriched = enrich_diagnostics(&[diag, explicit_diag], &tex);
    assert_eq!(enriched.len(), 2);
    assert_eq!(enriched[0].severity, "warning");
    assert_eq!(enriched[0].line, Some(4));
    assert_eq!(
        enriched[0].file.as_deref(),
        Some(tex.to_string_lossy().as_ref())
    );
    assert!(enriched[0].suggestion.contains("matemática"));
    assert_eq!(enriched[1].suggestion, "Sugestão explícita vinda da IR.");
    assert!(derive_suggestion("FONT_MISSING", "CMU").contains("CMU"));

    let snippet = read_source_snippet(&tex, 4, 1).unwrap();
    assert_eq!(snippet.target_line, 4);
    assert_eq!(snippet.lines.len(), 3);
    assert_eq!(snippet.lines[1].number, 4);
    assert!(snippet.lines[1].highlighted);
    assert!(snippet.lines[1].text.contains("\\alpha"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn inspects_environment_and_parses_tinytex_dry_run_plan() {
    let env_status = inspect_environment();
    assert_eq!(env_status.tools.len(), 5);
    assert!(env_status.tools.iter().any(|t| t.name == "lualatex"));
    assert!(env_status.tools.iter().any(|t| t.name == "pandoc"));
    assert!(env_status.tools.iter().any(|t| t.name == "tlmgr"));

    let script = locate_setup_tinytex_script().expect("scripts/setup_tinytex.py deve existir");
    if let Ok(plan) = get_tinytex_plan_from_script(&script) {
        assert!(
            plan.download_url
                .starts_with("https://github.com/rstudio/tinytex-releases/")
        );
        assert_eq!(plan.sha256.len(), 64);
        assert!(!plan.destination.is_empty());
    }
}

#[test]
fn compile_pipeline_emits_stage_events_valid_opc_and_report_v2() {
    if find_pandoc(None).is_none() {
        // Em runners sem Pandoc instalado (ex.: Windows/macOS CI), validamos ao menos erro de pré-verificação.
        let req = CompileRequest {
            tex_path: "/caminho/inexistente/doc.tex".to_string(),
            output_path: None,
            mode: BuildMode::Faithful,
            template_path: None,
            run_tex_engine: false,
            install_missing_packages: false,
            save_report_json: false,
        };
        let mut stages = Vec::new();
        assert!(run_compile_pipeline(&req, |ev| stages.push(ev)).is_err());
        assert!(
            stages
                .iter()
                .any(|s| s.stage == "preparing" && s.status == "error")
        );
        return;
    }

    let dir = unique_temp_dir("compile-e2e");
    let tex = dir.join("sample.tex");
    let out = dir.join("sample.docx");
    fs::write(
        &tex,
        r#"\documentclass{article}
\title{Teste Desktop DocTeX}
\begin{document}
\section{Introdução}
Texto com equação inline $E = mc^2$.
\begin{equation}
a^2 + b^2 = c^2
\end{equation}
\end{document}
"#,
    )
    .unwrap();

    let req = CompileRequest {
        tex_path: tex.to_string_lossy().into_owned(),
        output_path: Some(out.to_string_lossy().into_owned()),
        mode: BuildMode::Faithful,
        template_path: None,
        run_tex_engine: false,
        install_missing_packages: false,
        save_report_json: true,
    };

    let mut events = Vec::new();
    let outcome = run_compile_pipeline(&req, |ev| events.push(ev)).unwrap();

    assert!(outcome.ok);
    assert!(outcome.opc_valid);
    assert!(outcome.bytes > 1000);
    assert!(out.is_file());
    assert!(
        outcome
            .report_path
            .as_deref()
            .is_some_and(|p| Path::new(p).is_file())
    );
    assert_eq!(outcome.report_v2["schema_version"], "v2");
    assert!(outcome.metrics.equations >= 1);

    let done_stages: Vec<&str> = events
        .iter()
        .filter(|e| e.status == "done")
        .map(|e| e.stage.as_str())
        .collect();
    assert_eq!(
        done_stages,
        vec!["preparing", "frontend", "emission", "validation"]
    );

    let _ = fs::remove_dir_all(&dir);
}
