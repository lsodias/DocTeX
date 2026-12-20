//! Orquestração do pipeline Frontend TeX:
//! `tex-runner` (ground truth `.aux`/`.bbl`) + pré-processador (`\input`, macros)
//! + externalização gráfica + [`TexFrontend`] plugável → IR Canônica validada.

use crate::frontend::{FrontendInput, PandocFrontend, TexFrontend};
use crate::preprocess::preprocess_tex_with_options;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tex2docx_graphics::{GraphicsConfig, GraphicsError, externalize_graphics_in_dir};
use tex2docx_ir::{
    Block, Document, LabelEntry, LayoutMetadata, ValidationError, validate_document,
};
use tex2docx_tex_runner::{RunnerConfig, RunnerError, run_tex_ground_truth};

static ASSET_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

/// Configuração do Frontend TeX.
#[derive(Debug, Clone)]
pub struct FrontendConfig {
    /// Executa `LuaLaTeX` real antes do parsing para obter `.aux`/`.bbl` (padrão: `true`).
    pub run_tex_engine: bool,
    /// Expande macros personalizadas (`\newcommand`, `\renewcommand`, `\providecommand`, `\DeclareMathOperator`) antes do frontend (padrão: `true`).
    pub expand_macros: bool,
    /// Externaliza e vetoriza blocos TikZ/PGFPlots/tikz-cd para SVG + PNG (padrão: `true`).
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
            expand_macros: true,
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
    BackendFailed {
        backend: &'static str,
        message: String,
    },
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
            Self::BackendFailed { backend, message } => {
                write!(f, "erro no frontend '{backend}': {message}")
            }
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

/// Compila um projeto `.tex` até a **Representação Intermediária Canônica (`Document`)**
/// utilizando o frontend padrão ([`PandocFrontend`]), já enriquecida com `.aux`/`.bbl`,
/// expansão de macros, gráficos vetorizados e validada pelas invariantes da IR.
pub fn compile_tex_to_ir(
    tex_file: &Path,
    config: &FrontendConfig,
) -> Result<Document, FrontendError> {
    let frontend = PandocFrontend::new(config.pandoc_override.clone());
    compile_tex_to_ir_with_frontend(tex_file, config, &frontend)
}

/// Compila um projeto `.tex` até a **Representação Intermediária Canônica (`Document`)**
/// utilizando qualquer implementação plugável de [`TexFrontend`].
pub fn compile_tex_to_ir_with_frontend<F: TexFrontend + ?Sized>(
    tex_file: &Path,
    config: &FrontendConfig,
    frontend: &F,
) -> Result<Document, FrontendError> {
    frontend.check_available()?;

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

    let preprocessed = preprocess_tex_with_options(tex_file, config.expand_macros)?;
    let working_dir = tex_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let (tex_for_frontend, compiled_graphics, gfx_diags) = if config.externalize_graphics {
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
        let mut gfx_config = config.graphics.clone();
        if gfx_config.text_width_pt.is_none() {
            gfx_config.text_width_pt = layout.as_ref().and_then(|l| l.text_width_pt);
        }
        let ext = externalize_graphics_in_dir(
            &preprocessed.content,
            working_dir,
            &asset_dir,
            &gfx_config,
        )?;
        (ext.rewritten_tex, ext.assets_by_png_path, ext.diagnostics)
    } else {
        (preprocessed.content, BTreeMap::new(), Vec::new())
    };

    let input = FrontendInput {
        tex_content: &tex_for_frontend,
        working_dir,
        document_class: preprocessed.document_class.as_deref(),
        uses_booktabs: preprocessed.uses_booktabs,
        labels: &labels,
        citations: &citations,
        compiled_graphics: &compiled_graphics,
    };

    let mut doc = frontend.parse_to_ir(&input)?;
    if doc.labels.is_empty() && !labels.is_empty() {
        doc.labels = labels;
    }
    if doc.bibliography.is_empty() && !bibliography.is_empty() {
        doc.bibliography = bibliography;
    }
    if doc.metadata.layout.is_none() {
        doc.metadata.layout = layout;
    }
    if let Some(hf) = preprocessed.header_footer {
        let target_layout = doc
            .metadata
            .layout
            .get_or_insert_with(LayoutMetadata::default);
        if target_layout.header_footer.is_none() {
            target_layout.header_footer = Some(hf);
        }
    }
    reconcile_floats_with_aux_pages(&mut doc);

    // Preserva ordem de diagnósticos: TeX Runner -> Pré-processador -> Gráficos -> Frontend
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
