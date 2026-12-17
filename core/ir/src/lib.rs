//! `tex2docx-ir` — Representação Intermediária Canônica (AST/IR) do compilador LaTeX → DOCX.

pub mod bookmark;
pub mod model;
pub mod validate;

pub use bookmark::{is_valid_word_bookmark_id, make_bookmark_id};
pub use model::*;
pub use validate::{ValidationError, validate_document};
