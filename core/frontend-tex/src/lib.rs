//! `tex2docx-frontend-tex` — Frontend TeX v1 produzindo IR Canônica enriquecida com `.aux`/`.bbl`.

pub mod pandoc;
pub mod pipeline;
pub mod preprocess;

pub use pandoc::find_pandoc;
pub use pipeline::{FrontendConfig, FrontendError, compile_tex_to_ir};
pub use preprocess::{PreprocessedTex, preprocess_tex};
