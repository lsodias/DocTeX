//! `tex2docx-graphics` — Externalização e vetorização de gráficos TikZ/PGFPlots/tikz-cd
//! e figuras vetoriais externas (`.pdf`/`.eps`) para `SVG + PNG`.

pub mod compiler;
pub mod extractor;
pub mod rasterizer;

pub use compiler::{
    CompiledGraphic, ExternalizedTex, GraphicsConfig, GraphicsError, externalize_graphics_in_dir,
    externalize_programmatic_graphics, find_pdftocairo,
};
pub use extractor::{
    ExtractedGraphic, ExtractionResult, IncludeGraphicsRef, extract_graphics_paths,
    extract_includegraphics_refs, extract_programmatic_graphics,
};
pub use rasterizer::{RasterizedSvg, inspect_raster_dimensions_pt, rasterize_svg_to_png};
