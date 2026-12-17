//! `tex2docx-graphics` — Externalização e vetorização de gráficos TikZ/PGFPlots/tikz-cd.

pub mod compiler;
pub mod extractor;
pub mod rasterizer;

pub use compiler::{
    CompiledGraphic, ExternalizedTex, GraphicsConfig, GraphicsError,
    externalize_programmatic_graphics,
};
pub use extractor::{ExtractedGraphic, ExtractionResult, extract_programmatic_graphics};
pub use rasterizer::{RasterizedSvg, inspect_raster_dimensions_pt, rasterize_svg_to_png};
