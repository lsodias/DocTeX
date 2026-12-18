//! Emissores OOXML modularizados por elemento textual do LaTeX (ADR 0003).
//!
//! Cada submódulo concentra exclusivamente a serialização OOXML de sua família:
//! - [`sections`]: M03 / M09 — seções `w:sectPr`, `titlePg`, `plain`/`fancyhdr` e páginas de floats.
//! - [`metadata`]: M07 / M22 — bloco de título, resumo e seção de bibliografia.
//! - [`toc`]: M02a / M02b — Sumário (`TOC`), Lista de Figuras (`LOF`) e Lista de Tabelas (`LOT`).
//! - [`figures`]: M04a / M04b / M06 — DrawingML (`asvg:svgBlip` + fallback PNG) e legendas.
//! - [`math`]: M17 — equações numeradas e alinhamentos `align` em OMML.
//! - [`tables`]: M05a / M05b — grelhas 2D, `vMerge`/`gridSpan`, `booktabs`, `longtable` e `tabularx`.
//! - [`fields`]: M01c / M20 / M21 — campos `SEQ`/`REF`, bookmarks e runs de texto/cores.

pub(crate) mod callouts;
pub(crate) mod fields;
pub(crate) mod figures;
pub(crate) mod math;
pub(crate) mod metadata;
pub(crate) mod sections;
pub(crate) mod tables;
pub(crate) mod theorems;
pub(crate) mod toc;
