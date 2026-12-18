//! Orquestração do pipeline de compilação LaTeX -> DOCX consumindo diretamente os crates do `core/`.

use crate::service::diagnostics::{DesktopDiagnostic, enrich_diagnostics};
use crate::service::project::find_sibling_pdf;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tex2docx_cli::report;
use tex2docx_frontend_tex::{FrontendConfig, compile_tex_to_ir};
use tex2docx_ooxml_emitter::{EmitConfig, StyleProfile, emit_docx_to_file_with_config, validator};
use tex2docx_tex_runner::RunnerConfig;

/// Modos de estilo/layout suportados pelo seletor do aplicativo desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuildMode {
    Faithful,
    DefaultAcademic,
    Abnt,
    Ieee,
    CorporateReport,
    CustomTemplate,
}

/// Parâmetros de compilação enviados pela interface gráfica.
#[derive(Debug, Clone, Deserialize)]
pub struct CompileRequest {
    pub tex_path: String,
    pub output_path: Option<String>,
    pub mode: BuildMode,
    pub template_path: Option<String>,
    pub run_tex_engine: bool,
    pub install_missing_packages: bool,
    pub save_report_json: bool,
}

/// Evento incremental emitido em cada etapa do pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageEvent {
    pub stage: String,
    pub status: String,
    pub message: String,
    pub elapsed_ms: Option<u128>,
}

/// Métricas resumidas da compilação (espelhando `--report-schema v2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompileMetrics {
    pub blocks: u64,
    pub equations: u64,
    pub labels: u64,
    pub figures: u64,
}

/// Tempos por etapa em milissegundos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompileTimingsMs {
    pub frontend: u128,
    pub emission: u128,
    pub validation: u128,
    pub total: u128,
}

/// Resultado completo da compilação retornado para a interface gráfica.
#[derive(Debug, Clone, Serialize)]
pub struct CompileOutcome {
    pub ok: bool,
    pub tex_path: String,
    pub output_docx: String,
    pub sibling_pdf: Option<String>,
    pub report_path: Option<String>,
    pub bytes: usize,
    pub opc_valid: bool,
    pub opc_error: Option<String>,
    pub metrics: CompileMetrics,
    pub timings_ms: CompileTimingsMs,
    pub diagnostics: Vec<DesktopDiagnostic>,
    pub report_v2: Value,
}

/// Constrói `EmitConfig` validando coerência entre o modo escolhido e o caminho de template.
pub fn build_emit_config(
    mode: BuildMode,
    template_path: Option<&str>,
) -> Result<EmitConfig, String> {
    match mode {
        BuildMode::Faithful => Ok(EmitConfig::default()),
        BuildMode::DefaultAcademic => Ok(EmitConfig {
            profile: Some(StyleProfile::DefaultAcademic),
            template_path: None,
        }),
        BuildMode::Abnt => Ok(EmitConfig {
            profile: Some(StyleProfile::Abnt),
            template_path: None,
        }),
        BuildMode::Ieee => Ok(EmitConfig {
            profile: Some(StyleProfile::Ieee),
            template_path: None,
        }),
        BuildMode::CorporateReport => Ok(EmitConfig {
            profile: Some(StyleProfile::CorporateReport),
            template_path: None,
        }),
        BuildMode::CustomTemplate => {
            let raw = template_path
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    "selecione um arquivo .docx de referência para o modo Template Externo."
                        .to_string()
                })?;
            let path = PathBuf::from(raw);
            if !path.is_file() {
                return Err(format!(
                    "arquivo de template .docx não encontrado: '{}'",
                    path.display()
                ));
            }
            Ok(EmitConfig {
                profile: None,
                template_path: Some(path),
            })
        }
    }
}

