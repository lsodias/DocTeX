//! Modelo de dados da Representação Intermediária Canônica (IR v1).
//!
//! Espelha integralmente `schemas/ir-v1.schema.json`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Versão atual do contrato da IR Canônica.
pub const SCHEMA_VERSION_V1: &str = "1.0";

/// Documento completo na Representação Intermediária Canônica.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub schema_version: String,
    pub metadata: Metadata,
    pub blocks: Vec<Block>,
    /// Mapa determinístico `\label{chave} -> LabelEntry` extraído do `.aux`.
    pub labels: BTreeMap<String, LabelEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bibliography: Vec<BibliographyEntry>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Document {
    /// Cria um novo documento IR v1 vazio.
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION_V1.to_string(),
            metadata: Metadata::default(),
            blocks: Vec::new(),
            labels: BTreeMap::new(),
            bibliography: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// Serializa o documento para JSON formatado.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Desserializa um documento a partir de JSON.
    pub fn from_json(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub title: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitle: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(rename = "abstract", default, skip_serializing_if = "Vec::is_empty")]
    pub abstract_blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMetadata>,
}

/// Parâmetros reais de página, margens, fonte e rótulos extraídos dos registradores do TeX.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper_width_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper_height_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_width_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_height_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_left_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_right_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_top_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_bottom_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parindent_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default)]
    pub two_column: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstract_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub references_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_figures_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_tables_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_footer: Option<HeaderFooterConfig>,
}

/// Configuração de cabeçalho e rodapé extraída de `fancyhdr`/`\pagestyle`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderFooterConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_left: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_center: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_right: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_left: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_center: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_right: Option<String>,
    #[serde(default)]
    pub header_rule: bool,
    #[serde(default)]
    pub footer_rule: bool,
    #[serde(default)]
    pub suppress_footer: bool,
}

impl HeaderFooterConfig {
    /// Retorna `true` se houver qualquer conteúdo ou linha horizontal configurada para o cabeçalho.
    pub fn has_header(&self) -> bool {
        self.header_left.as_deref().is_some_and(|s| !s.is_empty())
            || self.header_center.as_deref().is_some_and(|s| !s.is_empty())
            || self.header_right.as_deref().is_some_and(|s| !s.is_empty())
            || self.header_rule
    }

    /// Retorna `true` se houver qualquer conteúdo ou linha horizontal configurada para o rodapé.
    pub fn has_custom_footer(&self) -> bool {
        self.footer_left.as_deref().is_some_and(|s| !s.is_empty())
            || self.footer_center.as_deref().is_some_and(|s| !s.is_empty())
            || self.footer_right.as_deref().is_some_and(|s| !s.is_empty())
            || self.footer_rule
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Author {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affiliation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BibliographyEntry {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub content: Vec<Inline>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSpan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelEntry {
    pub bookmark_id: String,
    pub kind: LabelKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_name: Option<String>,
    pub resolved_number: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelKind {
    Section,
    Equation,
    Figure,
    Table,
    Theorem,
    Listing,
    Footnote,
    Other,
}

impl LabelKind {
    /// Nome padrão da sequência `SEQ` no Microsoft Word para cada tipo de rótulo.
    pub fn default_word_seq_name(self) -> Option<&'static str> {
        match self {
            Self::Equation => Some("Equation"),
            Self::Figure => Some("Figure"),
            Self::Table => Some("Table"),
            Self::Theorem => Some("Theorem"),
            Self::Listing => Some("Listing"),
            Self::Section | Self::Footnote | Self::Other => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<SourceSpan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: u8,
        #[serde(default = "default_true")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        content: Vec<Inline>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    Paragraph {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
        content: Vec<Inline>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    MathBlock {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        environment: Option<String>,
        latex: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mathml: Option<String>,
        #[serde(default = "default_true")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resolved_number: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    Table {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<Vec<Inline>>,
        #[serde(default)]
        booktabs: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        long_table: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        full_width: bool,
        rows: Vec<TableRow>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    Figure {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<Vec<Inline>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width_fraction: Option<f64>,
        assets: FigureAssets,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    Theorem {
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<Vec<Inline>>,
        #[serde(default = "default_true")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        body: Vec<Block>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    CodeBlock {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        language: Option<String>,
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<Vec<Inline>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    PageBreak {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    GeneratedList {
        kind: GeneratedListKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
    Callout {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<Vec<Inline>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bg_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "is_false")]
        compact: bool,
        body: Vec<Block>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<SourceSpan>,
    },
}

/// Tipo de lista gerada nativamente via campo `TOC` do Microsoft Word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedListKind {
    TableOfContents,
    ListOfFigures,
    ListOfTables,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableRow {
    #[serde(default)]
    pub is_header: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading_hex: Option<String>,
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableCell {
    #[serde(default = "default_one")]
    pub colspan: u32,
    #[serde(default = "default_one")]
    pub rowspan: u32,
    #[serde(default)]
    pub align: TextAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading_hex: Option<String>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FigureAssets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub svg_path: Option<String>,
    pub fallback_png_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_pt: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<TextMark>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
    MathInline {
        latex: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mathml: Option<String>,
    },
    CrossRef {
        target_label: String,
        ref_kind: RefKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback_text: Option<String>,
    },
    Citation {
        keys: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rendered_text: Option<String>,
    },
    Link {
        url: String,
        content: Vec<Inline>,
    },
    Footnote {
        blocks: Vec<Block>,
    },
}

impl Inline {
    /// Atalho para texto simples sem marcações.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            marks: Vec::new(),
            color: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextMark {
    Bold,
    Italic,
    Underline,
    Code,
    Superscript,
    Subscript,
    Smallcaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefKind {
    Ref,
    Eqref,
    Autoref,
    Cref,
    Pageref,
}
