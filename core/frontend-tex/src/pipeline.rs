//! Orquestração do pipeline Frontend TeX v1:
//! `tex-runner` (ground truth `.aux`/`.bbl`) + pré-processador + Pandoc AST → IR Canônica validada.

use crate::pandoc::{find_pandoc, pandoc_ast_to_ir, run_pandoc_ast};
use crate::preprocess::preprocess_tex;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tex2docx_graphics::{GraphicsConfig, GraphicsError, externalize_programmatic_graphics};
use tex2docx_ir::{Block, Document, LabelEntry, ValidationError, validate_document};
use tex2docx_tex_runner::{RunnerConfig, RunnerError, run_tex_ground_truth};

static ASSET_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

/// Configuração do Frontend TeX.
#[derive(Debug, Clone)]
pub struct FrontendConfig {
    /// Executa `LuaLaTeX` real antes do parsing para obter `.aux`/`.bbl` (padrão: `true`).
    pub run_tex_engine: bool,
    /// Externaliza e vetoriza blocos TikZ/PGFPlots/tikz-cd para SVG + PNG 2x (padrão: `true`).
    pub externalize_graphics: bool,
    pub runner: RunnerConfig,
    pub graphics: GraphicsConfig,
    /// Diretório opcional onde salvar os assets SVG/PNG gerados (padrão: diretório temporário único).
    pub asset_dir: Option<PathBuf>,
    pub pandoc_override: Option<PathBuf>,
}

impl Default for FrontendConfig {
    fn default() -> Self {
        Self {
            run_tex_engine: true,
            externalize_graphics: true,
            runner: RunnerConfig::default(),
            graphics: GraphicsConfig::default(),
            asset_dir: None,
            pandoc_override: None,
        }
    }
}

/// Erros do pipeline de frontend.
#[derive(Debug)]
pub enum FrontendError {
    Io(io::Error),
    TexRunner(RunnerError),
    Graphics(GraphicsError),
    PandocNotFound,
    PandocFailed(String),
    InvalidIr(Vec<ValidationError>),
}

impl fmt::Display for FrontendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "erro de E/S no frontend TeX: {e}"),
            Self::TexRunner(e) => write!(f, "erro no motor TeX: {e}"),
            Self::Graphics(e) => write!(f, "erro ao vetorizar gráficos: {e}"),
            Self::PandocNotFound => {
                write!(f, "pandoc não encontrado no PATH nem nos diretórios padrão")
            }
            Self::PandocFailed(msg) => write!(f, "erro ao executar pandoc: {msg}"),
            Self::InvalidIr(errs) => {
                let joined = errs
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                write!(f, "IR gerada violou invariantes: {joined}")
            }
        }
    }
}

impl std::error::Error for FrontendError {}

impl From<io::Error> for FrontendError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<RunnerError> for FrontendError {
    fn from(value: RunnerError) -> Self {
        Self::TexRunner(value)
    }
}

impl From<GraphicsError> for FrontendError {
    fn from(value: GraphicsError) -> Self {
        Self::Graphics(value)
    }
}

/// Compila um projeto `.tex` até a **Representação Intermediária Canônica (`Document`)**,
/// já enriquecida com `.aux`/`.bbl`, gráficos vetorizados e validada pelas invariantes da IR.
pub fn compile_tex_to_ir(
    tex_file: &Path,
    config: &FrontendConfig,
) -> Result<Document, FrontendError> {
    let pandoc_bin =
        find_pandoc(config.pandoc_override.as_deref()).ok_or(FrontendError::PandocNotFound)?;

    let (labels, citations, bibliography, layout, tex_diags) = if config.run_tex_engine {
        let run = run_tex_ground_truth(tex_file, &config.runner)?;
        (
            run.labels,
            run.citations,
            run.bibliography,
            run.layout,
            run.diagnostics,
        )
    } else {
        (
            BTreeMap::new(),
            BTreeMap::new(),
            Vec::new(),
            None,
            Vec::new(),
        )
    };

    let preprocessed = preprocess_tex(tex_file)?;
    let working_dir = tex_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let (tex_for_pandoc, compiled_graphics, gfx_diags) = if config.externalize_graphics {
        let asset_dir = config.asset_dir.clone().unwrap_or_else(|| {
            let seq = ASSET_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            std::env::temp_dir().join(format!(
                "tex2docx-assets-{}-{seq}-{nanos}",
                std::process::id()
            ))
        });
        let ext =
            externalize_programmatic_graphics(&preprocessed.content, &asset_dir, &config.graphics)?;
        (ext.rewritten_tex, ext.assets_by_png_path, ext.diagnostics)
    } else {
        (preprocessed.content, BTreeMap::new(), Vec::new())
    };

    let ast = run_pandoc_ast(&pandoc_bin, &tex_for_pandoc, working_dir)
        .map_err(FrontendError::PandocFailed)?;

    let mut doc = pandoc_ast_to_ir(
        &ast,
        &labels,
        &citations,
        &compiled_graphics,
        working_dir,
        preprocessed.document_class,
        preprocessed.uses_booktabs,
    );
    doc.bibliography = bibliography;
    doc.metadata.layout = layout;
    reconcile_floats_with_aux_pages(&mut doc);

    // Preserva ordem de diagnósticos: TeX Runner -> Pré-processador -> Gráficos -> Pandoc Adapter
    let mut all_diags = tex_diags;
    all_diags.extend(preprocessed.diagnostics);
    all_diags.extend(gfx_diags);
    all_diags.extend(doc.diagnostics);
    doc.diagnostics = all_diags;

    validate_document(&doc).map_err(FrontendError::InvalidIr)?;
    Ok(doc)
}

/// Reconcilia a posição de figuras e tabelas flutuantes (`[ht]`, `[t]`, `[b]`) usando os números
/// de página reais gravados pelo TeX no `.aux`: se o LaTeX flutuou uma figura/tabela para uma
/// página posterior (`P_float`) permitindo que texto/equações subsequentes ocupassem a página
/// anterior (`P < P_float`), reposiciona o float logo após o último bloco da página anterior.
fn reconcile_floats_with_aux_pages(doc: &mut Document) {
    let mut i = 0usize;
    while i < doc.blocks.len() {
        let is_float = matches!(doc.blocks[i], Block::Figure { .. } | Block::Table { .. });
        if is_float && let Some(float_page) = block_resolved_page(&doc.blocks[i], &doc.labels) {
            let mut last_earlier_idx: Option<usize> = None;
            for j in (i + 1)..doc.blocks.len() {
                if let Some(p) = block_resolved_page(&doc.blocks[j], &doc.labels) {
                    if p < float_page {
                        last_earlier_idx = Some(j);
                    } else {
                        break;
                    }
                }
            }
            if let Some(target_idx) = last_earlier_idx {
                let floated = doc.blocks.remove(i);
                doc.blocks.insert(target_idx, floated);
                continue;
            }
        }
        i += 1;
    }
}

fn block_resolved_page(block: &Block, labels: &BTreeMap<String, LabelEntry>) -> Option<u32> {
    let lbl = match block {
        Block::Heading { label, .. }
        | Block::MathBlock { label, .. }
        | Block::Table { label, .. }
        | Block::Figure { label, .. }
        | Block::Theorem { label, .. } => label.as_deref()?,
        _ => return None,
    };
    labels.get(lbl).and_then(|e| e.resolved_page)
}
