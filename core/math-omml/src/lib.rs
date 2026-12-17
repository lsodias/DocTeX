//! `tex2docx-math-omml` — Tradutor LaTeX Math → OMML nativo do Microsoft Word.

pub mod ast;
pub mod lexer;
pub mod omml;
pub mod parser;
pub mod symbols;

pub use omml::{
    MathOmmlOutput, OMML_NS, WORD_NS, latex_to_omml_display, latex_to_omml_inline,
    wrap_standalone_omml_xml,
};
