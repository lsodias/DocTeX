//! `tex2docx-frontend-tex` — Frontend TeX plugável produzindo IR Canônica enriquecida com `.aux`/`.bbl`.

pub mod colors_and_tables;
pub(crate) mod elements;
pub mod frontend;
pub mod macros;
pub mod pandoc;
pub mod pipeline;
pub mod preprocess;
pub mod report_directives;

pub use colors_and_tables::{ColorPalette, rewrite_tables_and_colors_for_pandoc};
pub use frontend::{FrontendInput, PandocFrontend, TexFrontend};
pub use macros::{MacroExpansionResult, expand_custom_macros};
pub use pandoc::{find_bundled_pandoc, find_pandoc};
pub use pipeline::{
    FrontendConfig, FrontendError, compile_tex_to_ir, compile_tex_to_ir_with_frontend,
};
pub use preprocess::{PreprocessedTex, preprocess_tex, preprocess_tex_with_options};
pub use report_directives::{extract_header_footer_config, rewrite_report_directives_for_pandoc};