/// Executa o pipeline completo sobre `core/*`, emitindo eventos de progresso por etapa.
pub fn run_compile_pipeline<F>(
    req: &CompileRequest,
    mut on_stage: F,
) -> Result<CompileOutcome, String>
where
    F: FnMut(StageEvent),
{
    let total_started = Instant::now();
    on_stage(StageEvent {
        stage: "preparing".to_string(),
        status: "running".to_string(),
        message: "Validando arquivo .tex, modo de estilo e caminho de saída...".to_string(),
        elapsed_ms: None,
    });

    let tex_path = PathBuf::from(req.tex_path.trim());
    if !tex_path.is_file() {
        let err = format!("arquivo .tex não encontrado: '{}'", tex_path.display());
        on_stage(StageEvent {
            stage: "preparing".to_string(),
            status: "error".to_string(),
            message: err.clone(),
            elapsed_ms: Some(total_started.elapsed().as_millis()),
        });
        return Err(err);
    }

    if req.install_missing_packages && !req.run_tex_engine {
        let err =
            "a instalação automática de pacotes CTAN exige que o motor TeX (LuaLaTeX) esteja habilitado."
                .to_string();
        on_stage(StageEvent {
            stage: "preparing".to_string(),
            status: "error".to_string(),
            message: err.clone(),
            elapsed_ms: Some(total_started.elapsed().as_millis()),
        });
        return Err(err);
    }

    let emit_cfg = build_emit_config(req.mode, req.template_path.as_deref()).inspect_err(|e| {
        on_stage(StageEvent {
            stage: "preparing".to_string(),
            status: "error".to_string(),
            message: e.clone(),
            elapsed_ms: Some(total_started.elapsed().as_millis()),
        });
    })?;

    let docx_path = req
        .output_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| tex_path.with_extension("docx"));

    on_stage(StageEvent {
        stage: "preparing".to_string(),
        status: "done".to_string(),
        message: format!("Entrada pronta: {}", tex_path.display()),
        elapsed_ms: Some(total_started.elapsed().as_millis()),
    });

    // Estágio 2: Motor TeX + Gráficos + Frontend -> IR Canônica
    on_stage(StageEvent {
        stage: "frontend".to_string(),
        status: "running".to_string(),
        message: if req.run_tex_engine {
            "Executando LuaLaTeX (.aux/.bbl), externalização vetorial e Frontend -> IR..."
                .to_string()
        } else {
            "Executando Frontend -> IR em modo rápido (--no-tex)...".to_string()
        },
        elapsed_ms: None,
    });

    let frontend_started = Instant::now();
    let config = FrontendConfig {
        runner: RunnerConfig {
            install_missing_packages: req.install_missing_packages,
            ..RunnerConfig::default()
        },
        run_tex_engine: req.run_tex_engine,
        ..FrontendConfig::default()
    };

    let mut doc = compile_tex_to_ir(&tex_path, &config).map_err(|e| {
        let msg = format!("falha na compilação LaTeX -> IR: {e}");
        on_stage(StageEvent {
            stage: "frontend".to_string(),
            status: "error".to_string(),
            message: msg.clone(),
            elapsed_ms: Some(frontend_started.elapsed().as_millis()),
        });
        msg
    })?;
    let frontend_elapsed = frontend_started.elapsed();

    on_stage(StageEvent {
        stage: "frontend".to_string(),
        status: "done".to_string(),
        message: format!(
            "IR gerada ({} blocos, {} rótulos .aux).",
            doc.blocks.len(),
            doc.labels.len()
        ),
        elapsed_ms: Some(frontend_elapsed.as_millis()),
    });

    // Estágio 3: Emissor OOXML + Equações OMML -> .docx
    on_stage(StageEvent {
        stage: "emission".to_string(),
        status: "running".to_string(),
        message: "Emitindo pacote OOXML (.docx) e equações OMML editáveis...".to_string(),
        elapsed_ms: None,
    });

    let emission_started = Instant::now();
    let emitted = emit_docx_to_file_with_config(&doc, &docx_path, &emit_cfg).map_err(|e| {
        let msg = format!("falha ao emitir .docx: {e}");
        on_stage(StageEvent {
            stage: "emission".to_string(),
            status: "error".to_string(),
            message: msg.clone(),
            elapsed_ms: Some(emission_started.elapsed().as_millis()),
        });
        msg
    })?;
    let emission_elapsed = emission_started.elapsed();
    doc.diagnostics.extend(emitted.diagnostics);

    on_stage(StageEvent {
        stage: "emission".to_string(),
        status: "done".to_string(),
        message: format!("DOCX gravado ({} bytes).", emitted.bytes.len()),
        elapsed_ms: Some(emission_elapsed.as_millis()),
    });

    // Estágio 4: Validação nativa XML/OPC Tier 0
    on_stage(StageEvent {
        stage: "validation".to_string(),
        status: "running".to_string(),
        message: "Validando integridade XML e relacionamentos OPC (Tier 0)...".to_string(),
        elapsed_ms: None,
    });

    let validation_started = Instant::now();
    let opc = validator::validate_docx(&emitted.bytes);
    let validation_elapsed = validation_started.elapsed();

    on_stage(StageEvent {
        stage: "validation".to_string(),
        status: if opc.is_ok() { "done" } else { "error" }.to_string(),
        message: match &opc {
            Ok(()) => "Pacote .docx aprovado na validação OPC Tier 0.".to_string(),
            Err(err) => format!("Falha OPC Tier 0: {err}"),
        },
        elapsed_ms: Some(validation_elapsed.as_millis()),
    });

    let mut summary = report::envelope(
        &doc,
        report::Timings {
            frontend: frontend_elapsed,
            emission: emission_elapsed,
            validation: validation_elapsed,
        },
        &opc,
    );
    summary["output"] = json!(docx_path.to_string_lossy());
    summary["bytes"] = json!(emitted.bytes.len());

    let report_path = if req.save_report_json {
        let target = default_report_path(&docx_path);
        let pretty = serde_json::to_string_pretty(&summary)
            .map_err(|e| format!("falha ao serializar relatório v2: {e}"))?;
        fs::write(&target, pretty)
            .map_err(|e| format!("falha ao gravar relatório '{}': {e}", target.display()))?;
        Some(target.to_string_lossy().into_owned())
    } else {
        None
    };

    let metrics = CompileMetrics {
        blocks: summary["metrics"]["blocks"].as_u64().unwrap_or(0),
        equations: summary["metrics"]["equations"].as_u64().unwrap_or(0),
        labels: summary["metrics"]["labels"].as_u64().unwrap_or(0),
        figures: summary["metrics"]["figures"].as_u64().unwrap_or(0),
    };

    let timings_ms = CompileTimingsMs {
        frontend: frontend_elapsed.as_millis(),
        emission: emission_elapsed.as_millis(),
        validation: validation_elapsed.as_millis(),
        total: total_started.elapsed().as_millis(),
    };

    let diagnostics = enrich_diagnostics(&doc.diagnostics, &tex_path);
    let sibling_pdf = find_sibling_pdf(&tex_path).map(|p| p.to_string_lossy().into_owned());

    Ok(CompileOutcome {
        ok: opc.is_ok(),
        tex_path: tex_path.to_string_lossy().into_owned(),
        output_docx: docx_path.to_string_lossy().into_owned(),
        sibling_pdf,
        report_path,
        bytes: emitted.bytes.len(),
        opc_valid: opc.is_ok(),
        opc_error: opc.err(),
        metrics,
        timings_ms,
        diagnostics,
        report_v2: summary,
    })
}

fn default_report_path(docx_path: &Path) -> PathBuf {
    let mut name = docx_path
        .file_stem()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| "doctex".into());
    name.push(".report.v2.json");
    docx_path.with_file_name(name)
}
