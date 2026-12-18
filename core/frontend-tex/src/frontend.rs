//! Contrato plugável `TexFrontend` para desacoplar o parser LaTeX da orquestração do pipeline.
//!
//! A interface permite evoluir ou alternar o backend de leitura (Pandoc JSON AST, LaTeXML /
//! `latexml-oxide`, `LuaLaTeX + luamml` ou frontends de teste) preservando o runner TeX,
//! o pré-processador de inclusões/macros, a externalização gráfica e o emissor OOXML.

use crate::colors_and_tables::{ColorPalette, rewrite_tables_and_colors_for_pandoc};
use crate::elements::callouts::{fold_callout_blocks, rewrite_callouts_for_pandoc};
use crate::pandoc::{find_pandoc, pandoc_ast_to_ir_with_colors, run_pandoc_ast};
use crate::pipeline::FrontendError;
use crate::report_directives::rewrite_report_directives_for_pandoc;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tex2docx_graphics::CompiledGraphic;
use tex2docx_ir::{Document, LabelEntry};

/// Entrada padronizada entregue a qualquer implementação de [`TexFrontend`].
#[derive(Debug)]
pub struct FrontendInput<'a> {
    /// Código LaTeX após expansão de `\input`/`\include`, macros e externalização gráfica.
    pub tex_content: &'a str,
    /// Diretório de trabalho do documento principal (para resolução de recursos relativos).
    pub working_dir: &'a Path,
    /// Classe de documento detectada no preâmbulo (`article`, `report`, `book`, etc.).
    pub document_class: Option<&'a str>,
    /// Indica se o documento utiliza `booktabs` (`\toprule`/`\midrule`).
    pub uses_booktabs: bool,
    /// Tabela de rótulos e contadores reais extraída do `.aux` pelo motor TeX.
    pub labels: &'a BTreeMap<String, LabelEntry>,
    /// Mapa de citações (`\bibcite`) extraído do `.aux`.
    pub citations: &'a BTreeMap<String, String>,
    /// Gráficos TikZ/PGFPlots já externalizados para pares `SVG + PNG`.
    pub compiled_graphics: &'a BTreeMap<String, CompiledGraphic>,
}

/// Contrato plugável para frontends de leitura LaTeX → IR Canônica (`tex2docx-ir`).
pub trait TexFrontend {
    /// Identificador curto do backend (ex.: `"pandoc"`, `"latexml"`, `"luamml"`).
    fn name(&self) -> &'static str;

    /// Verifica se o backend está disponível no ambiente antes de disparar o motor TeX.
    fn check_available(&self) -> Result<(), FrontendError>;

    /// Converte o LaTeX pré-processado e enriquecido em um [`Document`] na IR Canônica.
    fn parse_to_ir(&self, input: &FrontendInput<'_>) -> Result<Document, FrontendError>;
}

/// Implementação padrão de [`TexFrontend`] baseada em `pandoc -f latex -t json`.
#[derive(Debug, Clone, Default)]
pub struct PandocFrontend {
    pub binary_override: Option<PathBuf>,
}

impl PandocFrontend {
    pub fn new(binary_override: Option<PathBuf>) -> Self {
        Self { binary_override }
    }
}

impl TexFrontend for PandocFrontend {
    fn name(&self) -> &'static str {
        "pandoc"
    }

    fn check_available(&self) -> Result<(), FrontendError> {
        find_pandoc(self.binary_override.as_deref())
            .map(|_| ())
            .ok_or(FrontendError::PandocNotFound)
    }

    fn parse_to_ir(&self, input: &FrontendInput<'_>) -> Result<Document, FrontendError> {
        let pandoc_bin =
            find_pandoc(self.binary_override.as_deref()).ok_or(FrontendError::PandocNotFound)?;
        let palette = ColorPalette::from_tex(input.tex_content);
        let tex_for_pandoc = rewrite_report_directives_for_pandoc(input.tex_content);
        let tex_for_pandoc = rewrite_tables_and_colors_for_pandoc(&tex_for_pandoc, &palette);
        let (tex_for_pandoc, callout_specs) =
            rewrite_callouts_for_pandoc(&tex_for_pandoc, &palette);
        let ast = run_pandoc_ast(&pandoc_bin, &tex_for_pandoc, input.working_dir)
            .map_err(FrontendError::PandocFailed)?;

        let mut doc = pandoc_ast_to_ir_with_colors(
            &ast,
            input.labels,
            input.citations,
            input.compiled_graphics,
            input.working_dir,
            input.document_class.map(ToString::to_string),
            input.uses_booktabs,
            &palette,
        );
        doc.blocks = fold_callout_blocks(doc.blocks, &callout_specs);
        Ok(doc)
    }
}
