//! Conversores de Pandoc JSON AST para IR Canônica modularizados por elemento textual (ADR 0003).
//!
//! Espelha a organização de `tex2docx-ooxml-emitter::elements`:
//! - [`metadata`]: M07 — título, subtítulo, autores, data, resumo e palavras-chave.
//! - [`math`]: M17 — promoção de `DisplayMath`, quebra de `align`/`gather` e extração de `\label`.
//! - [`tables`]: M05a / M05b — células, alinhamentos, `colspan`/`rowspan` e cores `xcolor`.
//! - [`figures`]: M04a / M04b / M06 — figuras, promoção de imagens standalone e ativos `SVG + PNG`.
//! - [`theorems`]: M14 — detecção e limpeza de cabeçalhos `amsthm` (teoremas, lemas, provas).
//! - [`citations`]: M20 / M21 / M22 — referências cruzadas (`\ref`/`\eqref`/`\cref`), links e citações.

pub(crate) mod callouts;
pub(crate) mod citations;
pub(crate) mod figures;
pub(crate) mod math;
pub(crate) mod metadata;
pub(crate) mod tables;
pub(crate) mod theorems;
