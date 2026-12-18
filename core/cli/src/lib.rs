//! Biblioteca auxiliar compartilhada entre a CLI (`tex2docx`) e o aplicativo desktop (`desktop/`).
//!
//! Expõe o contrato de relatório `v2`, a normalização OpenType e a gestão de fontes CMU
//! para evitar qualquer duplicação de lógica entre CLI e interface gráfica.

pub mod font_fix;
pub mod fonts;
pub mod report;
