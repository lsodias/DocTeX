//! `tex2docx-tex-runner` — Execução isolada do motor TeX e extração de ground truth (`.aux`, `.bbl`, `.log`).

pub mod aux_parser;
pub mod bbl_parser;
pub mod discovery;
pub mod layout_probe;
pub mod log_parser;
pub mod runner;
mod tinytex;

pub use aux_parser::{parse_aux, parse_bibcites};
pub use bbl_parser::{parse_bbl, parse_bbl_inlines};
pub use discovery::{Distribution, distribution, find_lualatex, find_tex_binary, find_tlmgr};
pub use layout_probe::{inject_layout_probe, parse_layout_from_log};
pub use log_parser::parse_tex_log;
pub use runner::{RunnerConfig, RunnerError, TexRunResult, run_tex_ground_truth};
