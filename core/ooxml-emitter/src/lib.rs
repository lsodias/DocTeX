//! `tex2docx-ooxml-emitter` — Emissor OOXML (`.docx`) a partir da IR Canônica.

pub mod document_xml;
pub(crate) mod elements;
pub mod emitter;
pub mod parts;
pub mod template;
pub mod validator;

pub use emitter::{
    EmitConfig, EmitError, EmitResult, emit_docx_bytes, emit_docx_bytes_with_config,
    emit_docx_to_file, emit_docx_to_file_with_config,
};
pub use template::{ResolvedTemplate, StyleProfile, write_reference_template_docx};
